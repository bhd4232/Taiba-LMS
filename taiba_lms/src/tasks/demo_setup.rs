//! Development only: the two sites, the training fields, one admin, one editor
//! and three courses taken from the current website.

use loco_rs::{environment::Environment, prelude::*};

use crate::models::{
    course_import::{self, ImportedCourse},
    courses,
    site_users::{self, Role},
    sites, training_fields,
    users::{self, RegisterParams},
};

/// Test password of the two demo accounts. The task refuses to run in
/// production, so these accounts cannot be created there.
const DEMO_PASSWORD: &str = "taiba-dev-only";

const FIELDS: [(&str, &str, &str); 8] = [
    (
        "finance-admin",
        "المجال المالي والإداري",
        "Finance and Administration",
    ),
    ("engineering", "المجال الهندسي", "Engineering"),
    ("computing", "مجال الحاسب الي", "Computing"),
    (
        "social",
        "الاجتماعي وتطوير الذات",
        "Social and Self-development",
    ),
    ("legal", "المجال القانوني", "Legal"),
    ("tourism", "السياحة والفندقة", "Tourism and Hospitality"),
    ("media", "المجال الاعلامي", "Media"),
    ("qualifying", "البرامج التأهيلية", "Qualifying Programmes"),
];

async fn ensure_user(db: &DatabaseConnection, email: &str, name: &str) -> Result<users::Model> {
    match users::Model::find_by_email(db, email).await {
        Ok(user) => Ok(user),
        Err(ModelError::EntityNotFound) => Ok(users::Model::create_with_password(
            db,
            &RegisterParams {
                email: email.to_string(),
                name: name.to_string(),
                password: DEMO_PASSWORD.to_string(),
            },
        )
        .await?),
        Err(err) => Err(err.into()),
    }
}

pub struct DemoSetup;

#[async_trait]
impl Task for DemoSetup {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "demo:setup".to_string(),
            detail: "Load development data: two sites, demo accounts and sample courses"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &task::Vars) -> Result<()> {
        if ctx.environment == Environment::Production {
            return Err(Error::string("demo:setup is for development only"));
        }
        let db = &ctx.db;

        let main = sites::Model::ensure(
            db,
            "main",
            "معاهد طيبة العالية للتدريب",
            "Taiba Higher Training Institutes",
            "taiba.localhost",
            "taiba",
        )
        .await?;
        let second = sites::Model::ensure(
            db,
            "second",
            "الموقع الثاني",
            "Second site",
            "second.localhost",
            "second",
        )
        .await?;

        for (position, (key, name_ar, name_en)) in (0..).zip(FIELDS) {
            training_fields::Model::ensure(db, key, name_ar, name_en, position).await?;
        }

        let admin = ensure_user(db, "admin@taiba.localhost", "مدير تجريبي").await?;
        let editor = ensure_user(db, "editor@taiba.localhost", "محرر تجريبي").await?;
        site_users::Model::grant(db, admin.id, main.id, Role::Admin).await?;
        site_users::Model::grant(db, admin.id, second.id, Role::Admin).await?;
        site_users::Model::grant(db, editor.id, main.id, Role::Editor).await?;

        if !courses::Model::overview(db).await?.is_empty() {
            println!("Courses already exist, sample courses skipped.");
            return Ok(());
        }
        let samples: Vec<ImportedCourse> =
            serde_json::from_str(include_str!("../fixtures/demo_courses.json"))?;
        let report = course_import::run(db, samples, Some(main.id)).await?;
        // One course is on both sites, to show the shared catalogue.
        if let Some(course) = report.created.first() {
            course.set_published(db, second.id, true).await?;
        }
        println!("Demo data loaded. Accounts are listed in src/tasks/demo_setup.rs.");
        Ok(())
    }
}
