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
        // A student is an ordinary account with a profile and no staff role,
        // so every admin page refuses them.
        create_table(
            m,
            "students",
            &[("id", ColType::PkAuto), ("phone", ColType::String)],
            &[("users", ""), ("sites", "")],
        )
        .await?;
        unique(m, "students", &["user_id"]).await?;

        create_table(
            m,
            "enrollments",
            &[
                ("id", ColType::PkAuto),
                // "course" or "diploma"
                ("kind", ColType::String),
                ("item_id", ColType::BigInteger),
                ("item_title", ColType::String),
                ("status", ColType::String),
                ("grade", ColType::StringNull),
                ("completed_on", ColType::StringNull),
            ],
            &[("students", "")],
        )
        .await?;
        unique(m, "enrollments", &["student_id", "kind", "item_id"]).await?;

        create_table(
            m,
            "lessons",
            &[
                ("id", ColType::PkAuto),
                ("kind", ColType::String),
                ("item_id", ColType::BigInteger),
                ("position", ColType::BigInteger),
                ("title_ar", ColType::String),
                ("title_en", ColType::String),
                ("body_ar", ColType::Text),
                ("body_en", ColType::Text),
                ("video_url", ColType::String),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "lesson_completions",
            &[("id", ColType::PkAuto)],
            &[("lessons", ""), ("enrollments", "")],
        )
        .await?;
        unique(m, "lesson_completions", &["enrollment_id", "lesson_id"]).await?;

        create_table(
            m,
            "assessments",
            &[
                ("id", ColType::PkAuto),
                ("kind", ColType::String),
                ("item_id", ColType::BigInteger),
                // "quiz" or "assignment"
                ("style", ColType::String),
                ("title", ColType::String),
                // The task text, or the quiz questions as the admin typed them.
                ("body", ColType::Text),
                ("pass_mark", ColType::BigInteger),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "submissions",
            &[
                ("id", ColType::PkAuto),
                ("answers", ColType::Text),
                ("score", ColType::BigIntegerNull),
                ("feedback", ColType::Text),
            ],
            &[("assessments", ""), ("enrollments", "")],
        )
        .await?;

        create_table(
            m,
            "certificates",
            &[
                ("id", ColType::PkAuto),
                ("code", ColType::StringUniq),
                // Kept as printed, whatever changes later.
                ("student_name", ColType::String),
                ("item_title", ColType::String),
                ("issued_on", ColType::String),
                ("revoked", ColType::Boolean),
            ],
            &[("enrollments", "")],
        )
        .await?;

        create_table(
            m,
            "invoices",
            &[
                ("id", ColType::PkAuto),
                ("number", ColType::StringUniq),
                // Money is stored in halalas.
                ("amount", ColType::BigInteger),
                ("vat_percent", ColType::BigInteger),
                ("status", ColType::String),
                ("method", ColType::String),
                ("paid_on", ColType::StringNull),
            ],
            &[("enrollments", "")],
        )
        .await?;

        create_table(
            m,
            "attendances",
            &[
                ("id", ColType::PkAuto),
                ("day", ColType::String),
                ("present", ColType::Boolean),
            ],
            &[("enrollments", "")],
        )
        .await?;
        unique(m, "attendances", &["enrollment_id", "day"]).await?;

        create_table(
            m,
            "teachings",
            &[
                ("id", ColType::PkAuto),
                ("kind", ColType::String),
                ("item_id", ColType::BigInteger),
            ],
            &[("users", ""), ("sites", "")],
        )
        .await?;
        unique(m, "teachings", &["user_id", "site_id", "kind", "item_id"]).await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for table in [
            "teachings",
            "attendances",
            "invoices",
            "certificates",
            "submissions",
            "assessments",
            "lesson_completions",
            "lessons",
            "enrollments",
            "students",
        ] {
            drop_table(m, table).await?;
        }
        Ok(())
    }
}
