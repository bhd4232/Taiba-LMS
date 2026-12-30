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
            "images",
            &[
                ("id", ColType::PkAuto),
                ("filename", ColType::StringUniq),
                ("content_type", ColType::String),
                ("size", ColType::BigInteger),
                ("title", ColType::String),
                ("uploaded_by", ColType::BigIntegerNull),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "diplomas",
            &[
                ("id", ColType::PkAuto),
                ("accredited", ColType::Boolean),
                ("featured", ColType::Boolean),
                ("image", ColType::StringNull),
                ("position", ColType::BigInteger),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "diploma_translations",
            &[
                ("id", ColType::PkAuto),
                ("locale", ColType::String),
                ("title", ColType::String),
                ("slug", ColType::String),
                ("summary", ColType::Text),
                ("overview", ColType::Text),
                ("audience", ColType::Text),
                ("importance", ColType::Text),
                ("careers", ColType::Text),
                ("sectors", ColType::Text),
                ("advantages", ColType::Text),
                ("plan", ColType::Text),
                // JSON: the semester cards of the admin form, in page order.
                ("semesters", ColType::Text),
            ],
            &[("diplomas", "")],
        )
        .await?;
        unique(m, "diploma_translations", &["diploma_id", "locale"]).await?;
        unique(m, "diploma_translations", &["locale", "slug"]).await?;

        create_table(
            m,
            "diploma_sites",
            &[("id", ColType::PkAuto), ("published", ColType::Boolean)],
            &[("diplomas", ""), ("sites", "")],
        )
        .await?;
        unique(m, "diploma_sites", &["diploma_id", "site_id"]).await?;

        // What a visitor asked for is kept as text too, so an application
        // outlives the course or diploma it was about.
        create_table(
            m,
            "applications",
            &[
                ("id", ColType::PkAuto),
                ("kind", ColType::String),
                ("item_id", ColType::BigIntegerNull),
                ("item_title", ColType::String),
                ("name", ColType::String),
                ("phone", ColType::String),
                ("email", ColType::String),
                ("city", ColType::String),
                ("message", ColType::Text),
                ("locale", ColType::String),
                ("status", ColType::String),
                ("ip", ColType::String),
            ],
            &[("sites", "")],
        )
        .await?;

        // Repeating page content (FAQ, branches, news...). `data` is JSON,
        // shaped by the collection's fields declared in code.
        create_table(
            m,
            "entries",
            &[
                ("id", ColType::PkAuto),
                ("collection", ColType::String),
                ("position", ColType::BigInteger),
                ("published", ColType::Boolean),
                ("data", ColType::Text),
            ],
            &[("sites", "")],
        )
        .await?;

        create_table(
            m,
            "activity_logs",
            &[
                ("id", ColType::PkAuto),
                ("user_name", ColType::String),
                ("action", ColType::String),
                ("subject", ColType::String),
                ("title", ColType::String),
            ],
            &[],
        )
        .await?;

        // A deleted course, diploma or entry, kept so it can be put back.
        create_table(
            m,
            "trash_items",
            &[
                ("id", ColType::PkAuto),
                ("kind", ColType::String),
                ("title", ColType::String),
                ("payload", ColType::Text),
                ("deleted_by", ColType::String),
            ],
            &[],
        )
        .await?;

        add_column(m, "courses", "featured", ColType::BooleanNull).await?;
        add_column(m, "training_fields", "description_ar", ColType::TextNull).await?;
        add_column(m, "training_fields", "description_en", ColType::TextNull).await?;
        add_column(m, "training_fields", "image", ColType::StringNull).await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for column in ["description_ar", "description_en", "image"] {
            remove_column(m, "training_fields", column).await?;
        }
        remove_column(m, "courses", "featured").await?;
        for table in [
            "trash_items",
            "activity_logs",
            "entries",
            "applications",
            "diploma_sites",
            "diploma_translations",
            "diplomas",
            "images",
        ] {
            drop_table(m, table).await?;
        }
        Ok(())
    }
}
