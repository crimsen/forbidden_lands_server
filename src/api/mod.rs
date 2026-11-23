//! HTTP-Schnittstelle (axum).

pub mod health;

use axum::{routing::get, Router};
use sea_orm::DatabaseConnection;

/// Zustand, den alle Handler teilen.
#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
}

/// Baut den Router. `/health` ist offen, alles andere später auth-geschützt.
pub fn router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .with_state(AppState { db })
}
