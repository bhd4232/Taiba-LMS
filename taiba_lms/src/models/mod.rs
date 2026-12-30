// sea-orm writes `pub enum Relation {}` for tables with no relations, and
// `cargo loco db entities` rewrites these files, so the allow lives here.
// `unknown_lints` keeps toolchains older than the `empty_enums` lint quiet.
#[allow(unknown_lints, clippy::empty_enums)]
pub mod _entities;
pub mod activity_logs;
pub mod applications;
pub mod assessments;
pub mod attendances;
pub mod certificates;
pub mod contents;
pub mod course_import;
pub mod course_modules;
pub mod course_sites;
pub mod course_translations;
pub mod courses;
pub mod diploma_draft;
pub mod diploma_import;
pub mod diploma_sites;
pub mod diploma_translations;
pub mod diplomas;
pub mod enrollments;
pub mod entries;
pub mod images;
pub mod invoices;
pub mod learning;
pub mod lesson_completions;
pub mod lessons;
pub mod loco_remember_tokens;
pub mod loco_sessions;
pub mod login_attempts;
pub mod module_translations;
pub mod page_fields;
pub mod site_pages;
pub mod site_users;
pub mod sites;
pub mod students;
pub mod submissions;
pub mod teachings;
pub mod training_fields;
pub mod trash_items;
pub mod users;
