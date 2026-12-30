//! Uploaded pictures. The file goes to the app's storage under a random name;
//! the row keeps what staff called it.

use std::path::PathBuf;

use axum::body::Bytes;
use loco_rs::prelude::*;

pub use super::_entities::images::{self, ActiveModel, Column, Entity, Model};
use super::_entities::{contents, diplomas, training_fields};
pub type Images = Entity;

pub const MAX_BYTES: usize = 5 * 1024 * 1024;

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

/// The content type and extension, read from the file's first bytes. Only
/// these three kinds are accepted: no SVG, which can carry scripts.
#[must_use]
pub fn sniff(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

impl Model {
    #[must_use]
    pub fn url(&self) -> String {
        format!("/media/{}", self.filename)
    }

    /// Stores an upload. The inner error is a message for the uploader.
    pub async fn add(
        ctx: &AppContext,
        user_id: i64,
        title: &str,
        bytes: Bytes,
    ) -> Result<std::result::Result<Self, &'static str>> {
        if bytes.len() > MAX_BYTES {
            return Ok(Err("الملف أكبر من 5 ميجابايت"));
        }
        let Some((content_type, extension)) = sniff(&bytes) else {
            return Ok(Err("الملف ليس صورة JPG أو PNG أو WEBP"));
        };
        let filename = format!("{}.{extension}", uuid::Uuid::new_v4().simple());
        ctx.storage
            .upload(&PathBuf::from(&filename), &bytes)
            .await
            .map_err(|err| Error::string(&err.to_string()))?;
        let title: String = if title.is_empty() {
            "صورة".to_string()
        } else {
            title.chars().take(120).collect()
        };
        let image = ActiveModel {
            filename: ActiveValue::set(filename),
            content_type: ActiveValue::set(content_type.to_string()),
            size: ActiveValue::set(i64::try_from(bytes.len()).unwrap_or(i64::MAX)),
            title: ActiveValue::set(title),
            uploaded_by: ActiveValue::set(Some(user_id)),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .map_err(ModelError::from)?;
        Ok(Ok(image))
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

    pub async fn find_by_filename(
        db: &DatabaseConnection,
        filename: &str,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::Filename.eq(filename))
            .one(db)
            .await?)
    }

    /// Whether any page text, diploma or training field shows this picture.
    pub async fn is_in_use(&self, db: &DatabaseConnection) -> ModelResult<bool> {
        let name = self.filename.as_str();
        Ok(contents::Entity::find()
            .filter(contents::Column::Value.eq(name))
            .one(db)
            .await?
            .is_some()
            || diplomas::Entity::find()
                .filter(diplomas::Column::Image.eq(name))
                .one(db)
                .await?
                .is_some()
            || training_fields::Entity::find()
                .filter(training_fields::Column::Image.eq(name))
                .one(db)
                .await?
                .is_some())
    }

    pub async fn remove(self, ctx: &AppContext) -> Result<()> {
        let path = PathBuf::from(&self.filename);
        self.delete(&ctx.db).await.map_err(ModelError::from)?;
        ctx.storage
            .delete(&path)
            .await
            .map_err(|err| Error::string(&err.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::sniff;

    #[test]
    fn only_real_pictures_are_recognised() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some(("image/png", "png")));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(("image/webp", "webp")));
    }
}
