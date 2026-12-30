//! Courses taken from the current website, in the shape that
//! `seed-data/extract_courses.py` writes.

use std::collections::HashSet;

use loco_rs::prelude::*;
use serde::Deserialize;

use super::{
    _entities::course_translations,
    courses::{self, CourseInput, Draft, ModuleDraft},
    training_fields,
};

#[derive(Debug, Deserialize)]
pub struct ImportedModule {
    pub title: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct ImportedCourse {
    /// Key of the training field.
    pub field: String,
    pub title: String,
    pub source_url: String,
    pub duration_hours: Option<i64>,
    pub duration_days: Option<i64>,
    pub online: bool,
    pub onsite: bool,
    pub intro: String,
    pub objectives: String,
    pub modules: Vec<ImportedModule>,
}

pub struct Report {
    pub created: Vec<courses::Model>,
    /// Already in the catalogue: same source address or same title.
    pub skipped: usize,
}

impl ImportedCourse {
    fn into_draft(self, field_id: i64) -> Draft {
        let number = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
        Draft {
            field_id,
            duration_hours: number(self.duration_hours),
            duration_days: number(self.duration_days),
            mode_online: self.online,
            mode_onsite: self.onsite,
            source_url: self.source_url,
            title_ar: self.title,
            intro_ar: self.intro,
            objectives_ar: self.objectives,
            modules: self
                .modules
                .into_iter()
                .map(|module| ModuleDraft {
                    title_ar: module.title,
                    description_ar: module.description,
                    ..ModuleDraft::default()
                })
                .collect(),
            ..Draft::default()
        }
    }
}

/// Adds the courses the catalogue does not have yet, published on `site_id` if
/// one is given. Every entry is checked before the first one is written, and a
/// course that is already there is left as it is, edits included.
///
/// # Errors
///
/// A missing training field or an entry the course form would refuse (nothing
/// is written), or a database error.
pub async fn run(
    db: &DatabaseConnection,
    entries: Vec<ImportedCourse>,
    site_id: Option<i64>,
) -> Result<Report> {
    let fields = training_fields::Model::all(db).await?;
    let mut urls: HashSet<String> = courses::Entity::find()
        .all(db)
        .await?
        .into_iter()
        .filter_map(|course| course.source_url)
        .collect();
    let mut titles: HashSet<String> = course_translations::Entity::find()
        .filter(course_translations::Column::Locale.eq("ar"))
        .all(db)
        .await?
        .into_iter()
        .map(|text| text.title)
        .collect();

    let mut inputs: Vec<CourseInput> = Vec::new();
    let mut skipped = 0;
    for entry in entries {
        let title = entry.title.trim().to_string();
        let url = entry.source_url.trim().to_string();
        if urls.contains(&url) || titles.contains(&title) {
            skipped += 1;
            continue;
        }
        let field_id = fields
            .iter()
            .find(|field| field.key == entry.field)
            .map(|field| field.id)
            .ok_or_else(|| {
                Error::string(&format!("{title}: no training field `{}`", entry.field))
            })?;
        let input = entry
            .into_draft(field_id)
            .validate()
            .map_err(|message| Error::string(&format!("{title}: {message}")))?;
        inputs.push(input);
        titles.insert(title);
        if !url.is_empty() {
            urls.insert(url);
        }
    }

    let mut created = Vec::with_capacity(inputs.len());
    for input in inputs {
        let course = courses::Model::save(db, None, &input).await?;
        if let Some(site_id) = site_id {
            course.set_published(db, site_id, true).await?;
        }
        created.push(course);
    }
    Ok(Report { created, skipped })
}
