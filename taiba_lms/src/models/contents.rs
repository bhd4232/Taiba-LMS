//! The texts staff fill in, one row per field, site and language. Which fields
//! exist is decided in `page_fields`.

use std::collections::HashMap;

use loco_rs::prelude::*;

pub use super::_entities::contents::{ActiveModel, Column, Entity, Model};
use super::page_fields::{Entry, Section};
pub type Contents = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

/// The stored texts of one section on one site.
#[derive(Debug, Default)]
pub struct Values(HashMap<(String, String), String>);

impl Values {
    /// Empty when nothing was written. `locale` is empty for shared fields.
    #[must_use]
    pub fn get(&self, key: &str, locale: &str) -> &str {
        self.0
            .get(&(key.to_string(), locale.to_string()))
            .map_or("", String::as_str)
    }
}

impl Model {
    pub async fn load(db: &DatabaseConnection, site_id: i64, section: &str) -> ModelResult<Values> {
        let rows = Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Section.eq(section))
            .all(db)
            .await?;
        Ok(Values(
            rows.into_iter()
                .map(|row| ((row.key, row.locale), row.value))
                .collect(),
        ))
    }

    /// Stores exactly these entries for the section; anything not in the list
    /// is cleared.
    pub async fn replace(
        db: &DatabaseConnection,
        site_id: i64,
        section: &Section,
        entries: Vec<Entry>,
    ) -> ModelResult<()> {
        let txn = db.begin().await?;
        Entity::delete_many()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Section.eq(section.key))
            .exec(&txn)
            .await?;
        for entry in entries {
            ActiveModel {
                site_id: ActiveValue::set(site_id),
                section: ActiveValue::set(section.key.to_string()),
                key: ActiveValue::set(entry.key.to_string()),
                locale: ActiveValue::set(entry.locale.to_string()),
                value: ActiveValue::set(entry.value),
                ..Default::default()
            }
            .insert(&txn)
            .await?;
        }
        txn.commit().await?;
        Ok(())
    }
}
