//! Training fields: their admin screens and the public page listing them.
//! The fields are shared by both sites.

use std::collections::HashMap;

use axum::{
    http::{HeaderMap, StatusCode},
    Form,
};
use loco_rs::{auth::session::CurrentUser, prelude::*};
use serde::{Deserialize, Serialize};

use crate::{
    controllers::{
        admin::{access, forbidden},
        public::{localized, site_of, site_view, TONES},
    },
    models::{activity_logs, courses, images, training_fields, users},
    views::{
        admin::ImageOption,
        public::PageView,
        site::{FieldCard, FieldsPage},
    },
};

type SignedIn = CurrentUser<users::Model>;

#[derive(Debug, Serialize)]
struct Row {
    id: i64,
    name_ar: String,
    described: bool,
}

#[derive(Debug, Serialize)]
struct ListPage {
    user_name: String,
    fields: Vec<Row>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FieldForm {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    name_ar: String,
    #[serde(default)]
    name_en: String,
    #[serde(default)]
    description_ar: String,
    #[serde(default)]
    description_en: String,
    #[serde(default)]
    image: String,
}

#[derive(Debug, Serialize)]
struct EditPage {
    user_name: String,
    field: FieldForm,
    images: Vec<ImageOption>,
    error: Option<&'static str>,
}

/// Fields are shared, so changing one needs an admin role.
async fn admin(ctx: &AppContext, user: &users::Model) -> Result<()> {
    if access(ctx, user).await?.is_admin_anywhere() {
        Ok(())
    } else {
        Err(forbidden())
    }
}

async fn find(ctx: &AppContext, id: i64) -> Result<training_fields::Model> {
    training_fields::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .ok_or(Error::NotFound)
}

#[debug_handler]
async fn admin_list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    admin(&ctx, &user).await?;
    let fields = training_fields::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|field| Row {
            id: field.id,
            described: field
                .description_ar
                .as_deref()
                .is_some_and(|text| !text.is_empty()),
            name_ar: field.name_ar,
        })
        .collect();
    format::render().view(
        &v,
        "admin/fields.html",
        ListPage {
            user_name: user.name,
            fields,
        },
    )
}

async fn render_edit(
    ctx: &AppContext,
    v: &TeraView,
    user: &users::Model,
    field: FieldForm,
    error: Option<&'static str>,
) -> Result<Response> {
    let images = images::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|image| ImageOption {
            filename: image.filename,
            title: image.title,
        })
        .collect();
    let status = if error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "admin/field.html",
        EditPage {
            user_name: user.name.clone(),
            field,
            images,
            error,
        },
    )
}

#[debug_handler]
async fn edit(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    admin(&ctx, &user).await?;
    let field = find(&ctx, id).await?;
    let form = FieldForm {
        id,
        name_ar: field.name_ar,
        name_en: field.name_en,
        description_ar: field.description_ar.unwrap_or_default(),
        description_en: field.description_en.unwrap_or_default(),
        image: field.image.unwrap_or_default(),
    };
    render_edit(&ctx, &v, &user, form, None).await
}

#[debug_handler]
async fn update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
    Form(mut form): Form<FieldForm>,
) -> Result<Response> {
    admin(&ctx, &user).await?;
    let field = find(&ctx, id).await?;
    form.id = id;
    if form.name_ar.trim().is_empty() || form.name_en.trim().is_empty() {
        return render_edit(&ctx, &v, &user, form, Some("اسم المجال مطلوب باللغتين")).await;
    }
    let text = |value: &str| {
        let value = value.replace("\r\n", "\n");
        Some(value.trim().chars().take(5000).collect::<String>())
    };
    let mut row = field.into_active_model();
    row.name_ar = ActiveValue::set(form.name_ar.trim().chars().take(120).collect());
    row.name_en = ActiveValue::set(form.name_en.trim().chars().take(120).collect());
    row.description_ar = ActiveValue::set(text(&form.description_ar));
    row.description_en = ActiveValue::set(text(&form.description_en));
    row.image = ActiveValue::set((!form.image.is_empty()).then(|| form.image.clone()));
    row.update(&ctx.db).await.map_err(ModelError::from)?;
    activity_logs::Model::record(&ctx.db, &user.name, "تعديل", "مجال تدريب", &form.name_ar).await?;
    format::redirect("/admin/fields")
}

/// The fields as cards, with how many of this site's courses each holds.
pub(super) async fn cards(ctx: &AppContext, site_id: i64, locale: &str) -> Result<Vec<FieldCard>> {
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for (course, _) in courses::Model::list_published(&ctx.db, site_id, locale).await? {
        *counts.entry(course.field_id).or_default() += 1;
    }
    Ok(training_fields::Model::all(&ctx.db)
        .await?
        .into_iter()
        .enumerate()
        .filter_map(|(position, field)| {
            let count = counts.get(&field.id).copied()?;
            Some(FieldCard {
                name: field.name(locale),
                description: if locale == "en" {
                    field.description_en.unwrap_or_default()
                } else {
                    field.description_ar.unwrap_or_default()
                },
                image: field.image.map(|name| format!("/media/{name}")),
                tone: position % TONES,
                url: format!("{}?field={}", localized("/courses", locale), field.key),
                count,
            })
        })
        .collect())
}

async fn render_public(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let en = locale == "en";
    let other = if en { "/fields" } else { "/en/fields" };
    format::render().view(
        v,
        "public/fields.html",
        FieldsPage {
            site: site_view(ctx, &site, locale, "/fields").await?,
            page: PageView::new(locale, Some(other.to_string())),
            heading: if en {
                "Training fields"
            } else {
                "مجالات التدريب"
            },
            lead: if en {
                "Choose a field to see its courses."
            } else {
                "اختر مجالاً لتصفّح دوراته."
            },
            count_label: if en { "Courses" } else { "الدورات" },
            fields: cards(ctx, site.id, locale).await?,
        },
    )
}

#[debug_handler]
async fn show_ar(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    render_public(&ctx, &v, &headers, "ar").await
}

#[debug_handler]
async fn show_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    render_public(&ctx, &v, &headers, "en").await
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/fields", get(show_ar))
        .add("/en/fields", get(show_en))
        .add("/admin/fields", get(admin_list))
        .add("/admin/fields/{id}", get(edit))
        .add("/admin/fields/{id}", post(update))
}
