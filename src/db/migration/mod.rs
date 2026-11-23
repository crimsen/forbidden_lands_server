//! Versionierte Schema-Migrationen. Neue Schemaänderungen werden als weitere
//! Migration angelegt und beim Start über `Migrator::up` nachgezogen.

pub use sea_orm_migration::prelude::*;

mod m20261123_000001_player;
mod m20261123_000002_character;
mod m20261123_000003_character_picture;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261123_000001_player::Migration),
            Box::new(m20261123_000002_character::Migration),
            Box::new(m20261123_000003_character_picture::Migration),
        ]
    }
}
