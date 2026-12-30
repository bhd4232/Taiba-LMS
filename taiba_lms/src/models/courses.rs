//! Courses: one catalogue shared by the sites. The fields mirror the ACF group
//! of the WordPress site, so its courses can be imported.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

pub use super::_entities::courses::{self, ActiveModel, Column, Entity, Model};
use super::_entities::{
    course_modules, course_sites, course_translations, module_translations, training_fields,
};
pub type Courses = Entity;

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

const TITLE_MAX: usize = 200;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ModuleDraft {
    pub title_ar: String,
    pub description_ar: String,
    pub title_en: String,
    pub description_en: String,
}

/// The course form as typed, so a rejected submission is shown back unchanged.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Draft {
    pub field_id: i64,
    /// Shown on the home page.
    pub featured: bool,
    pub duration_hours: String,
    pub duration_days: String,
    pub mode_online: bool,
    pub mode_onsite: bool,
    pub source_url: String,
    pub title_ar: String,
    pub slug_ar: String,
    pub intro_ar: String,
    pub objectives_ar: String,
    pub title_en: String,
    pub slug_en: String,
    pub intro_en: String,
    pub objectives_en: String,
    pub modules: Vec<ModuleDraft>,
}

#[derive(Debug)]
pub struct Text {
    pub title: String,
    pub slug: String,
    pub intro: String,
    pub objectives: String,
}

#[derive(Debug)]
pub struct ModuleText {
    pub title: String,
    pub description: String,
}

#[derive(Debug)]
pub struct ModuleInput {
    pub ar: ModuleText,
    pub en: Option<ModuleText>,
}

/// A draft that passed validation. Only this can be saved.
#[derive(Debug)]
pub struct CourseInput {
    field_id: i64,
    featured: bool,
    duration_hours: Option<i64>,
    duration_days: Option<i64>,
    delivery_modes: String,
    source_url: Option<String>,
    ar: Text,
    en: Option<Text>,
    modules: Vec<ModuleInput>,
}

fn number(value: &str, label: &str) -> std::result::Result<Option<i64>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<i64>()
        .ok()
        .filter(|n| (0..=10_000).contains(n))
        .map(Some)
        .ok_or_else(|| format!("{label}: أدخل رقماً صحيحاً"))
}

fn title(value: &str) -> std::result::Result<String, String> {
    let value = value.trim();
    if value.chars().count() > TITLE_MAX {
        return Err("العنوان طويل جداً".to_string());
    }
    Ok(value.to_string())
}

impl Draft {
    /// # Errors
    /// The message to show above the form.
    pub fn validate(&self) -> std::result::Result<CourseInput, String> {
        let title_ar = title(&self.title_ar)?;
        if title_ar.is_empty() {
            return Err("عنوان الدورة بالعربية مطلوب".to_string());
        }

        // The link is rendered on the public page, so only web addresses pass:
        // no `javascript:` and friends.
        let url = self.source_url.trim();
        if !(url.is_empty() || url.starts_with("https://") || url.starts_with("http://")) {
            return Err("رابط التسجيل يجب أن يبدأ بـ https://".to_string());
        }

        let title_en = title(&self.title_en)?;
        let has_en = !self.intro_en.trim().is_empty() || !self.objectives_en.trim().is_empty();
        if title_en.is_empty() && has_en {
            return Err("أضف العنوان الإنجليزي أو احذف النص الإنجليزي".to_string());
        }
        let en = (!title_en.is_empty()).then(|| Text {
            title: title_en,
            slug: self.slug_en.trim().to_string(),
            intro: self.intro_en.trim().to_string(),
            objectives: self.objectives_en.trim().to_string(),
        });

        let mut modules = Vec::new();
        for module in &self.modules {
            let ar = ModuleText {
                title: title(&module.title_ar)?,
                description: module.description_ar.trim().to_string(),
            };
            let en = ModuleText {
                title: title(&module.title_en)?,
                description: module.description_en.trim().to_string(),
            };
            let empty_en = en.title.is_empty() && en.description.is_empty();
            if ar.title.is_empty() {
                if ar.description.is_empty() && empty_en {
                    continue; // an untouched card
                }
                return Err("كل محور يحتاج عنواناً بالعربية".to_string());
            }
            if en.title.is_empty() && !en.description.is_empty() {
                return Err("أضف العنوان الإنجليزي للمحور".to_string());
            }
            modules.push(ModuleInput {
                ar,
                en: (!empty_en).then_some(en),
            });
        }

        let delivery_modes = [(self.mode_online, "online"), (self.mode_onsite, "onsite")]
            .into_iter()
            .filter_map(|(on, mode)| on.then_some(mode))
            .collect::<Vec<_>>()
            .join(",");

        Ok(CourseInput {
            field_id: self.field_id,
            featured: self.featured,
            duration_hours: number(&self.duration_hours, "عدد الساعات")?,
            duration_days: number(&self.duration_days, "عدد الأيام")?,
            delivery_modes,
            source_url: (!url.is_empty()).then(|| url.to_string()),
            ar: Text {
                title: title_ar,
                slug: self.slug_ar.trim().to_string(),
                intro: self.intro_ar.trim().to_string(),
                objectives: self.objectives_ar.trim().to_string(),
            },
            en,
            modules,
        })
    }
}

/// Letters and digits of any script, joined by single hyphens.
#[must_use]
pub fn slugify(text: &str) -> String {
    let slug = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    let slug: String = slug.chars().take(80).collect();
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "course".to_string()
    } else {
        slug.to_string()
    }
}

/// `base`, or `base-2`, `base-3`, ... whichever no other course uses.
async fn free_slug<C: ConnectionTrait>(
    db: &C,
    locale: &str,
    base: &str,
    course_id: i64,
) -> ModelResult<String> {
    let mut slug = base.to_string();
    let mut n = 1;
    while course_translations::Entity::find()
        .filter(course_translations::Column::Locale.eq(locale))
        .filter(course_translations::Column::Slug.eq(slug.as_str()))
        .filter(course_translations::Column::CourseId.ne(course_id))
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
    course_id: i64,
    locale: &str,
    text: &Text,
) -> ModelResult<()> {
    let wanted = slugify(if text.slug.is_empty() {
        &text.title
    } else {
        &text.slug
    });
    course_translations::ActiveModel {
        course_id: ActiveValue::set(course_id),
        locale: ActiveValue::set(locale.to_string()),
        title: ActiveValue::set(text.title.clone()),
        slug: ActiveValue::set(free_slug(db, locale, &wanted, course_id).await?),
        intro: ActiveValue::set(text.intro.clone()),
        objectives: ActiveValue::set(text.objectives.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

async fn insert_module_text<C: ConnectionTrait>(
    db: &C,
    module_id: i64,
    locale: &str,
    text: &ModuleText,
) -> ModelResult<()> {
    module_translations::ActiveModel {
        module_id: ActiveValue::set(module_id),
        locale: ActiveValue::set(locale.to_string()),
        title: ActiveValue::set(text.title.clone()),
        description: ActiveValue::set(text.description.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// One line of the admin course list.
pub struct Overview {
    pub course: Model,
    pub title: String,
    pub published_on: Vec<i64>,
}

impl Model {
    pub async fn find(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| ModelError::EntityNotFound)
    }

    /// Creates the course (`id` is `None`) or replaces its content. All or
    /// nothing: texts and modules are written in one transaction.
    pub async fn save(
        db: &DatabaseConnection,
        id: Option<i64>,
        input: &CourseInput,
    ) -> ModelResult<Self> {
        let txn = db.begin().await?;

        if training_fields::Entity::find_by_id(input.field_id)
            .one(&txn)
            .await?
            .is_none()
        {
            return Err(ModelError::EntityNotFound);
        }

        let mut record = match id {
            Some(id) => Entity::find_by_id(id)
                .one(&txn)
                .await?
                .ok_or_else(|| ModelError::EntityNotFound)?
                .into_active_model(),
            None => <ActiveModel as ActiveModelTrait>::default(),
        };
        record.field_id = ActiveValue::set(input.field_id);
        record.featured = ActiveValue::set(Some(input.featured));
        record.duration_hours = ActiveValue::set(input.duration_hours);
        record.duration_days = ActiveValue::set(input.duration_days);
        record.delivery_modes = ActiveValue::set(input.delivery_modes.clone());
        record.source_url = ActiveValue::set(input.source_url.clone());
        let course = if id.is_some() {
            record.update(&txn).await?
        } else {
            record.insert(&txn).await?
        };

        course_translations::Entity::delete_many()
            .filter(course_translations::Column::CourseId.eq(course.id))
            .exec(&txn)
            .await?;
        insert_text(&txn, course.id, "ar", &input.ar).await?;
        if let Some(en) = &input.en {
            insert_text(&txn, course.id, "en", en).await?;
        }

        // Their translations go with them (ON DELETE CASCADE).
        course_modules::Entity::delete_many()
            .filter(course_modules::Column::CourseId.eq(course.id))
            .exec(&txn)
            .await?;
        for (position, module) in (0..).zip(&input.modules) {
            let row = course_modules::ActiveModel {
                course_id: ActiveValue::set(course.id),
                position: ActiveValue::set(position),
                ..Default::default()
            }
            .insert(&txn)
            .await?;
            insert_module_text(&txn, row.id, "ar", &module.ar).await?;
            if let Some(en) = &module.en {
                insert_module_text(&txn, row.id, "en", en).await?;
            }
        }

        txn.commit().await?;
        Ok(course)
    }

    pub async fn translation(
        &self,
        db: &DatabaseConnection,
        locale: &str,
    ) -> ModelResult<Option<course_translations::Model>> {
        Ok(course_translations::Entity::find()
            .filter(course_translations::Column::CourseId.eq(self.id))
            .filter(course_translations::Column::Locale.eq(locale))
            .one(db)
            .await?)
    }

    /// Modules in their order, each with its texts.
    pub async fn modules(
        &self,
        db: &DatabaseConnection,
    ) -> ModelResult<Vec<(course_modules::Model, Vec<module_translations::Model>)>> {
        let modules = course_modules::Entity::find()
            .filter(course_modules::Column::CourseId.eq(self.id))
            .order_by_asc(course_modules::Column::Position)
            .all(db)
            .await?;
        let mut texts: HashMap<i64, Vec<module_translations::Model>> = HashMap::new();
        for text in module_translations::Entity::find()
            .filter(module_translations::Column::ModuleId.is_in(modules.iter().map(|m| m.id)))
            .all(db)
            .await?
        {
            texts.entry(text.module_id).or_default().push(text);
        }
        Ok(modules
            .into_iter()
            .map(|module| {
                let own = texts.remove(&module.id).unwrap_or_default();
                (module, own)
            })
            .collect())
    }

    /// The stored course, as the form shows it.
    pub async fn draft(&self, db: &DatabaseConnection) -> ModelResult<Draft> {
        let ar = self.translation(db, "ar").await?;
        let en = self.translation(db, "en").await?;
        let modules = self
            .modules(db)
            .await?
            .into_iter()
            .map(|(_, texts)| {
                let mut draft = ModuleDraft::default();
                for text in texts {
                    if text.locale == "en" {
                        draft.title_en = text.title;
                        draft.description_en = text.description;
                    } else {
                        draft.title_ar = text.title;
                        draft.description_ar = text.description;
                    }
                }
                draft
            })
            .collect();
        let has_mode = |mode| self.delivery_modes.split(',').any(|m| m == mode);
        let mut draft = Draft {
            field_id: self.field_id,
            featured: self.featured == Some(true),
            duration_hours: self
                .duration_hours
                .map(|n| n.to_string())
                .unwrap_or_default(),
            duration_days: self
                .duration_days
                .map(|n| n.to_string())
                .unwrap_or_default(),
            mode_online: has_mode("online"),
            mode_onsite: has_mode("onsite"),
            source_url: self.source_url.clone().unwrap_or_default(),
            modules,
            ..Draft::default()
        };
        if let Some(ar) = ar {
            draft.title_ar = ar.title;
            draft.slug_ar = ar.slug;
            draft.intro_ar = ar.intro;
            draft.objectives_ar = ar.objectives;
        }
        if let Some(en) = en {
            draft.title_en = en.title;
            draft.slug_en = en.slug;
            draft.intro_en = en.intro;
            draft.objectives_en = en.objectives;
        }
        Ok(draft)
    }

    pub async fn published_site_ids(&self, db: &DatabaseConnection) -> ModelResult<Vec<i64>> {
        Ok(course_sites::Entity::find()
            .filter(course_sites::Column::CourseId.eq(self.id))
            .filter(course_sites::Column::Published.eq(true))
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
        let existing = course_sites::Entity::find()
            .filter(course_sites::Column::CourseId.eq(self.id))
            .filter(course_sites::Column::SiteId.eq(site_id))
            .one(db)
            .await?;
        if let Some(row) = existing {
            let mut row = row.into_active_model();
            row.published = ActiveValue::set(published);
            row.update(db).await?;
        } else {
            course_sites::ActiveModel {
                course_id: ActiveValue::set(self.id),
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
        Entity::delete_by_id(self.id).exec(db).await?;
        Ok(())
    }

    /// The course behind this address, only if it is published on this site.
    pub async fn find_published(
        db: &DatabaseConnection,
        site_id: i64,
        locale: &str,
        slug: &str,
    ) -> ModelResult<Option<(Self, course_translations::Model)>> {
        let Some(text) = course_translations::Entity::find()
            .filter(course_translations::Column::Locale.eq(locale))
            .filter(course_translations::Column::Slug.eq(slug))
            .one(db)
            .await?
        else {
            return Ok(None);
        };
        let course = Self::find(db, text.course_id).await?;
        if !course.published_site_ids(db).await?.contains(&site_id) {
            return Ok(None);
        }
        Ok(Some((course, text)))
    }

    /// Everything published on a site that has a text in this language.
    pub async fn list_published(
        db: &DatabaseConnection,
        site_id: i64,
        locale: &str,
    ) -> ModelResult<Vec<(Self, course_translations::Model)>> {
        let ids: HashSet<i64> = course_sites::Entity::find()
            .filter(course_sites::Column::SiteId.eq(site_id))
            .filter(course_sites::Column::Published.eq(true))
            .all(db)
            .await?
            .into_iter()
            .map(|row| row.course_id)
            .collect();
        let mut texts: HashMap<i64, course_translations::Model> =
            course_translations::Entity::find()
                .filter(course_translations::Column::Locale.eq(locale))
                .filter(course_translations::Column::CourseId.is_in(ids.iter().copied()))
                .all(db)
                .await?
                .into_iter()
                .map(|text| (text.course_id, text))
                .collect();
        Ok(Entity::find()
            .filter(Column::Id.is_in(ids))
            .order_by_asc(Column::Id)
            .all(db)
            .await?
            .into_iter()
            .filter_map(|course| texts.remove(&course.id).map(|text| (course, text)))
            .collect())
    }

    /// The whole catalogue for the admin list, newest first.
    pub async fn overview(db: &DatabaseConnection) -> ModelResult<Vec<Overview>> {
        let mut titles: HashMap<i64, String> = course_translations::Entity::find()
            .filter(course_translations::Column::Locale.eq("ar"))
            .all(db)
            .await?
            .into_iter()
            .map(|text| (text.course_id, text.title))
            .collect();
        let mut published: HashMap<i64, Vec<i64>> = HashMap::new();
        for row in course_sites::Entity::find()
            .filter(course_sites::Column::Published.eq(true))
            .all(db)
            .await?
        {
            published
                .entry(row.course_id)
                .or_default()
                .push(row.site_id);
        }
        Ok(Entity::find()
            .order_by_desc(Column::Id)
            .all(db)
            .await?
            .into_iter()
            .map(|course| Overview {
                title: titles.remove(&course.id).unwrap_or_default(),
                published_on: published.remove(&course.id).unwrap_or_default(),
                course,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{slugify, Draft, ModuleDraft};

    fn draft() -> Draft {
        Draft {
            title_ar: "دورة".to_string(),
            ..Draft::default()
        }
    }

    #[test]
    fn slugs_keep_arabic_and_drop_punctuation() {
        assert_eq!(slugify("  التحليل (الاستراتيجي)!  "), "التحليل-الاستراتيجي");
        assert_eq!(slugify("PMP: Project Management"), "pmp-project-management");
        assert_eq!(slugify("../<script>"), "script");
        assert_eq!(slugify("!!"), "course");
    }

    #[test]
    fn only_web_links_are_accepted() {
        let mut bad = draft();
        bad.source_url = "javascript:alert(1)".to_string();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn untouched_module_cards_are_dropped() {
        let mut with_blank = draft();
        with_blank.modules = vec![ModuleDraft::default()];
        assert!(with_blank.validate().unwrap().modules.is_empty());
    }

    #[test]
    fn a_module_without_an_arabic_title_is_refused() {
        let mut half = draft();
        half.modules = vec![ModuleDraft {
            title_en: "Only English".to_string(),
            ..ModuleDraft::default()
        }];
        assert!(half.validate().is_err());
    }
}
