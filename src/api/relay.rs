//! WSS-Relay der Owlbear-Bridge.
//!
//! Chrome blockiert `ws://localhost` aus dem Owlbear-iframe (Local Network
//! Access). Stattdessen verbinden sich App (Host) und Extension (Client)
//! **ausgehend** zu diesem Relay und werden über den Kopplungscode einander
//! zugeordnet. Das Relay leitet nur Text durch und kennt das Protokoll nicht.
//!
//! Sicherheit: Der Kopplungscode (hoch-entropische UUID aus der App) ist das
//! gemeinsame Geheimnis beider Seiten. Das Relay selbst authentifiziert nicht —
//! Fremde ohne Code können nur ihren eigenen Raum öffnen.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use crate::api::AppState;

/// Obergrenze einer weitergeleiteten Nachricht (DoS-Schutz, wie in der App).
const MAX_MESSAGE_BYTES: usize = 256 * 1024;

/// Relay-erzeugte Anwesenheitsmeldung an eine Seite über ihre Gegenseite.
const PEER_CONNECTED: &str = r#"{"v":1,"type":"peer","connected":true}"#;
const PEER_DISCONNECTED: &str = r#"{"v":1,"type":"peer","connected":false}"#;

/// Welche Seite der Bridge eine Relay-Verbindung ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Host,
    Client,
}

/// Paart App (Host) und Extension (Client) je Kopplungscode.
#[derive(Clone, Default)]
pub struct Relay {
    rooms: Arc<Mutex<HashMap<String, Room>>>,
}

#[derive(Default)]
struct Room {
    host: Option<mpsc::UnboundedSender<String>>,
    client: Option<mpsc::UnboundedSender<String>>,
}

impl Relay {
    /// Trägt eine Seite eines Raums ein (ersetzt eine ältere Verbindung). Ist
    /// die Gegenseite schon da, werden beide über die Paarung geweckt.
    pub fn join(
        &self,
        token: &str,
        role: Role,
        sender: mpsc::UnboundedSender<String>,
    ) {
        let peer = {
            let mut rooms = self.rooms.lock().expect("Relay-Mutex");
            let room = rooms.entry(token.to_string()).or_default();
            match role {
                Role::Host => {
                    let peer = room.client.clone();
                    room.host = Some(sender.clone());
                    peer
                }
                Role::Client => {
                    let peer = room.host.clone();
                    room.client = Some(sender.clone());
                    peer
                }
            }
        };
        if let Some(peer) = peer {
            let _ = peer.send(PEER_CONNECTED.to_string());
            let _ = sender.send(PEER_CONNECTED.to_string());
        }
    }

    /// Entfernt eine Seite; leere Räume werden verworfen. Die verbliebene Seite
    /// wird über das Wegfallen ihrer Gegenseite informiert.
    pub fn leave(&self, token: &str, role: Role) {
        let peer = {
            let mut rooms = self.rooms.lock().expect("Relay-Mutex");
            let Some(room) = rooms.get_mut(token) else { return };
            let peer = match role {
                Role::Host => {
                    room.host = None;
                    room.client.clone()
                }
                Role::Client => {
                    room.client = None;
                    room.host.clone()
                }
            };
            if room.host.is_none() && room.client.is_none() {
                rooms.remove(token);
            }
            peer
        };
        if let Some(peer) = peer {
            let _ = peer.send(PEER_DISCONNECTED.to_string());
        }
    }

    /// Ob die Gegenseite der übergebenen Rolle im Raum schon da ist.
    pub fn peer_present(&self, token: &str, role: Role) -> bool {
        let rooms = self.rooms.lock().expect("Relay-Mutex");
        rooms.get(token).is_some_and(|room| match role {
            Role::Host => room.client.is_some(),
            Role::Client => room.host.is_some(),
        })
    }

    /// Leitet Text an die Gegenseite weiter (no-op, wenn sie fehlt).
    pub fn forward(&self, token: &str, from: Role, text: String) {
        let rooms = self.rooms.lock().expect("Relay-Mutex");
        let Some(room) = rooms.get(token) else { return };
        let peer = match from {
            Role::Host => &room.client,
            Role::Client => &room.host,
        };
        if let Some(sender) = peer {
            let _ = sender.send(text);
        }
    }
}

#[derive(Deserialize)]
struct RelayQuery {
    token: String,
    role: String,
}

/// Routen des Relays.
pub fn routes() -> Router<AppState> {
    Router::new().route("/bridge/relay", get(upgrade))
}

async fn upgrade(
    ws: WebSocketUpgrade,
    Query(query): Query<RelayQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle(socket, query, state.relay))
}

/// Kurzer, stabiler Log-Identifikator eines Kopplungscodes (kein Klartext).
fn short_code(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(&digest[..4])
}

async fn handle(socket: WebSocket, query: RelayQuery, relay: Relay) {
    let role = match query.role.as_str() {
        "host" => Role::Host,
        "client" => Role::Client,
        other => {
            tracing::warn!("Relay: unbekannte Rolle '{other}' abgelehnt");
            return;
        }
    };
    let token = query.token;
    if token.is_empty() {
        tracing::warn!("Relay: leerer Kopplungscode abgelehnt");
        return;
    }
    let code = short_code(&token);

    let paired = relay.peer_present(&token, role);
    let (sender, mut outgoing) = mpsc::unbounded_channel::<String>();
    relay.join(&token, role, sender);
    tracing::info!(
        "Relay: {role:?} verbunden [{code}] — {}",
        if paired { "gekoppelt" } else { "wartet auf Gegenseite" }
    );

    let (mut sink, mut source) = socket.split();
    loop {
        tokio::select! {
            out = outgoing.recv() => {
                let Some(text) = out else { break };
                if sink.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
            incoming = source.next() => {
                let Some(Ok(message)) = incoming else { break };
                match message {
                    Message::Text(text) => {
                        if text.len() > MAX_MESSAGE_BYTES {
                            tracing::warn!(
                                "Relay: Nachricht zu groß ({} Bytes) [{code}]",
                                text.len()
                            );
                            continue;
                        }
                        let kind = serde_json::from_str::<serde_json::Value>(&text)
                            .ok()
                            .and_then(|value| {
                                value
                                    .get("type")
                                    .and_then(|t| t.as_str())
                                    .map(str::to_string)
                            })
                            .unwrap_or_else(|| "?".to_string());
                        tracing::debug!(
                            "Relay: {kind} von {role:?} → Gegenseite ({} B) [{code}]",
                            text.len()
                        );
                        relay.forward(&token, role, text.to_string());
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        }
    }

    relay.leave(&token, role);
    tracing::info!("Relay: {role:?} getrennt [{code}]");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(rx: &mut mpsc::UnboundedReceiver<String>) {
        while rx.try_recv().is_ok() {}
    }

    #[test]
    fn forwards_only_to_the_peer() {
        let relay = Relay::default();
        let (host_tx, mut host_rx) = mpsc::unbounded_channel();
        let (client_tx, mut client_rx) = mpsc::unbounded_channel();
        relay.join("t", Role::Host, host_tx);
        relay.join("t", Role::Client, client_tx);
        // Beide Seiten wurden über die frisch entstandene Paarung geweckt.
        drain(&mut host_rx);
        drain(&mut client_rx);

        relay.forward("t", Role::Host, "vom-host".into());
        assert_eq!(client_rx.try_recv().as_deref(), Ok("vom-host"));
        assert!(host_rx.try_recv().is_err());

        relay.forward("t", Role::Client, "vom-client".into());
        assert_eq!(host_rx.try_recv().as_deref(), Ok("vom-client"));
        assert!(client_rx.try_recv().is_err());
    }

    #[test]
    fn notifies_both_sides_when_paired() {
        let relay = Relay::default();
        let (host_tx, mut host_rx) = mpsc::unbounded_channel();
        let (client_tx, mut client_rx) = mpsc::unbounded_channel();
        relay.join("t", Role::Host, host_tx);
        // Noch keine Gegenseite → keine Meldung.
        assert!(host_rx.try_recv().is_err());
        relay.join("t", Role::Client, client_tx);
        assert_eq!(host_rx.try_recv().as_deref(), Ok(PEER_CONNECTED));
        assert_eq!(client_rx.try_recv().as_deref(), Ok(PEER_CONNECTED));
    }

    #[test]
    fn notifies_the_remaining_side_on_leave() {
        let relay = Relay::default();
        let (host_tx, mut host_rx) = mpsc::unbounded_channel();
        let (client_tx, mut client_rx) = mpsc::unbounded_channel();
        relay.join("t", Role::Host, host_tx);
        relay.join("t", Role::Client, client_tx);
        drain(&mut host_rx);
        drain(&mut client_rx);
        relay.leave("t", Role::Client);
        assert_eq!(host_rx.try_recv().as_deref(), Ok(PEER_DISCONNECTED));
        assert!(client_rx.try_recv().is_err());
    }

    #[test]
    fn drops_without_a_peer() {
        let relay = Relay::default();
        let (host_tx, _) = mpsc::unbounded_channel();
        relay.join("t", Role::Host, host_tx);
        // Kein Client verbunden: forward darf nicht paniken.
        relay.forward("t", Role::Host, "x".into());
    }

    #[test]
    fn rooms_separate_by_token() {
        let relay = Relay::default();
        let (a_host, _a_rx) = mpsc::unbounded_channel();
        let (b_client, mut b_rx) = mpsc::unbounded_channel();
        relay.join("a", Role::Host, a_host);
        relay.join("b", Role::Client, b_client);
        // Host in Raum „a“, Client in Raum „b“: keine Zustellung.
        relay.forward("a", Role::Host, "x".into());
        assert!(b_rx.try_recv().is_err());
    }
}
