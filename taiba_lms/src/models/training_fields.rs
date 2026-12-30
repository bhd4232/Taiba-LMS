use loco_rs::prelude::*;

pub use super::_entities::training_fields::{self, ActiveModel, Column, Entity, Model};
pub type TrainingFields = Entity;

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

impl Model {
    pub async fn all(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .order_by_asc(Column::Position)
            .all(db)
            .await?)
    }

    #[must_use]
    pub fn name(&self, locale: &str) -> String {
        if locale == "en" {
            self.name_en.clone()
        } else {
            self.name_ar.clone()
        }
    }

    pub async fn ensure(
        db: &DatabaseConnection,
        key: &str,
        name_ar: &str,
        name_en: &str,
        position: i64,
    ) -> ModelResult<Self> {
        if let Some(field) = Entity::find().filter(Column::Key.eq(key)).one(db).await? {
            return Ok(field);
        }
        Ok(ActiveModel {
            key: ActiveValue::set(key.to_string()),
            name_ar: ActiveValue::set(name_ar.to_string()),
            name_en: ActiveValue::set(name_en.to_string()),
            position: ActiveValue::set(position),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }
}
