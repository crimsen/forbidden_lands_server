//! Cloud-Server für Verbotene Lande.
//!
//! CLI mit zwei Aufgaben: `serve` startet den HTTP-Server, `player` verwaltet
//! die Spielerkonten. Die Registrierung erfolgt bewusst nur hier am Server.

mod api;
mod auth;
mod config;
mod db;
mod model;

use clap::{Parser, Subcommand};

use config::Config;

#[derive(Parser)]
#[command(
    name = "forbidden-lands-server",
    version,
    about = "Cloud-Server für Verbotene Lande"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Startet den HTTP-Server.
    Serve,
    /// Verwaltet Spieler (Registrierung nur am Server).
    Player {
        #[command(subcommand)]
        action: PlayerAction,
    },
}

#[derive(Subcommand)]
enum PlayerAction {
    /// Legt einen Spieler an und gibt dessen Secret einmalig aus.
    Add {
        /// Anzeigename des Spielers.
        name: String,
    },
    /// Listet alle registrierten Spieler.
    List,
    /// Entfernt einen Spieler samt seiner Charaktere.
    Remove {
        /// Anzeigename des Spielers.
        name: String,
    },
}

#[tokio::main]
async fn main() {
    init_tracing();
    if let Err(error) = run().await {
        eprintln!("Fehler: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let config = Config::from_env()?;
    match cli.command {
        Command::Serve => serve(config).await,
        Command::Player { action } => player_command(&config, action).await,
    }
}

/// Führt einen Spieler-Befehl aus.
async fn player_command(
    config: &Config,
    action: PlayerAction,
) -> Result<(), String> {
    let db = db::connect(&config.database_url)
        .await
        .map_err(|error| error.to_string())?;

    match action {
        PlayerAction::Add { name } => {
            let (id, secret) = db::create_player(&db, &name).await?;
            println!("Spieler '{name}' angelegt (id {id}).");
            println!("Secret (nur jetzt sichtbar, bitte in der App eintragen):");
            println!("{secret}");
        }
        PlayerAction::List => {
            let players = db::list_players(&db).await?;
            if players.is_empty() {
                println!("Keine Spieler registriert.");
            }
            for player in players {
                println!("{}\t{}", player.id, player.name);
            }
        }
        PlayerAction::Remove { name } => {
            if db::remove_player(&db, &name).await? {
                println!("Spieler '{name}' entfernt.");
            } else {
                println!("Kein Spieler '{name}' gefunden.");
            }
        }
    }
    Ok(())
}

/// Startet den HTTP-Server.
async fn serve(config: Config) -> Result<(), String> {
    let db = db::connect(&config.database_url)
        .await
        .map_err(|error| error.to_string())?;
    let app = api::router(db);

    let listener = tokio::net::TcpListener::bind(&config.bind_addr)
        .await
        .map_err(|error| error.to_string())?;
    tracing::info!("Server hört auf {}", config.bind_addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|error| error.to_string())
}

/// Wartet auf Strg+C, um sauber zu beenden.
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Server wird beendet");
}

/// Richtet Logging ein (`RUST_LOG`, Standard `info`).
fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}
