//! Datenbankzugriff über SeaORM — der einzige Ort mit Datenbankcode.
//!
//! Alle Abfragen laufen über den Query-Builder und werden als Bind-Parameter
//! gebunden; es wird nie SQL aus Strings zusammengesetzt.

pub mod entity;
pub mod migration;

use sea_orm::{ActiveModelTrait, Database, DatabaseConnection, DbErr, Set};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::auth;

use entity::{character, character_picture, player};
use migration::{Migrator, MigratorTrait};

/// Ergebnis eines Uploads: gespeichert oder Konflikt mit dem Serverstand.
pub enum WriteOutcome<T> {
    Saved(T),
    Conflict(T),
}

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

/// Liste der Charaktere eines Spielers (zuletzt geänderte zuerst).
pub async fn list_characters(
    db: &DatabaseConnection,
    player_id: i64,
) -> Result<Vec<character::Model>, String> {
    character::Entity::find()
        .filter(character::Column::PlayerId.eq(player_id))
        .order_by_desc(character::Column::UpdatedAt)
        .all(db)
        .await
        .map_err(|error| error.to_string())
}

/// Ein Charakter eines Spielers; fremde IDs sind unsichtbar (`None` → 404).
pub async fn find_character(
    db: &DatabaseConnection,
    player_id: i64,
    character_id: &str,
) -> Result<Option<character::Model>, String> {
    character::Entity::find_by_id((player_id, character_id.to_string()))
        .one(db)
        .await
        .map_err(|error| error.to_string())
}

/// Bild-Revisionen je Charakter (für die Liste; `characterId → rev`).
pub async fn picture_revisions(
    db: &DatabaseConnection,
    player_id: i64,
) -> Result<std::collections::HashMap<String, i64>, String> {
    let rows = character_picture::Entity::find()
        .filter(character_picture::Column::PlayerId.eq(player_id))
        .all(db)
        .await
        .map_err(|error| error.to_string())?;
    Ok(rows
        .into_iter()
        .map(|row| (row.character_id, row.rev))
        .collect())
}

/// Speichert einen Charakterstand mit optimistischer Nebenläufigkeit.
///
/// Ein unbekannter Charakter wird angelegt; sonst muss `base_rev` zum aktuellen
/// `rev` passen, andernfalls wird der Serverstand als Konflikt zurückgegeben.
pub async fn save_character(
    db: &DatabaseConnection,
    player_id: i64,
    character_id: &str,
    name: &str,
    base_rev: i64,
    deleted: bool,
    payload: &str,
) -> Result<WriteOutcome<character::Model>, String> {
    let Some(current) = find_character(db, player_id, character_id).await? else {
        return insert_character(db, player_id, character_id, name, deleted, payload)
            .await;
    };

    if current.rev != base_rev {
        return Ok(WriteOutcome::Conflict(current));
    }

    let merged_name = merged_name(&current.name, name);
    let new_rev = current.rev + 1;
    let mut active: character::ActiveModel = current.into();
    active.name = Set(merged_name);
    active.rev = Set(new_rev);
    active.updated_at = Set(now_millis());
    active.deleted = Set(deleted);
    active.payload = Set(payload.to_string());
    let updated = active.update(db).await.map_err(|error| error.to_string())?;
    Ok(WriteOutcome::Saved(updated))
}

async fn insert_character(
    db: &DatabaseConnection,
    player_id: i64,
    character_id: &str,
    name: &str,
    deleted: bool,
    payload: &str,
) -> Result<WriteOutcome<character::Model>, String> {
    let model = character::ActiveModel {
        player_id: Set(player_id),
        character_id: Set(character_id.to_string()),
        name: Set(name.trim().to_string()),
        rev: Set(1),
        updated_at: Set(now_millis()),
        deleted: Set(deleted),
        payload: Set(payload.to_string()),
    };
    match model.insert(db).await {
        Ok(inserted) => Ok(WriteOutcome::Saved(inserted)),
        Err(error) => match find_character(db, player_id, character_id).await? {
            // Ein paralleler Upload war schneller → dessen Stand zeigen.
            Some(other) => Ok(WriteOutcome::Conflict(other)),
            None => Err(error.to_string()),
        },
    }
}

/// Ein leeres Feld darf den vorhandenen Namen nicht löschen.
fn merged_name(current: &str, incoming: &str) -> String {
    if incoming.trim().is_empty() {
        current.to_string()
    } else {
        incoming.trim().to_string()
    }
}

/// Bild eines Charakters; `None`, wenn keines gespeichert ist.
pub async fn find_picture(
    db: &DatabaseConnection,
    player_id: i64,
    character_id: &str,
) -> Result<Option<character_picture::Model>, String> {
    character_picture::Entity::find_by_id((player_id, character_id.to_string()))
        .one(db)
        .await
        .map_err(|error| error.to_string())
}

/// Speichert ein Bild mit optimistischer Nebenläufigkeit.
pub async fn save_picture(
    db: &DatabaseConnection,
    player_id: i64,
    character_id: &str,
    base_rev: i64,
    picture: &str,
) -> Result<WriteOutcome<character_picture::Model>, String> {
    let Some(current) =
        find_picture(db, player_id, character_id).await?
    else {
        let model = character_picture::ActiveModel {
            player_id: Set(player_id),
            character_id: Set(character_id.to_string()),
            rev: Set(1),
            updated_at: Set(now_millis()),
            picture: Set(picture.to_string()),
        };
        return match model.insert(db).await {
            Ok(inserted) => Ok(WriteOutcome::Saved(inserted)),
            Err(error) => {
                match find_picture(db, player_id, character_id).await? {
                    Some(other) => Ok(WriteOutcome::Conflict(other)),
                    None => Err(error.to_string()),
                }
            }
        };
    };

    if current.rev != base_rev {
        return Ok(WriteOutcome::Conflict(current));
    }

    let new_rev = current.rev + 1;
    let mut active: character_picture::ActiveModel = current.into();
    active.rev = Set(new_rev);
    active.updated_at = Set(now_millis());
    active.picture = Set(picture.to_string());
    let updated = active.update(db).await.map_err(|error| error.to_string())?;
    Ok(WriteOutcome::Saved(updated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_name_keeps_the_current_one() {
        assert_eq!(merged_name("Anna", ""), "Anna");
        assert_eq!(merged_name("Anna", "   "), "Anna");
        assert_eq!(merged_name("Anna", "  Bert "), "Bert");
    }

    /// Braucht eine MariaDB:
    /// `DATABASE_URL=... cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "braucht DATABASE_URL (MariaDB)"]
    async fn stale_revision_is_a_conflict_not_an_overwrite() {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
        let db = connect(&url).await.expect("Verbindung");
        let name = format!("test-{}", uuid::Uuid::new_v4().simple());
        let (player_id, _) = create_player(&db, &name).await.unwrap();

        let id = uuid::Uuid::new_v4().to_string();
        let saved =
            save_character(&db, player_id, &id, "A", 0, false, "{}")
                .await
                .unwrap();
        assert!(matches!(saved, WriteOutcome::Saved(_)));

        // Veraltete Basis (0 statt 1) → Konflikt, kein Überschreiben.
        let conflict =
            save_character(&db, player_id, &id, "A", 0, false, "{}")
                .await
                .unwrap();
        assert!(matches!(conflict, WriteOutcome::Conflict(_)));

        remove_player(&db, &name).await.unwrap();
    }
}
