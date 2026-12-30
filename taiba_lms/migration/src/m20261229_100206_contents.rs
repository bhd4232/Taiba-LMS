use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        create_table(
            m,
            "contents",
            &[
                ("id", ColType::PkAuto),
                ("section", ColType::String),
                ("key", ColType::String),
                ("locale", ColType::String),
                ("value", ColType::Text),
            ],
            &[("site", "")],
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx-contents-site_id-section-key-locale-unique")
                .table(Alias::new("contents"))
                .col(Alias::new("site_id"))
                .col(Alias::new("section"))
                .col(Alias::new("key"))
                .col(Alias::new("locale"))
                .unique()
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "contents").await
    }
}
