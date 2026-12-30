use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        create_table(
            m,
            "login_attempts",
            &[
                ("id", ColType::PkAuto),
                ("ip", ColType::String),
                ("account", ColType::String),
                ("attempted_at", ColType::BigInteger),
            ],
            &[],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "login_attempts").await
    }
}
