use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

async fn unique(m: &SchemaManager<'_>, table: &str, columns: &[&str]) -> Result<(), DbErr> {
    let mut index = Index::create();
    index
        .name(format!("idx-{table}-{}-unique", columns.join("-")))
        .table(Alias::new(table))
        .unique();
    for column in columns {
        index.col(Alias::new(*column));
    }
    m.create_index(index.to_owned()).await
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        create_table(
            m,
            "sites",
            &[
                ("id", ColType::PkAuto),
                ("key", ColType::StringUniq),
                ("name_ar", ColType::String),
                ("name_en", ColType::String),
                ("domain", ColType::StringUniq),
                ("theme", ColType::String),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "site_users",
            &[("id", ColType::PkAuto), ("role", ColType::String)],
            &[("users", ""), ("sites", "")],
        )
        .await?;
        unique(m, "site_users", &["user_id", "site_id"]).await?;

        create_table(
            m,
            "training_fields",
            &[
                ("id", ColType::PkAuto),
                ("key", ColType::StringUniq),
                ("name_ar", ColType::String),
                ("name_en", ColType::String),
                ("position", ColType::BigInteger),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "courses",
            &[
                ("id", ColType::PkAuto),
                ("duration_hours", ColType::BigIntegerNull),
                ("duration_days", ColType::BigIntegerNull),
                ("delivery_modes", ColType::String),
                ("source_url", ColType::StringNull),
            ],
            &[("training_fields", "field_id")],
        )
        .await?;

        create_table(
            m,
            "course_translations",
            &[
                ("id", ColType::PkAuto),
                ("locale", ColType::String),
                ("title", ColType::String),
                ("slug", ColType::String),
                ("intro", ColType::Text),
                ("objectives", ColType::Text),
            ],
            &[("courses", "")],
        )
        .await?;
        unique(m, "course_translations", &["course_id", "locale"]).await?;
        unique(m, "course_translations", &["locale", "slug"]).await?;

        create_table(
            m,
            "course_modules",
            &[("id", ColType::PkAuto), ("position", ColType::BigInteger)],
            &[("courses", "")],
        )
        .await?;

        create_table(
            m,
            "module_translations",
            &[
                ("id", ColType::PkAuto),
                ("locale", ColType::String),
                ("title", ColType::String),
                ("description", ColType::Text),
            ],
            &[("course_modules", "module_id")],
        )
        .await?;
        unique(m, "module_translations", &["module_id", "locale"]).await?;

        create_table(
            m,
            "course_sites",
            &[("id", ColType::PkAuto), ("published", ColType::Boolean)],
            &[("courses", ""), ("sites", "")],
        )
        .await?;
        unique(m, "course_sites", &["course_id", "site_id"]).await?;

        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for table in [
            "course_sites",
            "module_translations",
            "course_modules",
            "course_translations",
            "courses",
            "training_fields",
            "site_users",
            "sites",
        ] {
            drop_table(m, table).await?;
        }
        Ok(())
    }
}
