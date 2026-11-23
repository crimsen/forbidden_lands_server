//! Datenbankzugriff über SeaORM — der einzige Ort mit Datenbankcode.
//!
//! Alle Abfragen laufen über den Query-Builder und werden als Bind-Parameter
//! gebunden; es wird nie SQL aus Strings zusammengesetzt.

pub mod entity;
pub mod migration;

use sea_orm::{
    ActiveModelTrait, Database, DatabaseConnection, DbErr, Set,
};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::auth;

use entity::player;
use migration::{Migrator, MigratorTrait};

/// Öffnet die Datenbank und zieht ausstehende Migrationen nach.
pub async fn connect(database_url: &str) -> Result<DatabaseConnection, DbErr> {
    let db = Database::connect(database_url).await?;
    Migrator::up(&db, None).await?;
    Ok(db)
}

/// Aktuelle Zeit in Millisekunden seit der Epoche.
pub(crate) fn now_millis() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Legt einen Spieler an und liefert `(id, secret)`.
///
/// Das Secret wird nur als Hash gespeichert und ist nach dieser Rückgabe nicht
/// mehr rekonstruierbar.
pub async fn create_player(
    db: &DatabaseConnection,
    name: &str,
) -> Result<(i64, String), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Name darf nicht leer sein.".into());
    }

    let secret = auth::new_secret();
    let model = player::ActiveModel {
        name: Set(name.to_string()),
        secret_hash: Set(auth::hash_secret(&secret)),
        created_at: Set(now_millis()),
        ..Default::default()
    };
    let inserted = model.insert(db).await.map_err(map_unique_error)?;
    Ok((inserted.id, secret))
}

/// Findet einen Spieler über sein Secret (Hash-Lookup, gebunden).
pub async fn find_player_by_secret(
    db: &DatabaseConnection,
    secret: &str,
) -> Result<Option<player::Model>, String> {
    player::Entity::find()
        .filter(player::Column::SecretHash.eq(auth::hash_secret(secret)))
        .one(db)
        .await
        .map_err(|error| error.to_string())
}

/// Liste aller Spieler (ohne Secrets).
pub async fn list_players(
    db: &DatabaseConnection,
) -> Result<Vec<player::Model>, String> {
    player::Entity::find()
        .order_by_asc(player::Column::Name)
        .all(db)
        .await
        .map_err(|error| error.to_string())
}

/// Entfernt einen Spieler samt seiner Charaktere (FK ON DELETE CASCADE).
pub async fn remove_player(
    db: &DatabaseConnection,
    name: &str,
) -> Result<bool, String> {
    let result = player::Entity::delete_many()
        .filter(player::Column::Name.eq(name.trim()))
        .exec(db)
        .await
        .map_err(|error| error.to_string())?;
    Ok(result.rows_affected > 0)
}

/// Übersetzt einen Unique-Verstoß in eine verständliche Meldung.
fn map_unique_error(error: DbErr) -> String {
    let text = error.to_string();
    if text.contains("Duplicate") || text.contains("duplicate") {
        "Ein Spieler mit diesem Namen existiert bereits.".to_string()
    } else {
        text
    }
}
