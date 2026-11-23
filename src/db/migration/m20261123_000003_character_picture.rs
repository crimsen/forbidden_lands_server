use sea_orm_migration::prelude::*;

use crate::db::entity::{character_picture, player};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(character_picture::Entity)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(character_picture::Column::PlayerId)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character_picture::Column::CharacterId)
                            .char_len(36)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character_picture::Column::Rev)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(character_picture::Column::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        // MariaDB-Typ ohne sea-query-Pendant: MEDIUMTEXT.
                        ColumnDef::new(character_picture::Column::Picture)
                            .custom(Alias::new("MEDIUMTEXT"))
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(character_picture::Column::PlayerId)
                            .col(character_picture::Column::CharacterId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                character_picture::Entity,
                                character_picture::Column::PlayerId,
                            )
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
            .drop_table(
                Table::drop().table(character_picture::Entity).to_owned(),
            )
            .await?;
        Ok(())
    }
}
