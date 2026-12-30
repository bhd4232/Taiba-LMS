//! Diploma programmes: their admin screens and their public pages.

use axum::{
    http::{HeaderMap, StatusCode},
    Form as AxumForm,
};
use axum_extra::extract::Form;
use loco_rs::{auth::session::CurrentUser, prelude::*};
use serde::Deserialize;

use crate::{
    controllers::{
        admin::{access, forbidden},
        public::{lines, localized, site_of, site_view},
    },
    models::{
        activity_logs,
        diploma_draft::{DiplomaDraft, LocaleDraft, PARTS},
        diplomas, images,
        site_users::Access,
        sites,
        trash_items::{self, Kept},
        users,
    },
    views::{
        admin::{ImageOption, PublishRow, Status},
        diplomas::{
            AdminForm, AdminList, AdminRow, Card, DiplomaPage, DiplomaView, ListPage, Pane, Part,
            PartInput, SemesterView, Tile,
        },
        public::{Fact, PageView},
    },
};

type SignedIn = CurrentUser<users::Model>;

#[debug_handler]
async fn admin_list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let all_sites = sites::Model::all(&ctx.db).await?;
    let rows = diplomas::Model::overview(&ctx.db)
        .await?
        .into_iter()
        .map(|(diploma, title, published_on)| AdminRow {
            id: diploma.id,
            title,
            accredited: diploma.accredited,
            featured: diploma.featured,
            statuses: all_sites
                .iter()
                .map(|site| Status {
                    site_name: site.name_ar.clone(),
                    published: published_on.contains(&site.id),
                })
                .collect(),
            can_edit: access.can_edit(&published_on),
        })
        .collect();
    format::render().view(
        &v,
        "admin/diplomas.html",
        AdminList {
            user_name: user.name,
            diplomas: rows,
        },
    )
}

struct Screen<'a> {
    user: &'a users::Model,
    access: &'a Access,
    diploma_id: Option<i64>,
    published_on: &'a [i64],
    error: Option<String>,
}

fn pane(code: &'static str, text: &LocaleDraft) -> Pane {
    let en = code == "en";
    Pane {
        code,
        dir: if en { "ltr" } else { "rtl" },
        title_label: if en {
            "Diploma name"
        } else {
            "اسم الدبلوم"
        },
        slug_label: if en {
            "Slug (leave empty to generate)"
        } else {
            "الرابط المختصر (اتركه فارغاً لإنشائه تلقائياً)"
        },
        title: text.title.clone(),
        slug: text.slug.clone(),
        parts: PARTS
            .iter()
            .map(|(key, arabic, english)| PartInput {
                name: format!("{key}_{code}"),
                label: if en { english } else { arabic },
                value: text.part(key).to_string(),
            })
            .collect(),
    }
}

fn cards(form: &DiplomaDraft) -> Vec<Card> {
    let count = form.ar.semesters.len().max(form.en.semesters.len());
    (0..count)
        .map(|i| {
            let ar = form.ar.semesters.get(i).cloned().unwrap_or_default();
            let en = form.en.semesters.get(i).cloned().unwrap_or_default();
            Card {
                title_ar: ar.title,
                subjects_ar: ar.subjects,
                title_en: en.title,
                subjects_en: en.subjects,
            }
        })
        .collect()
}

async fn render_form(
    ctx: &AppContext,
    v: &TeraView,
    screen: Screen<'_>,
    form: DiplomaDraft,
) -> Result<Response> {
    let publish = sites::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|site| PublishRow {
            published: screen.published_on.contains(&site.id),
            can_publish: screen.access.can_publish(site.id),
            site_id: site.id,
            site_name: site.name_ar,
        })
        .collect();
    let images = images::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|image| ImageOption {
            filename: image.filename,
            title: image.title,
        })
        .collect();
    let status = if screen.error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "admin/diploma.html",
        AdminForm {
            user_name: screen.user.name.clone(),
            diploma_id: screen.diploma_id,
            action: screen.diploma_id.map_or_else(
                || "/admin/diplomas".to_string(),
                |id| format!("/admin/diplomas/{id}"),
            ),
            error: screen.error,
            panes: vec![pane("ar", &form.ar), pane("en", &form.en)],
            cards: cards(&form),
            form,
            images,
            publish,
            can_delete: screen.access.can_delete(screen.published_on),
        },
    )
}

#[debug_handler]
async fn new_diploma(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let screen = Screen {
        user: &user,
        access: &access,
        diploma_id: None,
        published_on: &[],
        error: None,
    };
    render_form(&ctx, &v, screen, DiplomaDraft::default()).await
}

/// Validates and stores a submitted form, new (`id` is none) or existing.
async fn store(
    ctx: &AppContext,
    v: &TeraView,
    user: &users::Model,
    id: Option<i64>,
    pairs: &[(String, String)],
) -> Result<Response> {
    let access = access(ctx, user).await?;
    let published_on = match id {
        Some(id) => {
            diplomas::Model::find(&ctx.db, id)
                .await?
                .published_site_ids(&ctx.db)
                .await?
        }
        None => Vec::new(),
    };
    if !access.can_edit(&published_on) {
        return Err(forbidden());
    }
    let form = DiplomaDraft::from_pairs(pairs);
    match form.validate() {
        Ok(input) => {
            let diploma = diplomas::Model::save(&ctx.db, id, &input).await?;
            let action = if id.is_some() {
                "تعديل"
            } else {
                "إضافة"
            };
            activity_logs::Model::record(&ctx.db, &user.name, action, "دبلوم", &input.ar.title)
                .await?;
            format::redirect(&format!("/admin/diplomas/{}/edit", diploma.id))
        }
        Err(message) => {
            let screen = Screen {
                user,
                access: &access,
                diploma_id: id,
                published_on: &published_on,
                error: Some(message),
            };
            render_form(ctx, v, screen, form).await
        }
    }
}

#[debug_handler]
async fn create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response> {
    store(&ctx, &v, &user, None, &pairs).await
}

#[debug_handler]
async fn update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response> {
    store(&ctx, &v, &user, Some(id), &pairs).await
}

#[debug_handler]
async fn edit(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let diploma = diplomas::Model::find(&ctx.db, id).await?;
    let published_on = diploma.published_site_ids(&ctx.db).await?;
    if !access.can_edit(&published_on) {
        return Err(forbidden());
    }
    let form = diploma.draft(&ctx.db).await?;
    let screen = Screen {
        user: &user,
        access: &access,
        diploma_id: Some(id),
        published_on: &published_on,
        error: None,
    };
    render_form(&ctx, &v, screen, form).await
}

#[derive(Debug, Deserialize)]
struct PublishForm {
    site_id: i64,
    published: bool,
}

#[debug_handler]
async fn publish(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    AxumForm(form): AxumForm<PublishForm>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    if !access.can_publish(form.site_id) {
        return Err(forbidden());
    }
    let diploma = diplomas::Model::find(&ctx.db, id).await?;
    diploma
        .set_published(&ctx.db, form.site_id, form.published)
        .await?;
    let action = if form.published {
        "نشر"
    } else {
        "إلغاء نشر"
    };
    let title = diploma.draft(&ctx.db).await?.ar.title;
    activity_logs::Model::record(&ctx.db, &user.name, action, "دبلوم", &title).await?;
    format::redirect(&format!("/admin/diplomas/{id}/edit"))
}

#[debug_handler]
async fn remove(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let diploma = diplomas::Model::find(&ctx.db, id).await?;
    let published_on = diploma.published_site_ids(&ctx.db).await?;
    if !access.can_delete(&published_on) {
        return Err(forbidden());
    }
    let draft = diploma.draft(&ctx.db).await?;
    let title = draft.ar.title.clone();
    let kept = Kept::Diploma {
        draft,
        sites: published_on,
    };
    trash_items::Model::keep(&ctx.db, &title, &user.name, &kept).await?;
    diploma.remove(&ctx.db).await?;
    activity_logs::Model::record(&ctx.db, &user.name, "حذف", "دبلوم", &title).await?;
    format::redirect("/admin/diplomas")
}

fn unaccredited_note(locale: &str) -> &'static str {
    if locale == "en" {
        "This diploma is not accredited yet"
    } else {
        "لم يتم اعتماد الدبلوم حتى تاريخه"
    }
}

async fn render_list(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let en = locale == "en";
    let tiles = diplomas::Model::list_published(&ctx.db, site.id, locale)
        .await?
        .into_iter()
        .enumerate()
        .map(|(position, (diploma, text))| Tile {
            url: localized(&format!("/diplomas/{}", text.slug), locale),
            title: text.title,
            summary: text.summary,
            image: diploma.image.map(|name| format!("/media/{name}")),
            tone: position % 4,
            note: (!diploma.accredited).then(|| unaccredited_note(locale)),
        })
        .collect();
    let other = if en { "/diplomas" } else { "/en/diplomas" };
    format::render().view(
        v,
        "public/diplomas.html",
        ListPage {
            site: site_view(ctx, &site, locale, "/diplomas").await?,
            page: PageView::new(locale, Some(other.to_string())),
            heading: if en { "Diplomas" } else { "الدبلومات" },
            lead: if en {
                "Training diploma programmes: what each one covers and where it leads."
            } else {
                "برامج الدبلومات التدريبية: ما يغطيه كل برنامج وفرص العمل بعده."
            },
            empty: if en {
                "No diplomas published yet."
            } else {
                "لا توجد دبلومات منشورة بعد."
            },
            diplomas: tiles,
        },
    )
}

async fn render_diploma(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
    slug: &str,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let Some((diploma, text)) =
        diplomas::Model::find_published(&ctx.db, site.id, locale, slug).await?
    else {
        return not_found();
    };
    let en = locale == "en";
    let other_locale = if en { "ar" } else { "en" };
    let other_url = diploma
        .translation(&ctx.db, other_locale)
        .await?
        .map(|other| localized(&format!("/diplomas/{}", other.slug), other_locale));

    let semesters: Vec<SemesterView> = text
        .semester_cards()
        .into_iter()
        .map(|semester| SemesterView {
            title: semester.title,
            lines: lines(&semester.subjects),
        })
        .collect();
    let mut facts = vec![Fact {
        label: if en { "Status" } else { "الاعتماد" },
        value: match (diploma.accredited, en) {
            (true, true) => "Accredited",
            (true, false) => "معتمد",
            (false, true) => "Pending",
            (false, false) => "قيد الاعتماد",
        }
        .to_string(),
    }];
    if !semesters.is_empty() {
        facts.push(Fact {
            label: if en {
                "Semesters"
            } else {
                "الفصول الدراسية"
            },
            value: semesters.len().to_string(),
        });
    }
    let parts = PARTS
        .iter()
        .filter(|(key, _, _)| *key != "summary" && !text.part(key).is_empty())
        .map(|(key, arabic, english)| Part {
            heading: if en { english } else { arabic },
            text: text.part(key).to_string(),
        })
        .collect();

    format::render().view(
        v,
        "public/diploma.html",
        DiplomaPage {
            site: site_view(ctx, &site, locale, "/diplomas").await?,
            page: PageView::new(locale, other_url),
            diploma: DiplomaView {
                apply_url: Some(localized(&format!("/apply?diploma={}", diploma.id), locale)),
                apply_label: match (diploma.accredited, en) {
                    (true, true) => "Apply now",
                    (true, false) => "قدّم الآن",
                    (false, true) => "Register your interest",
                    (false, false) => "سجّل اهتمامك",
                },
                title: text.title,
                summary: text.summary,
                badge: if en { "Diploma" } else { "دبلوم" },
                image: diploma.image.map(|name| format!("/media/{name}")),
                tone: usize::try_from(diploma.position).unwrap_or_default() % 4,
                note: (!diploma.accredited).then(|| unaccredited_note(locale)),
                facts,
                parts,
                semesters_label: if en {
                    "Study plan by semester"
                } else {
                    "الخطة حسب الفصول الدراسية"
                },
                semesters,
                list_url: if en { "/en/diplomas" } else { "/diplomas" },
                list_label: if en { "Diplomas" } else { "الدبلومات" },
            },
        },
    )
}

#[debug_handler]
async fn list_ar(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    render_list(&ctx, &v, &headers, "ar").await
}

#[debug_handler]
async fn list_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    render_list(&ctx, &v, &headers, "en").await
}

#[debug_handler]
async fn show_ar(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response> {
    render_diploma(&ctx, &v, &headers, "ar", &slug).await
}

#[debug_handler]
async fn show_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response> {
    render_diploma(&ctx, &v, &headers, "en", &slug).await
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/diplomas", get(list_ar))
        .add("/en/diplomas", get(list_en))
        .add("/diplomas/{slug}", get(show_ar))
        .add("/en/diplomas/{slug}", get(show_en))
        .add("/admin/diplomas", get(admin_list))
        .add("/admin/diplomas", post(create))
        .add("/admin/diplomas/new", get(new_diploma))
        .add("/admin/diplomas/{id}", post(update))
        .add("/admin/diplomas/{id}/edit", get(edit))
        .add("/admin/diplomas/{id}/publish", post(publish))
        .add("/admin/diplomas/{id}/delete", post(remove))
}
