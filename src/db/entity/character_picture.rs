use sea_orm::entity::prelude::*;

/// Das Charakterbild (Data-URL), getrennt vom Zustand.
///
/// Liegt in eigener Zeile, damit es nicht bei jeder Zustandsänderung
/// mitgeschickt wird. `rev` steigt unabhängig vom Charakter.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "character_picture")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub player_id: i64,
    #[sea_orm(primary_key, auto_increment = false)]
    pub character_id: String,
    pub rev: i64,
    pub updated_at: i64,
    pub picture: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::player::Entity",
        from = "Column::PlayerId",
        to = "super::player::Column::Id"
    )]
    Player,
}

impl Related<super::player::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Player.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
