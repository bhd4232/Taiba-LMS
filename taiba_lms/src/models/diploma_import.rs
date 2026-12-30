//! Diplomas from the client's text file, in the shape that
//! `seed-data/extract_diplomas.py` writes.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use serde::Deserialize;

use super::{
    _entities::diploma_translations,
    diploma_draft::{DiplomaDraft, LocaleDraft},
    diplomas,
};

#[derive(Debug, Deserialize)]
pub struct ImportedText {
    pub title: String,
    #[serde(flatten)]
    pub parts: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct ImportedDiploma {
    pub accredited: bool,
    pub ar: ImportedText,
    pub en: ImportedText,
}

pub struct Report {
    pub created: Vec<diplomas::Model>,
    /// Already there under the same Arabic name.
    pub skipped: usize,
}

impl ImportedDiploma {
    fn into_draft(self, position: i64) -> DiplomaDraft {
        let text = |text: ImportedText| LocaleDraft {
            title: text.title,
            parts: text.parts,
            ..LocaleDraft::default()
        };
        DiplomaDraft {
            accredited: self.accredited,
            position,
            ar: text(self.ar),
            en: text(self.en),
            ..DiplomaDraft::default()
        }
    }
}

/// Adds the diplomas that are not there yet, published on `site_id` if one is
/// given. Every entry is checked before the first one is written, and a diploma
/// that is already there is left as it is, edits included.
///
/// # Errors
///
/// An entry the diploma form would refuse (nothing is written), or a database
/// error.
pub async fn run(
    db: &DatabaseConnection,
    entries: Vec<ImportedDiploma>,
    site_id: Option<i64>,
) -> Result<Report> {
    let mut known: HashSet<String> = diploma_translations::Entity::find()
        .filter(diploma_translations::Column::Locale.eq("ar"))
        .all(db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|text| text.title)
        .collect();

    let mut inputs = Vec::new();
    let mut skipped = 0;
    for (index, entry) in entries.into_iter().enumerate() {
        let draft = entry.into_draft(i64::try_from(index).unwrap_or_default() + 1);
        let input = draft
            .validate()
            .map_err(|message| Error::string(&format!("entry {}: {message}", index + 1)))?;
        if known.insert(input.ar.title.clone()) {
            inputs.push(input);
        } else {
            skipped += 1;
        }
    }

    let mut created = Vec::new();
    for input in inputs {
        let diploma = diplomas::Model::save(db, None, &input).await?;
        if let Some(site_id) = site_id {
            diploma.set_published(db, site_id, true).await?;
        }
        created.push(diploma);
    }
    Ok(Report { created, skipped })
}
