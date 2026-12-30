//! Deleted courses, diplomas and list entries, kept so they can be put back.

use std::collections::HashMap;

use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

pub use super::_entities::trash_items::{self, ActiveModel, Column, Entity, Model};
use super::{courses, diploma_draft::DiplomaDraft, diplomas, entries};
pub type TrashItems = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

/// Everything needed to create the thing again.
#[derive(Debug, Serialize, Deserialize)]
pub enum Kept {
    Course {
        draft: courses::Draft,
        sites: Vec<i64>,
    },
    Diploma {
        draft: DiplomaDraft,
        sites: Vec<i64>,
    },
    Entry {
        site_id: i64,
        collection: String,
        position: i64,
        data: HashMap<String, String>,
    },
}

impl Kept {
    const fn kind(&self) -> &'static str {
        match self {
            Self::Course { .. } => "دورة",
            Self::Diploma { .. } => "دبلوم",
            Self::Entry { .. } => "عنصر قائمة",
        }
    }
}

impl Model {
    pub async fn keep(
        db: &DatabaseConnection,
        title: &str,
        deleted_by: &str,
        kept: &Kept,
    ) -> ModelResult<()> {
        ActiveModel {
            kind: ActiveValue::set(kept.kind().to_string()),
            title: ActiveValue::set(title.to_string()),
            payload: ActiveValue::set(
                serde_json::to_string(kept).map_err(|e| ModelError::Any(e.into()))?,
            ),
            deleted_by: ActiveValue::set(deleted_by.to_string()),
            ..Default::default()
        }
        .insert(db)
        .await?;
        Ok(())
    }

    /// Newest first.
    pub async fn all(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(Entity::find().order_by_desc(Column::Id).all(db).await?)
    }

    pub async fn find(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub fn kept(&self) -> ModelResult<Kept> {
        serde_json::from_str(&self.payload).map_err(|e| ModelError::Any(e.into()))
    }

    /// Creates the thing again, unpublished, and removes it from the trash.
    /// Publishing it again is a separate, deliberate step.
    pub async fn restore(self, db: &DatabaseConnection) -> Result<()> {
        match self.kept()? {
            Kept::Course { draft, .. } => {
                let input = draft.validate().map_err(|m| Error::string(&m))?;
                courses::Model::save(db, None, &input).await?;
            }
            Kept::Diploma { draft, .. } => {
                let input = draft.validate().map_err(|m| Error::string(&m))?;
                diplomas::Model::save(db, None, &input).await?;
            }
            Kept::Entry {
                site_id,
                collection,
                position,
                data,
            } => {
                let input = entries::Input {
                    position,
                    published: false,
                    data: serde_json::to_string(&data)?,
                };
                entries::Model::create(db, site_id, &collection, input).await?;
            }
        }
        self.delete(db).await.map_err(ModelError::from)?;
        Ok(())
    }
}
