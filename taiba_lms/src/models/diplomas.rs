//! Diploma programmes, shared by the sites like courses are.

use std::collections::HashMap;

use loco_rs::prelude::*;

pub use super::_entities::diplomas::{self, ActiveModel, Column, Entity, Model};
use super::_entities::{diploma_sites, diploma_translations};
use super::diploma_draft::{DiplomaDraft, DiplomaInput, LocaleDraft, Semester};
pub type Diplomas = Entity;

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

/// One diploma in one language.
pub type Text = diploma_translations::Model;

impl diploma_translations::Model {
    #[must_use]
    pub fn semester_cards(&self) -> Vec<Semester> {
        serde_json::from_str(&self.semesters).unwrap_or_default()
    }

    /// The long text stored under a key of `diploma_draft::PARTS`.
    #[must_use]
    pub fn part(&self, key: &str) -> &str {
        match key {
            "summary" => &self.summary,
            "overview" => &self.overview,
            "audience" => &self.audience,
            "importance" => &self.importance,
            "careers" => &self.careers,
            "sectors" => &self.sectors,
            "advantages" => &self.advantages,
            "plan" => &self.plan,
            _ => "",
        }
    }

    fn to_draft(&self) -> LocaleDraft {
        LocaleDraft {
            title: self.title.clone(),
            slug: self.slug.clone(),
            parts: super::diploma_draft::PARTS
                .iter()
                .map(|(key, _, _)| ((*key).to_string(), self.part(key).to_string()))
                .collect::<HashMap<_, _>>(),
            semesters: self.semester_cards(),
        }
    }
}

/// `base`, or `base-2`, `base-3`, ... whichever no other diploma uses.
async fn free_slug<C: ConnectionTrait>(
    db: &C,
    locale: &str,
    base: &str,
    diploma_id: i64,
) -> ModelResult<String> {
    let mut slug = base.to_string();
    let mut n = 1;
    while diploma_translations::Entity::find()
        .filter(diploma_translations::Column::Locale.eq(locale))
        .filter(diploma_translations::Column::Slug.eq(slug.as_str()))
        .filter(diploma_translations::Column::DiplomaId.ne(diploma_id))
        .one(db)
        .await?
        .is_some()
    {
        n += 1;
        slug = format!("{base}-{n}");
    }
    Ok(slug)
}

async fn insert_text<C: ConnectionTrait>(
    db: &C,
    diploma_id: i64,
    locale: &str,
    text: &LocaleDraft,
) -> ModelResult<()> {
    let part = |key: &str| ActiveValue::set(text.part(key).to_string());
    diploma_translations::ActiveModel {
        diploma_id: ActiveValue::set(diploma_id),
        locale: ActiveValue::set(locale.to_string()),
        title: ActiveValue::set(text.title.clone()),
        slug: ActiveValue::set(free_slug(db, locale, &text.wanted_slug(), diploma_id).await?),
        summary: part("summary"),
        overview: part("overview"),
        audience: part("audience"),
        importance: part("importance"),
        careers: part("careers"),
        sectors: part("sectors"),
        advantages: part("advantages"),
        plan: part("plan"),
        semesters: ActiveValue::set(
            serde_json::to_string(&text.semesters).map_err(|e| ModelError::Any(e.into()))?,
        ),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

impl Model {
    pub async fn find(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Creates a diploma, or rewrites the one with `id`, in one transaction.
    pub async fn save(
        db: &DatabaseConnection,
        id: Option<i64>,
        input: &DiplomaInput,
    ) -> ModelResult<Self> {
        let txn = db.begin().await?;
        let mut diploma = match id {
            Some(id) => Entity::find_by_id(id)
                .one(&txn)
                .await?
                .ok_or(ModelError::EntityNotFound)?
                .into_active_model(),
            None => <ActiveModel as ActiveModelTrait>::default(),
        };
        diploma.accredited = ActiveValue::set(input.accredited);
        diploma.featured = ActiveValue::set(input.featured);
        diploma.image = ActiveValue::set(input.image.clone());
        diploma.position = ActiveValue::set(input.position);
        let diploma = if id.is_some() {
            diploma.update(&txn).await?
        } else {
            diploma.insert(&txn).await?
        };
        diploma_translations::Entity::delete_many()
            .filter(diploma_translations::Column::DiplomaId.eq(diploma.id))
            .exec(&txn)
            .await?;
        insert_text(&txn, diploma.id, "ar", &input.ar).await?;
        if let Some(en) = &input.en {
            insert_text(&txn, diploma.id, "en", en).await?;
        }
        txn.commit().await?;
        Ok(diploma)
    }

    pub async fn translation(
        &self,
        db: &DatabaseConnection,
        locale: &str,
    ) -> ModelResult<Option<Text>> {
        Ok(diploma_translations::Entity::find()
            .filter(diploma_translations::Column::DiplomaId.eq(self.id))
            .filter(diploma_translations::Column::Locale.eq(locale))
            .one(db)
            .await?)
    }

    pub async fn draft(&self, db: &DatabaseConnection) -> ModelResult<DiplomaDraft> {
        let text = |found: Option<Text>| found.map(|t| t.to_draft()).unwrap_or_default();
        Ok(DiplomaDraft {
            accredited: self.accredited,
            featured: self.featured,
            image: self.image.clone().unwrap_or_default(),
            position: self.position,
            ar: text(self.translation(db, "ar").await?),
            en: text(self.translation(db, "en").await?),
        })
    }

    /// Every diploma with its Arabic name and the sites it is live on.
    pub async fn overview(db: &DatabaseConnection) -> ModelResult<Vec<(Self, String, Vec<i64>)>> {
        let diplomas = Entity::find()
            .order_by_asc(Column::Position)
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        let names: HashMap<i64, String> = diploma_translations::Entity::find()
            .filter(diploma_translations::Column::Locale.eq("ar"))
            .all(db)
            .await?
            .into_iter()
            .map(|text| (text.diploma_id, text.title))
            .collect();
        let live = diploma_sites::Entity::find()
            .filter(diploma_sites::Column::Published.eq(true))
            .all(db)
            .await?;
        Ok(diplomas
            .into_iter()
            .map(|diploma| {
                let title = names.get(&diploma.id).cloned().unwrap_or_default();
                let sites = live
                    .iter()
                    .filter(|row| row.diploma_id == diploma.id)
                    .map(|row| row.site_id)
                    .collect();
                (diploma, title, sites)
            })
            .collect())
    }

    /// The diplomas live on a site that have a text in this language, in order.
    pub async fn list_published(
        db: &DatabaseConnection,
        site_id: i64,
        locale: &str,
    ) -> ModelResult<Vec<(Self, Text)>> {
        let ids: Vec<i64> = diploma_sites::Entity::find()
            .filter(diploma_sites::Column::SiteId.eq(site_id))
            .filter(diploma_sites::Column::Published.eq(true))
            .all(db)
            .await?
            .into_iter()
            .map(|row| row.diploma_id)
            .collect();
        let mut texts: HashMap<i64, Text> = diploma_translations::Entity::find()
            .filter(diploma_translations::Column::Locale.eq(locale))
            .filter(diploma_translations::Column::DiplomaId.is_in(ids.iter().copied()))
            .all(db)
            .await?
            .into_iter()
            .map(|text| (text.diploma_id, text))
            .collect();
        Ok(Entity::find()
            .filter(Column::Id.is_in(ids))
            .order_by_asc(Column::Position)
            .order_by_asc(Column::Id)
            .all(db)
            .await?
            .into_iter()
            .filter_map(|diploma| texts.remove(&diploma.id).map(|text| (diploma, text)))
            .collect())
    }

    /// The diploma shown at this address, if it is live on the site.
    pub async fn find_published(
        db: &DatabaseConnection,
        site_id: i64,
        locale: &str,
        slug: &str,
    ) -> ModelResult<Option<(Self, Text)>> {
        let Some(text) = diploma_translations::Entity::find()
            .filter(diploma_translations::Column::Locale.eq(locale))
            .filter(diploma_translations::Column::Slug.eq(slug))
            .one(db)
            .await?
        else {
            return Ok(None);
        };
        let diploma = Self::find(db, text.diploma_id).await?;
        let live = diploma.published_site_ids(db).await?.contains(&site_id);
        Ok(live.then_some((diploma, text)))
    }

    pub async fn published_site_ids(&self, db: &DatabaseConnection) -> ModelResult<Vec<i64>> {
        Ok(diploma_sites::Entity::find()
            .filter(diploma_sites::Column::DiplomaId.eq(self.id))
            .filter(diploma_sites::Column::Published.eq(true))
            .all(db)
            .await?
            .into_iter()
            .map(|row| row.site_id)
            .collect())
    }

    pub async fn set_published(
        &self,
        db: &DatabaseConnection,
        site_id: i64,
        published: bool,
    ) -> ModelResult<()> {
        let row = diploma_sites::Entity::find()
            .filter(diploma_sites::Column::DiplomaId.eq(self.id))
            .filter(diploma_sites::Column::SiteId.eq(site_id))
            .one(db)
            .await?;
        if let Some(row) = row {
            let mut row = row.into_active_model();
            row.published = ActiveValue::set(published);
            row.update(db).await?;
        } else {
            diploma_sites::ActiveModel {
                diploma_id: ActiveValue::set(self.id),
                site_id: ActiveValue::set(site_id),
                published: ActiveValue::set(published),
                ..Default::default()
            }
            .insert(db)
            .await?;
        }
        Ok(())
    }

    pub async fn remove(self, db: &DatabaseConnection) -> ModelResult<()> {
        self.delete(db).await?;
        Ok(())
    }
}
