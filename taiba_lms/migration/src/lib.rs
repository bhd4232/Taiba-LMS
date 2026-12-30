#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
mod m20220101_000001_users;
mod m20261224_000001_cms;

mod m20261224_121113_login_attempts;
mod m20261229_100206_contents;
mod m20261229_120000_images_diplomas_applications;
mod m20261229_180000_student_portal;
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_users::Migration),
            Box::new(m20261224_000001_cms::Migration),
            Box::new(m20261224_121113_login_attempts::Migration),
            Box::new(m20261229_100206_contents::Migration),
            Box::new(m20261229_120000_images_diplomas_applications::Migration),
            Box::new(m20261229_180000_student_portal::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
