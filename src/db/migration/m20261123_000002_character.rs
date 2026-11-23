use sea_orm_migration::prelude::*;

use crate::db::entity::{character, player};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(character::Entity)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(character::Column::PlayerId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character::Column::CharacterId)
                            .char_len(36)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character::Column::Name)
                            .string_len(255)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character::Column::Rev)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character::Column::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character::Column::Deleted)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        // MariaDB-Typ ohne sea-query-Pendant: LONGTEXT.
                        ColumnDef::new(character::Column::Payload)
                            .custom(Alias::new("LONGTEXT"))
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(character::Column::PlayerId)
                            .col(character::Column::CharacterId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(character::Entity, character::Column::PlayerId)
                            .to(player::Entity, player::Column::Id)
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(character::Entity).to_owned())
            .await?;
        Ok(())
    }
}
