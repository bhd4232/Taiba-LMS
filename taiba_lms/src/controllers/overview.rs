//! The panel's home page, the activity log, and the trash.

use loco_rs::{auth::session::CurrentUser, prelude::*};
use serde::Serialize;

use crate::{
    controllers::admin::{access, forbidden},
    models::{
        _entities::{contents, courses, diplomas, entries},
        activity_logs, applications, site_pages,
        site_users::Access,
        sites,
        trash_items::{self, Kept},
        users,
    },
};

type SignedIn = CurrentUser<users::Model>;

/// How many recent rows the home page shows of each list.
const RECENT: usize = 8;

#[derive(Debug, Serialize)]
struct Stat {
    label: &'static str,
    value: u64,
    url: &'static str,
}

#[derive(Debug, Serialize)]
struct Line {
    date: String,
    who: String,
    action: String,
    subject: String,
    title: String,
}

/// A page of a site that still has nothing on it.
#[derive(Debug, Serialize)]
struct Missing {
    site_key: String,
    site_name: String,
    pages: Vec<MissingPage>,
}

#[derive(Debug, Serialize)]
struct MissingPage {
    title: &'static str,
    url: String,
}

#[derive(Debug, Serialize)]
struct HomePage {
    user_name: String,
    stats: Vec<Stat>,
    applications: Vec<Line>,
    activity: Vec<Line>,
    missing: Vec<Missing>,
}

fn when(at: chrono::DateTime<chrono::FixedOffset>) -> String {
    // Saudi Arabia is three hours ahead of UTC all year.
    (at + chrono::Duration::hours(3))
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

fn activity_line(row: activity_logs::Model) -> Line {
    Line {
        date: when(row.created_at),
        who: row.user_name,
        action: row.action,
        subject: row.subject,
        title: row.title,
    }
}

/// What a new manager has not filled in yet, site by site.
async fn missing(ctx: &AppContext, sites: &[sites::Model]) -> Result<Vec<Missing>> {
    let written = contents::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    let listed = entries::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    Ok(sites
        .iter()
        .map(|site| Missing {
            site_key: site.key.clone(),
            site_name: site.name_ar.clone(),
            pages: site_pages::PAGES
                .iter()
                .filter(|page| {
                    let key = page.section.key;
                    let has_text = written
                        .iter()
                        .any(|text| text.site_id == site.id && text.section == key);
                    let has_entries = page.collection.is_some_and(|list| {
                        listed.iter().any(|entry| {
                            entry.site_id == site.id && entry.collection == list.section.key
                        })
                    });
                    key != "contact" && !has_text && !has_entries
                })
                .map(|page| MissingPage {
                    title: page.ar,
                    url: page.collection.map_or_else(
                        || format!("/admin/pages/{}?site={}", page.section.key, site.key),
                        |list| format!("/admin/lists/{}?site={}", list.section.key, site.key),
                    ),
                })
                .collect(),
        })
        .filter(|site| !site.pages.is_empty())
        .collect())
}

#[debug_handler]
async fn home(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let admin_of: Vec<sites::Model> = sites::Model::all(&ctx.db)
        .await?
        .into_iter()
        .filter(|site| access.is_admin_of(site.id))
        .collect();
    let ids: Vec<i64> = admin_of.iter().map(|site| site.id).collect();

    let mut stats = vec![
        Stat {
            label: "الدورات",
            value: courses::Entity::find()
                .count(&ctx.db)
                .await
                .map_err(ModelError::from)?,
            url: "/admin/courses",
        },
        Stat {
            label: "الدبلومات",
            value: diplomas::Entity::find()
                .count(&ctx.db)
                .await
                .map_err(ModelError::from)?,
            url: "/admin/diplomas",
        },
    ];
    let mut waiting = Vec::new();
    if !ids.is_empty() {
        let new = applications::Model::on_sites(&ctx.db, &ids, Some("new")).await?;
        stats.push(Stat {
            label: "طلبات جديدة",
            value: new.len() as u64,
            url: "/admin/applications?status=new",
        });
        waiting = new
            .into_iter()
            .take(RECENT)
            .map(|row| Line {
                date: when(row.created_at),
                who: row.name,
                action: row.phone,
                subject: String::new(),
                title: row.item_title,
            })
            .collect();
    }
    let activity = activity_logs::Model::recent(&ctx.db)
        .await?
        .into_iter()
        .take(RECENT)
        .map(activity_line)
        .collect();

    format::render().view(
        &v,
        "admin/home.html",
        HomePage {
            user_name: user.name,
            stats,
            applications: waiting,
            activity,
            missing: missing(&ctx, &admin_of).await?,
        },
    )
}

/// The log and the trash are for admins.
async fn admin(ctx: &AppContext, user: &users::Model) -> Result<Access> {
    let access = access(ctx, user).await?;
    if access.is_admin_anywhere() {
        Ok(access)
    } else {
        Err(forbidden())
    }
}

#[derive(Debug, Serialize)]
struct ActivityPage {
    user_name: String,
    rows: Vec<Line>,
}

#[debug_handler]
async fn activity(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    admin(&ctx, &user).await?;
    let rows = activity_logs::Model::recent(&ctx.db)
        .await?
        .into_iter()
        .map(activity_line)
        .collect();
    format::render().view(
        &v,
        "admin/activity.html",
        ActivityPage {
            user_name: user.name,
            rows,
        },
    )
}

#[derive(Debug, Serialize)]
struct Trashed {
    id: i64,
    date: String,
    kind: String,
    title: String,
    deleted_by: String,
}

#[derive(Debug, Serialize)]
struct TrashPage {
    user_name: String,
    rows: Vec<Trashed>,
}

/// Whether this admin may put the item back or destroy it. A list entry
/// belongs to one site; courses and diplomas are shared.
fn may_handle(access: &Access, item: &trash_items::Model) -> Result<bool> {
    Ok(match item.kept()? {
        Kept::Entry { site_id, .. } => access.is_admin_of(site_id),
        Kept::Course { sites, .. } | Kept::Diploma { sites, .. } => {
            sites.iter().all(|site| access.is_admin_of(*site))
        }
    })
}

#[debug_handler]
async fn trash(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = admin(&ctx, &user).await?;
    let mut rows = Vec::new();
    for item in trash_items::Model::all(&ctx.db).await? {
        if may_handle(&access, &item)? {
            rows.push(Trashed {
                id: item.id,
                date: when(item.created_at),
                kind: item.kind,
                title: item.title,
                deleted_by: item.deleted_by,
            });
        }
    }
    format::render().view(
        &v,
        "admin/trash.html",
        TrashPage {
            user_name: user.name,
            rows,
        },
    )
}

async fn handled(ctx: &AppContext, user: &users::Model, id: i64) -> Result<trash_items::Model> {
    let access = admin(ctx, user).await?;
    let item = trash_items::Model::find(&ctx.db, id).await?;
    if may_handle(&access, &item)? {
        Ok(item)
    } else {
        Err(forbidden())
    }
}

#[debug_handler]
async fn restore(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let item = handled(&ctx, &user, id).await?;
    let (kind, title) = (item.kind.clone(), item.title.clone());
    item.restore(&ctx.db).await?;
    activity_logs::Model::record(&ctx.db, &user.name, "استرجاع", &kind, &title).await?;
    format::redirect("/admin/trash")
}

#[debug_handler]
async fn destroy(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let item = handled(&ctx, &user, id).await?;
    let (kind, title) = (item.kind.clone(), item.title.clone());
    item.delete(&ctx.db).await.map_err(ModelError::from)?;
    activity_logs::Model::record(&ctx.db, &user.name, "حذف نهائي", &kind, &title).await?;
    format::redirect("/admin/trash")
}

#[derive(Debug, Serialize)]
struct HelpPage {
    user_name: String,
}

/// The staff guide, inside the panel so a new manager finds it.
#[debug_handler]
async fn help(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    access(&ctx, &user).await?;
    format::render().view(
        &v,
        "admin/help.html",
        HelpPage {
            user_name: user.name,
        },
    )
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/admin", get(home))
        .add("/admin/help", get(help))
        .add("/admin/activity", get(activity))
        .add("/admin/trash", get(trash))
        .add("/admin/trash/{id}/restore", post(restore))
        .add("/admin/trash/{id}/delete", post(destroy))
}
