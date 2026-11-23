use sea_orm::entity::prelude::*;

/// Der Zustand eines Charakters, einem Spieler zugeordnet.
///
/// `payload` ist das opake JSON der App — der Server versteht es nicht.
/// `rev` steigt pro Änderung und dient der Konflikterkennung (`baseRev`).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "character")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub player_id: i64,
    #[sea_orm(primary_key, auto_increment = false)]
    pub character_id: String,
    pub name: String,
    pub rev: i64,
    pub updated_at: i64,
    pub deleted: bool,
    pub payload: String,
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
