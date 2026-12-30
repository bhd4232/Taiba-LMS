//! Who did what, so a new manager can see what the last one changed. Rows are
//! only ever added.

use loco_rs::prelude::*;

pub use super::_entities::activity_logs::{self, ActiveModel, Column, Entity, Model};
pub type ActivityLogs = Entity;

/// How many rows the log screen shows.
const SHOWN: u64 = 200;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// `action` and `subject` are what staff read, e.g. "حذف" and "دورة".
    pub async fn record(
        db: &DatabaseConnection,
        user_name: &str,
        action: &str,
        subject: &str,
        title: &str,
    ) -> ModelResult<()> {
        ActiveModel {
            user_name: ActiveValue::set(user_name.to_string()),
            action: ActiveValue::set(action.to_string()),
            subject: ActiveValue::set(subject.to_string()),
            title: ActiveValue::set(title.chars().take(200).collect()),
            ..Default::default()
        }
        .insert(db)
        .await?;
        Ok(())
    }

    /// Newest first.
    pub async fn recent(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .order_by_desc(Column::Id)
            .limit(SHOWN)
            .all(db)
            .await?)
    }
}
