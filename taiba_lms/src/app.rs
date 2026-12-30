use async_trait::async_trait;
use axum::Router as AxumRouter;
use loco_rs::{
    app::{AppContext, Hooks, Initializer},
    bgworker::{BackgroundWorker, Queue},
    boot::{create_app, BootResult, StartMode},
    config::Config,
    controller::AppRoutes,
    db::{self, truncate_table},
    environment::Environment,
    storage::{self, Storage},
    task::Tasks,
    Error, Result,
};
use migration::Migrator;
use std::path::Path;

#[allow(unused_imports)]
use crate::{
    controllers, initializers,
    models::_entities::{
        activity_logs, applications, assessments, attendances, certificates, contents,
        course_modules, course_sites, course_translations, courses, diploma_sites,
        diploma_translations, diplomas, enrollments, entries, images, invoices, lesson_completions,
        lessons, login_attempts, module_translations, site_users, sites, students, submissions,
        teachings, training_fields, trash_items, users,
    },
    tasks,
    workers::downloader::DownloadWorker,
};

pub struct App;
#[async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn app_version() -> String {
        format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            option_env!("BUILD_SHA")
                .or(option_env!("GITHUB_SHA"))
                .unwrap_or("dev")
        )
    }

    async fn boot(
        mode: StartMode,
        environment: &Environment,
        config: Config,
    ) -> Result<BootResult> {
        create_app::<Self, Migrator>(mode, environment, config).await
    }

    async fn initializers(_ctx: &AppContext) -> Result<Vec<Box<dyn Initializer>>> {
        Ok(vec![Box::new(
            initializers::view_engine::ViewEngineInitializer,
        )])
    }

    fn routes(_ctx: &AppContext) -> AppRoutes {
        AppRoutes::with_default_routes() // controller routes below
            .add_route(controllers::public::routes())
            .add_route(controllers::admin::routes())
            .add_route(controllers::pages::routes())
            .add_route(controllers::lists::routes())
            .add_route(controllers::images::routes())
            .add_route(controllers::diplomas::routes())
            .add_route(controllers::applications::routes())
            .add_route(controllers::fields::routes())
            .add_route(controllers::staff::routes())
            .add_route(controllers::overview::routes())
            .add_route(controllers::seo::routes())
            .add_route(controllers::portal::routes())
            .add_route(controllers::teaching::routes())
            // Last: its `/{page}` takes every address nothing else claims.
            .add_route(controllers::site_pages::routes())
    }
    async fn after_routes(router: AxumRouter, _ctx: &AppContext) -> Result<AxumRouter> {
        Ok(router.layer(axum::middleware::from_fn(
            controllers::seo::drop_trailing_slash,
        )))
    }
    async fn after_context(ctx: AppContext) -> Result<AppContext> {
        // Uploaded images: a folder beside the app, or memory under test.
        let driver = if ctx.environment == Environment::Test {
            storage::drivers::mem::new()
        } else {
            storage::drivers::local::new_with_prefix("uploads")
                .map_err(|err| Error::string(&err.to_string()))?
        };
        let mut ctx = ctx;
        ctx.storage = Storage::single(driver).into();
        Ok(ctx)
    }
    async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
        queue.register(DownloadWorker::build(ctx)).await?;
        Ok(())
    }

    #[allow(unused_variables)]
    fn register_tasks(tasks: &mut Tasks) {
        tasks.register(tasks::site_create::SiteCreate);
        // tasks-inject (do not remove)
        tasks.register(tasks::courses_import::CoursesImport);
        tasks.register(tasks::demo_setup::DemoSetup);
        tasks.register(tasks::diplomas_import::DiplomasImport);
        tasks.register(tasks::user_create::UserCreate);
        tasks.register(tasks::user_password::UserPassword);
        tasks.register(tasks::user_delete::UserDelete);
    }
    async fn truncate(ctx: &AppContext) -> Result<()> {
        // Children before parents, for the foreign keys.
        truncate_table(&ctx.db, submissions::Entity).await?;
        truncate_table(&ctx.db, assessments::Entity).await?;
        truncate_table(&ctx.db, lesson_completions::Entity).await?;
        truncate_table(&ctx.db, lessons::Entity).await?;
        truncate_table(&ctx.db, attendances::Entity).await?;
        truncate_table(&ctx.db, certificates::Entity).await?;
        truncate_table(&ctx.db, invoices::Entity).await?;
        truncate_table(&ctx.db, enrollments::Entity).await?;
        truncate_table(&ctx.db, teachings::Entity).await?;
        truncate_table(&ctx.db, students::Entity).await?;
        truncate_table(&ctx.db, activity_logs::Entity).await?;
        truncate_table(&ctx.db, trash_items::Entity).await?;
        truncate_table(&ctx.db, entries::Entity).await?;
        truncate_table(&ctx.db, applications::Entity).await?;
        truncate_table(&ctx.db, diploma_sites::Entity).await?;
        truncate_table(&ctx.db, diploma_translations::Entity).await?;
        truncate_table(&ctx.db, diplomas::Entity).await?;
        truncate_table(&ctx.db, images::Entity).await?;
        truncate_table(&ctx.db, module_translations::Entity).await?;
        truncate_table(&ctx.db, course_modules::Entity).await?;
        truncate_table(&ctx.db, course_translations::Entity).await?;
        truncate_table(&ctx.db, course_sites::Entity).await?;
        truncate_table(&ctx.db, courses::Entity).await?;
        truncate_table(&ctx.db, training_fields::Entity).await?;
        truncate_table(&ctx.db, site_users::Entity).await?;
        truncate_table(&ctx.db, contents::Entity).await?;
        truncate_table(&ctx.db, sites::Entity).await?;
        truncate_table(&ctx.db, login_attempts::Entity).await?;
        truncate_table(&ctx.db, users::Entity).await?;
        Ok(())
    }
    async fn seed(ctx: &AppContext, base: &Path) -> Result<()> {
        db::seed::<users::ActiveModel>(&ctx.db, &base.join("users.yaml").display().to_string())
            .await?;
        Ok(())
    }
}
