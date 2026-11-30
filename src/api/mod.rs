//! HTTP-Schnittstelle (axum).

pub mod auth;
pub mod characters;
pub mod error;
pub mod health;
pub mod relay;

use axum::routing::get;
use axum::Router;
use sea_orm::DatabaseConnection;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

/// Maximalgröße eines Requests (Bild bis 8 MiB plus JSON-Rahmen).
const MAX_BODY_BYTES: usize = 12 * 1024 * 1024;

/// Zustand, den alle Handler teilen.
#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub relay: relay::Relay,
}

/// Baut den Router. `/health` ist offen, alles andere verlangt Auth.
pub fn router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .merge(characters::routes())
        .merge(relay::routes())
        .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(TraceLayer::new_for_http())
        .with_state(AppState {
            db,
            relay: relay::Relay::default(),
        })
}
