//! The pages' texts, edited by a site's admin. The fields come from
//! `page_fields`; this controller only fills them in.

use std::collections::HashMap;

use axum::{extract::Query, http::StatusCode};
use axum_extra::extract::Form;
use loco_rs::{auth::session::CurrentUser, prelude::*};
use serde::Deserialize;

use crate::{
    controllers::admin::{access, forbidden},
    models::{
        contents, images,
        page_fields::{self, Kind, Section},
        site_pages, sites, users,
    },
    views::admin::{
        FieldView, ImageOption, InputView, PagesPage, SectionLink, SectionPage, SiteSections,
    },
};

#[derive(Debug, Deserialize)]
struct Target {
    /// Key of the site whose texts are edited.
    site: String,
    #[serde(default)]
    saved: bool,
}

/// The site and section asked for, if this user is that site's admin.
async fn target(
    ctx: &AppContext,
    user: &users::Model,
    site_key: &str,
    section_key: &str,
) -> Result<(sites::Model, &'static Section)> {
    let access = access(ctx, user).await?;
    let site = sites::Model::find_by_key(&ctx.db, site_key).await?;
    let (Some(site), Some(section)) = (site, page_fields::find(section_key)) else {
        return Err(Error::NotFound);
    };
    if !access.is_admin_of(site.id) {
        return Err(forbidden());
    }
    Ok((site, section))
}

struct Screen<'a> {
    user: &'a users::Model,
    site: sites::Model,
    section: &'static Section,
    saved: bool,
    error: Option<String>,
}

/// The inputs of a section, filled from `value_of(key, locale)`.
pub(super) async fn field_views(
    ctx: &AppContext,
    section: &Section,
    value_of: impl Fn(&str, &str) -> String + Send,
) -> Result<Vec<FieldView>> {
    let images: Vec<ImageOption> = if section.fields.iter().any(|f| f.kind == Kind::Image) {
        images::Model::all(&ctx.db)
            .await?
            .into_iter()
            .map(|image| ImageOption {
                filename: image.filename,
                title: image.title,
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(section
        .fields
        .iter()
        .map(|field| FieldView {
            label: field.label,
            multiline: field.kind == Kind::Paragraph,
            is_image: field.kind == Kind::Image,
            images: if field.kind == Kind::Image {
                images.clone()
            } else {
                Vec::new()
            },
            inputs: field
                .locales()
                .iter()
                .map(|&locale| InputView {
                    name: page_fields::input_name(field.key, locale),
                    value: value_of(field.key, locale),
                    language: match locale {
                        "ar" => "العربية",
                        "en" => "English",
                        _ => "",
                    },
                    dir: match (locale, field.kind) {
                        ("ar", _) => "rtl",
                        ("en", _) | (_, Kind::Url | Kind::Email | Kind::Phone) => "ltr",
                        _ => "auto",
                    },
                })
                .collect(),
        })
        .collect())
}

async fn render(
    ctx: &AppContext,
    v: &TeraView,
    screen: Screen<'_>,
    value_of: impl Fn(&str, &str) -> String + Send,
) -> Result<Response> {
    let fields = field_views(ctx, screen.section, value_of).await?;
    let status = if screen.error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "admin/section.html",
        SectionPage {
            user_name: screen.user.name.clone(),
            key: screen.section.key,
            title: screen.section.title,
            site_key: screen.site.key,
            site_name: screen.site.name_ar,
            saved: screen.saved,
            error: screen.error,
            fields,
        },
    )
}

#[debug_handler]
async fn index(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let sites = sites::Model::all(&ctx.db)
        .await?
        .into_iter()
        .filter(|site| access.is_admin_of(site.id))
        .map(|site| SiteSections {
            key: site.key,
            name: site.name_ar,
            sections: page_fields::sections()
                .map(|section| SectionLink {
                    key: section.key,
                    title: section.title,
                })
                .collect(),
            lists: site_pages::COLLECTIONS
                .iter()
                .map(|collection| SectionLink {
                    key: collection.section.key,
                    title: collection.section.title,
                })
                .collect(),
        })
        .collect();
    format::render().view(
        &v,
        "admin/pages.html",
        PagesPage {
            user_name: user.name,
            sites,
        },
    )
}

#[debug_handler]
async fn edit(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(section): Path<String>,
    Query(query): Query<Target>,
) -> Result<Response> {
    let (site, section) = target(&ctx, &user, &query.site, &section).await?;
    let values = contents::Model::load(&ctx.db, site.id, section.key).await?;
    let screen = Screen {
        user: &user,
        site,
        section,
        saved: query.saved,
        error: None,
    };
    render(&ctx, &v, screen, |key, locale| {
        values.get(key, locale).to_string()
    })
    .await
}

#[debug_handler]
async fn update(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(section): Path<String>,
    Query(query): Query<Target>,
    Form(input): Form<HashMap<String, String>>,
) -> Result<Response> {
    let (site, section) = target(&ctx, &user, &query.site, &section).await?;
    match section.check(&input) {
        Ok(entries) => {
            contents::Model::replace(&ctx.db, site.id, section, entries).await?;
            format::redirect(&format!(
                "/admin/pages/{}?site={}&saved=true",
                section.key, site.key
            ))
        }
        Err(message) => {
            let screen = Screen {
                user: &user,
                site,
                section,
                saved: false,
                error: Some(message),
            };
            render(&ctx, &v, screen, |key, locale| {
                input
                    .get(&page_fields::input_name(key, locale))
                    .cloned()
                    .unwrap_or_default()
            })
            .await
        }
    }
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/admin/pages")
        .add("/", get(index))
        .add("/{section}", get(edit))
        .add("/{section}", post(update))
}
