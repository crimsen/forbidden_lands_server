//! Bearer-Authentifizierung: liefert den angemeldeten Spieler.

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

use crate::api::error::ApiError;
use crate::api::AppState;
use crate::db;
use crate::db::entity::player;

/// Der über `Authorization: Bearer <secret>` angemeldete Spieler.
///
/// Jede weitere Abfrage ist auf `player.id` gescoped, sodass ein Spieler nur
/// seine eigenen Charaktere sieht.
pub struct Player(pub player::Model);

impl FromRequestParts<AppState> for Player {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let secret = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(ApiError::Unauthorized)?;

        let player = db::find_player_by_secret(&state.db, secret)
            .await?
            .ok_or(ApiError::Unauthorized)?;
        Ok(Player(player))
    }
}
