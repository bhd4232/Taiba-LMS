//! The repeating lists of each site (questions, branches, news...), edited by
//! that site's admin.

use std::collections::HashMap;

use axum::{extract::Query, http::StatusCode};
use axum_extra::extract::Form;
use loco_rs::{auth::session::CurrentUser, prelude::*};
use serde::{Deserialize, Serialize};

use crate::{
    controllers::{
        admin::{access, forbidden},
        pages::field_views,
    },
    models::{
        activity_logs, entries,
        site_pages::{self, Collection},
        sites,
        trash_items::{self, Kept},
        users,
    },
    views::admin::FieldView,
};

type SignedIn = CurrentUser<users::Model>;

#[derive(Debug, Deserialize)]
struct Target {
    /// Key of the site whose list is edited.
    site: String,
}

#[derive(Debug, Serialize)]
struct Row {
    id: i64,
    title: String,
    published: bool,
    position: i64,
}

#[derive(Debug, Serialize)]
struct ListPage {
    user_name: String,
    key: &'static str,
    title: &'static str,
    site_key: String,
    site_name: String,
    rows: Vec<Row>,
}

#[derive(Debug, Serialize)]
struct EntryPage {
    user_name: String,
    title: &'static str,
    action: String,
    back_url: String,
    delete_url: Option<String>,
    error: Option<String>,
    position: i64,
    published: bool,
    fields: Vec<FieldView>,
}

/// The site and list asked for, if this user is that site's admin.
async fn target(
    ctx: &AppContext,
    user: &users::Model,
    site_key: &str,
    key: &str,
) -> Result<(sites::Model, &'static Collection)> {
    let access = access(ctx, user).await?;
    let site = sites::Model::find_by_key(&ctx.db, site_key).await?;
    let (Some(site), Some(collection)) = (site, site_pages::collection(key)) else {
        return Err(Error::NotFound);
    };
    if !access.is_admin_of(site.id) {
        return Err(forbidden());
    }
    Ok((site, collection))
}

/// The entry, only if it belongs to this site's list.
async fn owned(
    ctx: &AppContext,
    site: &sites::Model,
    collection: &Collection,
    id: i64,
) -> Result<entries::Model> {
    let entry = entries::Model::find(&ctx.db, id).await?;
    if entry.site_id == site.id && entry.collection == collection.section.key {
        Ok(entry)
    } else {
        Err(Error::NotFound)
    }
}

/// What staff see as the entry's name: its Arabic title, or else its number.
fn name_of(values: &HashMap<String, String>) -> String {
    let title = entries::Model::text(values, "title", "ar");
    if title.is_empty() {
        entries::Model::text(values, "number", "")
    } else {
        title
    }
}

#[debug_handler]
async fn list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(key): Path<String>,
    Query(query): Query<Target>,
) -> Result<Response> {
    let (site, collection) = target(&ctx, &user, &query.site, &key).await?;
    let rows = entries::Model::list(&ctx.db, site.id, collection.section.key)
        .await?
        .into_iter()
        .map(|entry| Row {
            id: entry.id,
            title: name_of(&entry.values()),
            published: entry.published,
            position: entry.position,
        })
        .collect();
    format::render().view(
        &v,
        "admin/entries.html",
        ListPage {
            user_name: user.name,
            key: collection.section.key,
            title: collection.section.title,
            site_key: site.key,
            site_name: site.name_ar,
            rows,
        },
    )
}

struct Screen<'a> {
    user: &'a users::Model,
    site: &'a sites::Model,
    collection: &'static Collection,
    id: Option<i64>,
    position: i64,
    published: bool,
    error: Option<String>,
}

async fn render(
    ctx: &AppContext,
    v: &TeraView,
    screen: Screen<'_>,
    value_of: impl Fn(&str, &str) -> String + Send,
) -> Result<Response> {
    let key = screen.collection.section.key;
    let site = screen.site.key.as_str();
    let base = format!("/admin/lists/{key}");
    let fields = field_views(ctx, &screen.collection.section, value_of).await?;
    let status = if screen.error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "admin/entry.html",
        EntryPage {
            user_name: screen.user.name.clone(),
            title: screen.collection.section.title,
            action: screen.id.map_or_else(
                || format!("{base}?site={site}"),
                |id| format!("{base}/{id}?site={site}"),
            ),
            back_url: format!("{base}?site={site}"),
            delete_url: screen
                .id
                .map(|id| format!("{base}/{id}/delete?site={site}")),
            error: screen.error,
            position: screen.position,
            published: screen.published,
            fields,
        },
    )
}

#[debug_handler]
async fn new_entry(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(key): Path<String>,
    Query(query): Query<Target>,
) -> Result<Response> {
    let (site, collection) = target(&ctx, &user, &query.site, &key).await?;
    let next = entries::Model::list(&ctx.db, site.id, collection.section.key)
        .await?
        .iter()
        .map(|entry| entry.position)
        .max()
        .unwrap_or_default()
        + 1;
    let screen = Screen {
        user: &user,
        site: &site,
        collection,
        id: None,
        position: next,
        published: true,
        error: None,
    };
    render(&ctx, &v, screen, |_, _| String::new()).await
}

#[debug_handler]
async fn edit(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path((key, id)): Path<(String, i64)>,
    Query(query): Query<Target>,
) -> Result<Response> {
    let (site, collection) = target(&ctx, &user, &query.site, &key).await?;
    let entry = owned(&ctx, &site, collection, id).await?;
    let values = entry.values();
    let screen = Screen {
        user: &user,
        site: &site,
        collection,
        id: Some(id),
        position: entry.position,
        published: entry.published,
        error: None,
    };
    render(&ctx, &v, screen, |field, locale| {
        entries::Model::text(&values, field, locale)
    })
    .await
}

struct Submission {
    user: users::Model,
    site_key: String,
    key: String,
    id: Option<i64>,
    input: HashMap<String, String>,
}

async fn store(ctx: &AppContext, v: &TeraView, sent: Submission) -> Result<Response> {
    let (site, collection) = target(ctx, &sent.user, &sent.site_key, &sent.key).await?;
    let existing = match sent.id {
        Some(id) => Some(owned(ctx, &site, collection, id).await?),
        None => None,
    };
    let position = sent
        .input
        .get("position")
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or_default()
        .clamp(0, 10_000);
    let published = sent.input.contains_key("published");
    let checked = collection.section.check(&sent.input).and_then(|values| {
        if values.is_empty() {
            Err("املأ حقلاً واحداً على الأقل".to_string())
        } else {
            Ok(values)
        }
    });
    let values = match checked {
        Ok(values) => values,
        Err(message) => {
            let screen = Screen {
                user: &sent.user,
                site: &site,
                collection,
                id: sent.id,
                position,
                published,
                error: Some(message),
            };
            return render(ctx, v, screen, |field, locale| {
                sent.input
                    .get(&crate::models::page_fields::input_name(field, locale))
                    .cloned()
                    .unwrap_or_default()
            })
            .await;
        }
    };
    let input = entries::Input {
        position,
        published,
        data: entries::pack(&values),
    };
    let (entry, action) = match existing {
        Some(entry) => (entry.change(&ctx.db, input).await?, "تعديل"),
        None => (
            entries::Model::create(&ctx.db, site.id, collection.section.key, input).await?,
            "إضافة",
        ),
    };
    activity_logs::Model::record(
        &ctx.db,
        &sent.user.name,
        action,
        collection.section.title,
        &name_of(&entry.values()),
    )
    .await?;
    format::redirect(&format!(
        "/admin/lists/{}?site={}",
        collection.section.key, site.key
    ))
}

#[debug_handler]
async fn create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(key): Path<String>,
    Query(query): Query<Target>,
    Form(input): Form<HashMap<String, String>>,
) -> Result<Response> {
    let sent = Submission {
        user,
        site_key: query.site,
        key,
        id: None,
        input,
    };
    store(&ctx, &v, sent).await
}

#[debug_handler]
async fn update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path((key, id)): Path<(String, i64)>,
    Query(query): Query<Target>,
    Form(input): Form<HashMap<String, String>>,
) -> Result<Response> {
    let sent = Submission {
        user,
        site_key: query.site,
        key,
        id: Some(id),
        input,
    };
    store(&ctx, &v, sent).await
}

#[debug_handler]
async fn remove(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path((key, id)): Path<(String, i64)>,
    Query(query): Query<Target>,
) -> Result<Response> {
    let (site, collection) = target(&ctx, &user, &query.site, &key).await?;
    let entry = owned(&ctx, &site, collection, id).await?;
    let values = entry.values();
    let title = name_of(&values);
    let kept = Kept::Entry {
        site_id: site.id,
        collection: entry.collection.clone(),
        position: entry.position,
        data: values,
    };
    trash_items::Model::keep(&ctx.db, &title, &user.name, &kept).await?;
    entry.delete(&ctx.db).await.map_err(ModelError::from)?;
    activity_logs::Model::record(&ctx.db, &user.name, "حذف", collection.section.title, &title)
        .await?;
    format::redirect(&format!(
        "/admin/lists/{}?site={}",
        collection.section.key, site.key
    ))
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/admin/lists")
        .add("/{key}", get(list))
        .add("/{key}", post(create))
        .add("/{key}/new", get(new_entry))
        .add("/{key}/{id}", post(update))
        .add("/{key}/{id}/edit", get(edit))
        .add("/{key}/{id}/delete", post(remove))
}
