//! What visitors send from the "apply" form. It holds personal data, so only a
//! site's admin reads it.

use loco_rs::prelude::*;
use serde::Deserialize;

pub use super::_entities::applications::{self, ActiveModel, Column, Entity, Model};
pub type Applications = Entity;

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

/// How many applications one address may send in an hour.
const PER_HOUR: u64 = 5;

/// Status keys and what staff see, in the order of the work.
pub const STATUSES: &[(&str, &str)] = &[
    ("new", "جديد"),
    ("contacted", "تم التواصل"),
    ("accepted", "مقبول"),
    ("rejected", "مرفوض"),
];

#[derive(Debug, Default, Clone, Deserialize, serde::Serialize)]
pub struct Request {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub message: String,
    pub consent: Option<String>,
    /// Hidden from people; only form-filling robots write in it.
    #[serde(default)]
    pub website: String,
}

impl Request {
    /// # Errors
    /// What to tell the visitor, in the page's language.
    pub fn check(&self, locale: &str) -> std::result::Result<Self, &'static str> {
        let en = locale == "en";
        let clean =
            |value: &str, max: usize| -> String { value.trim().chars().take(max).collect() };
        let request = Self {
            name: clean(&self.name, 120),
            phone: clean(&self.phone, 30),
            email: clean(&self.email, 200),
            city: clean(&self.city, 100),
            message: clean(&self.message, 2000),
            consent: self.consent.clone(),
            website: self.website.clone(),
        };
        if request.name.chars().count() < 3 {
            return Err(if en {
                "Please write your full name"
            } else {
                "اكتب اسمك الكامل"
            });
        }
        let digits = request.phone.chars().filter(char::is_ascii_digit).count();
        if digits < 8
            || !request
                .phone
                .chars()
                .all(|c| c.is_ascii_digit() || " +-()".contains(c))
        {
            return Err(if en {
                "Please write a valid mobile number"
            } else {
                "اكتب رقم جوال صحيحاً"
            });
        }
        if !request.email.is_empty() && !request.email.contains('@') {
            return Err(if en {
                "The email address is not valid"
            } else {
                "البريد الإلكتروني غير صحيح"
            });
        }
        if request.consent.is_none() {
            return Err(if en {
                "Please agree to be contacted"
            } else {
                "يلزم الموافقة على التواصل معك"
            });
        }
        Ok(request)
    }
}

/// What the application is about.
#[derive(Debug, Clone)]
pub struct Subject {
    /// `course`, `diploma`, or `general`.
    pub kind: &'static str,
    pub id: Option<i64>,
    pub title: String,
}

impl Model {
    pub async fn too_many_from(db: &DatabaseConnection, ip: &str) -> ModelResult<bool> {
        let since = chrono::Utc::now() - chrono::Duration::hours(1);
        let recent = Entity::find()
            .filter(Column::Ip.eq(ip))
            .filter(Column::CreatedAt.gt(since))
            .count(db)
            .await?;
        Ok(recent >= PER_HOUR)
    }

    pub async fn submit(
        db: &DatabaseConnection,
        site_id: i64,
        locale: &str,
        ip: &str,
        subject: Subject,
        request: Request,
    ) -> ModelResult<Self> {
        Ok(ActiveModel {
            site_id: ActiveValue::set(site_id),
            kind: ActiveValue::set(subject.kind.to_string()),
            item_id: ActiveValue::set(subject.id),
            item_title: ActiveValue::set(subject.title),
            name: ActiveValue::set(request.name),
            phone: ActiveValue::set(request.phone),
            email: ActiveValue::set(request.email),
            city: ActiveValue::set(request.city),
            message: ActiveValue::set(request.message),
            locale: ActiveValue::set(locale.to_string()),
            status: ActiveValue::set("new".to_string()),
            ip: ActiveValue::set(ip.to_string()),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// The applications of these sites, newest first.
    pub async fn on_sites(
        db: &DatabaseConnection,
        site_ids: &[i64],
        status: Option<&str>,
    ) -> ModelResult<Vec<Self>> {
        let mut query = Entity::find().filter(Column::SiteId.is_in(site_ids.iter().copied()));
        if let Some(status) = status {
            query = query.filter(Column::Status.eq(status));
        }
        Ok(query.order_by_desc(Column::Id).all(db).await?)
    }

    pub async fn find(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn set_status(self, db: &DatabaseConnection, status: &str) -> ModelResult<()> {
        let mut row = self.into_active_model();
        row.status = ActiveValue::set(status.to_string());
        row.update(db).await?;
        Ok(())
    }
}

/// One cell of a CSV file. A leading `=`, `+`, `-` or `@` would be run as a
/// formula by spreadsheet programs, so such a cell is kept as text.
#[must_use]
pub fn csv_cell(value: &str) -> String {
    let guard = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::{csv_cell, Request};

    #[test]
    fn a_request_needs_a_name_a_phone_and_consent() {
        let good = Request {
            name: "Test Person".into(),
            phone: "0500000000".into(),
            consent: Some("on".into()),
            ..Request::default()
        };
        assert!(good.check("ar").is_ok());
        for bad in [
            Request {
                name: "a".into(),
                ..good.clone()
            },
            Request {
                phone: "12".into(),
                ..good.clone()
            },
            Request {
                consent: None,
                ..good.clone()
            },
        ] {
            assert!(bad.check("en").is_err());
        }
    }

    #[test]
    fn spreadsheet_formulas_are_defused() {
        assert_eq!(csv_cell("=1+1"), "\"'=1+1\"");
        assert_eq!(csv_cell("a\"b"), "\"a\"\"b\"");
    }
}
