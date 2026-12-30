//! One item of a repeating list (a question, a branch, a news item...), per
//! site. Which fields it has is declared in `site_pages`.

use std::collections::HashMap;

use loco_rs::prelude::*;

pub use super::_entities::entries::{self, ActiveModel, Column, Entity, Model};
use super::page_fields;
pub type Entries = Entity;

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

/// The stored name of a value: `field.locale`, `field.` when shared.
fn slot(key: &str, locale: &str) -> String {
    format!("{key}.{locale}")
}

/// A checked form as the JSON that is stored.
#[must_use]
pub fn pack(values: &[page_fields::Entry]) -> String {
    let map: HashMap<String, &str> = values
        .iter()
        .map(|value| (slot(value.key, value.locale), value.value.as_str()))
        .collect();
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}

/// What the form holds for a new or edited entry.
pub struct Input {
    pub position: i64,
    pub published: bool,
    pub data: String,
}

impl Model {
    #[must_use]
    pub fn values(&self) -> HashMap<String, String> {
        serde_json::from_str(&self.data).unwrap_or_default()
    }

    /// The text of a field, or an empty string.
    #[must_use]
    pub fn text(values: &HashMap<String, String>, key: &str, locale: &str) -> String {
        values.get(&slot(key, locale)).cloned().unwrap_or_default()
    }

    pub async fn list(
        db: &DatabaseConnection,
        site_id: i64,
        collection: &str,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Collection.eq(collection))
            .order_by_asc(Column::Position)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    pub async fn published(
        db: &DatabaseConnection,
        site_id: i64,
        collection: &str,
    ) -> ModelResult<Vec<Self>> {
        Ok(Self::list(db, site_id, collection)
            .await?
            .into_iter()
            .filter(|entry| entry.published)
            .collect())
    }

    pub async fn find(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn create(
        db: &DatabaseConnection,
        site_id: i64,
        collection: &str,
        input: Input,
    ) -> ModelResult<Self> {
        Ok(ActiveModel {
            site_id: ActiveValue::set(site_id),
            collection: ActiveValue::set(collection.to_string()),
            position: ActiveValue::set(input.position),
            published: ActiveValue::set(input.published),
            data: ActiveValue::set(input.data),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    pub async fn change(self, db: &DatabaseConnection, input: Input) -> ModelResult<Self> {
        let mut row = self.into_active_model();
        row.position = ActiveValue::set(input.position);
        row.published = ActiveValue::set(input.published);
        row.data = ActiveValue::set(input.data);
        Ok(row.update(db).await?)
    }
}
