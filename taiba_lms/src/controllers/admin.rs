//! The one admin panel for both sites.
//!
//! Every handler but the sign-in pair takes `CurrentUser`, and every change
//! asks `Access` before touching the database: hiding a button in a template
//! is never what stops an action.

use axum::http::StatusCode;
use axum_extra::extract::Form;
use loco_rs::{
    auth::session::{CurrentUser, Session},
    controller::{middleware::remote_ip::RemoteIP, ErrorDetail},
    prelude::*,
};
use serde::Deserialize;

use crate::{
    models::{
        _entities::{students, teachings},
        activity_logs,
        courses::{self, Draft, ModuleDraft},
        login_attempts,
        site_users::Access,
        sites, training_fields,
        trash_items::{self, Kept},
        users,
    },
    views::admin::{
        FieldOption, FormPage, ListPage, LoginPage, PublishRow, Row, SiteBadge, Status,
    },
};

type SignedIn = CurrentUser<users::Model>;

pub(super) fn forbidden() -> Error {
    Error::CustomError(
        StatusCode::FORBIDDEN,
        ErrorDetail::new("forbidden", "ليست لديك صلاحية لهذا الإجراء"),
    )
}

/// The signed-in user's memberships. Someone with no role on any site has no
/// business in the panel at all.
pub(super) async fn access(ctx: &AppContext, user: &users::Model) -> Result<Access> {
    let access = Access::load(&ctx.db, user.id).await?;
    if access.is_member() {
        Ok(access)
    } else {
        Err(forbidden())
    }
}

/// Where an account lands after signing in: staff in the panel, an instructor
/// on their classes, a student on their own page.
pub(super) async fn landing(ctx: &AppContext, user: &users::Model) -> Result<&'static str> {
    if Access::load(&ctx.db, user.id).await?.is_member() {
        return Ok("/admin");
    }
    let teaches = teachings::Entity::find()
        .filter(teachings::Column::UserId.eq(user.id))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .is_some();
    if teaches {
        return Ok("/instructor");
    }
    let studies = students::Entity::find()
        .filter(students::Column::UserId.eq(user.id))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .is_some();
    Ok(if studies { "/account" } else { "/admin" })
}

#[derive(Debug, Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

#[debug_handler]
async fn login_page(
    State(_ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    format::render().view(
        &v,
        "admin/login.html",
        LoginPage {
            email: String::new(),
            error: None,
        },
    )
}

#[debug_handler]
async fn login(
    remote: RemoteIP,
    session: Session,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Form(form): Form<LoginForm>,
) -> Result<Response> {
    let ip = match remote {
        RemoteIP::Forwarded(ip) | RemoteIP::Socket(ip) => ip.to_string(),
        RemoteIP::None => "unknown".to_string(),
    };
    let refused = |status, email, error| {
        format::render().status(status).view(
            &v,
            "admin/login.html",
            LoginPage {
                email,
                error: Some(error),
            },
        )
    };

    if !login_attempts::Model::admit(&ctx.db, &ip, &form.email).await? {
        return refused(
            StatusCode::TOO_MANY_REQUESTS,
            form.email,
            "محاولات كثيرة. انتظر ربع ساعة ثم حاول مرة أخرى",
        );
    }
    if let Some(user) = users::Model::authenticate(&ctx.db, &form.email, &form.password).await? {
        login_attempts::Model::clear(&ctx.db, &ip, &form.email).await?;
        let session = session.renew().set_user_id(user.pid.to_string());
        let next = landing(&ctx, &user).await?;
        return Ok((session, format::redirect(next)?).into_response());
    }
    // One message for both cases, so the form does not tell who has an account.
    refused(
        StatusCode::UNAUTHORIZED,
        form.email,
        "البريد الإلكتروني أو كلمة المرور غير صحيحة",
    )
}

#[debug_handler]
async fn logout(session: Session, State(_ctx): State<AppContext>) -> Result<Response> {
    Ok((session.clear(), format::redirect("/admin/login")?).into_response())
}

#[debug_handler]
async fn index(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let all_sites = sites::Model::all(&ctx.db).await?;
    let fields = training_fields::Model::all(&ctx.db).await?;

    let rows = courses::Model::overview(&ctx.db)
        .await?
        .into_iter()
        .map(|item| Row {
            id: item.course.id,
            title: item.title,
            field_name: fields
                .iter()
                .find(|field| field.id == item.course.field_id)
                .map(|field| field.name_ar.clone())
                .unwrap_or_default(),
            statuses: all_sites
                .iter()
                .map(|site| Status {
                    site_name: site.name_ar.clone(),
                    published: item.published_on.contains(&site.id),
                })
                .collect(),
            can_edit: access.can_edit(&item.published_on),
        })
        .collect();

    let badges = all_sites
        .iter()
        .filter_map(|site| {
            access.role_on(site.id).map(|role| SiteBadge {
                name: site.name_ar.clone(),
                role_label: role.label(),
            })
        })
        .collect();

    format::render().view(
        &v,
        "admin/list.html",
        ListPage {
            user_name: user.name,
            sites: badges,
            courses: rows,
        },
    )
}

#[derive(Debug, Deserialize)]
struct CourseForm {
    field_id: i64,
    featured: Option<String>,
    #[serde(default)]
    duration_hours: String,
    #[serde(default)]
    duration_days: String,
    mode_online: Option<String>,
    mode_onsite: Option<String>,
    #[serde(default)]
    source_url: String,
    #[serde(default)]
    title_ar: String,
    #[serde(default)]
    slug_ar: String,
    #[serde(default)]
    intro_ar: String,
    #[serde(default)]
    objectives_ar: String,
    #[serde(default)]
    title_en: String,
    #[serde(default)]
    slug_en: String,
    #[serde(default)]
    intro_en: String,
    #[serde(default)]
    objectives_en: String,
    // The repeater: one entry per module card, in page order.
    #[serde(default)]
    module_title_ar: Vec<String>,
    #[serde(default)]
    module_description_ar: Vec<String>,
    #[serde(default)]
    module_title_en: Vec<String>,
    #[serde(default)]
    module_description_en: Vec<String>,
}

impl From<CourseForm> for Draft {
    fn from(form: CourseForm) -> Self {
        let at = |list: &[String], i: usize| list.get(i).cloned().unwrap_or_default();
        let count = form.module_title_ar.len().max(form.module_title_en.len());
        let modules = (0..count)
            .map(|i| ModuleDraft {
                title_ar: at(&form.module_title_ar, i),
                description_ar: at(&form.module_description_ar, i),
                title_en: at(&form.module_title_en, i),
                description_en: at(&form.module_description_en, i),
            })
            .collect();
        Self {
            field_id: form.field_id,
            featured: form.featured.is_some(),
            duration_hours: form.duration_hours,
            duration_days: form.duration_days,
            mode_online: form.mode_online.is_some(),
            mode_onsite: form.mode_onsite.is_some(),
            source_url: form.source_url,
            title_ar: form.title_ar,
            slug_ar: form.slug_ar,
            intro_ar: form.intro_ar,
            objectives_ar: form.objectives_ar,
            title_en: form.title_en,
            slug_en: form.slug_en,
            intro_en: form.intro_en,
            objectives_en: form.objectives_en,
            modules,
        }
    }
}

struct FormContext<'a> {
    user: &'a users::Model,
    access: &'a Access,
    course_id: Option<i64>,
    published_on: &'a [i64],
}

async fn render_form(
    ctx: &AppContext,
    v: &TeraView,
    page: FormContext<'_>,
    form: Draft,
    error: Option<String>,
) -> Result<Response> {
    let fields = training_fields::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|field| FieldOption {
            id: field.id,
            name: field.name_ar,
        })
        .collect();
    let publish = sites::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|site| PublishRow {
            published: page.published_on.contains(&site.id),
            can_publish: page.access.can_publish(site.id),
            site_id: site.id,
            site_name: site.name_ar,
        })
        .collect();
    let status = if error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "admin/form.html",
        FormPage {
            user_name: page.user.name.clone(),
            course_id: page.course_id,
            action: page.course_id.map_or_else(
                || "/admin/courses".to_string(),
                |id| format!("/admin/courses/{id}"),
            ),
            error,
            fields,
            form,
            publish,
            can_delete: page.access.can_delete(page.published_on),
        },
    )
}

#[debug_handler]
async fn new_course(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let page = FormContext {
        user: &user,
        access: &access,
        course_id: None,
        published_on: &[],
    };
    render_form(&ctx, &v, page, Draft::default(), None).await
}

#[debug_handler]
async fn create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Form(form): Form<CourseForm>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let form = Draft::from(form);
    match form.validate() {
        Ok(input) => {
            let course = courses::Model::save(&ctx.db, None, &input).await?;
            activity_logs::Model::record(&ctx.db, &user.name, "إضافة", "دورة", &form.title_ar)
                .await?;
            format::redirect(&format!("/admin/courses/{}/edit", course.id))
        }
        Err(message) => {
            let page = FormContext {
                user: &user,
                access: &access,
                course_id: None,
                published_on: &[],
            };
            render_form(&ctx, &v, page, form, Some(message)).await
        }
    }
}

#[debug_handler]
async fn edit(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let course = courses::Model::find(&ctx.db, id).await?;
    let published_on = course.published_site_ids(&ctx.db).await?;
    if !access.can_edit(&published_on) {
        return Err(forbidden());
    }
    let form = course.draft(&ctx.db).await?;
    let page = FormContext {
        user: &user,
        access: &access,
        course_id: Some(id),
        published_on: &published_on,
    };
    render_form(&ctx, &v, page, form, None).await
}

#[debug_handler]
async fn update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
    Form(form): Form<CourseForm>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let course = courses::Model::find(&ctx.db, id).await?;
    let published_on = course.published_site_ids(&ctx.db).await?;
    if !access.can_edit(&published_on) {
        return Err(forbidden());
    }
    let form = Draft::from(form);
    match form.validate() {
        Ok(input) => {
            courses::Model::save(&ctx.db, Some(id), &input).await?;
            activity_logs::Model::record(&ctx.db, &user.name, "تعديل", "دورة", &form.title_ar)
                .await?;
            format::redirect(&format!("/admin/courses/{id}/edit"))
        }
        Err(message) => {
            let page = FormContext {
                user: &user,
                access: &access,
                course_id: Some(id),
                published_on: &published_on,
            };
            render_form(&ctx, &v, page, form, Some(message)).await
        }
    }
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
    Form(form): Form<PublishForm>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    if !access.can_publish(form.site_id) {
        return Err(forbidden());
    }
    let course = courses::Model::find(&ctx.db, id).await?;
    course
        .set_published(&ctx.db, form.site_id, form.published)
        .await?;
    let action = if form.published {
        "نشر"
    } else {
        "إلغاء نشر"
    };
    let title = course.draft(&ctx.db).await?.title_ar;
    activity_logs::Model::record(&ctx.db, &user.name, action, "دورة", &title).await?;
    format::redirect(&format!("/admin/courses/{id}/edit"))
}

#[debug_handler]
async fn remove(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    let course = courses::Model::find(&ctx.db, id).await?;
    let published_on = course.published_site_ids(&ctx.db).await?;
    if !access.can_delete(&published_on) {
        return Err(forbidden());
    }
    let draft = course.draft(&ctx.db).await?;
    let title = draft.title_ar.clone();
    let kept = Kept::Course {
        draft,
        sites: published_on,
    };
    trash_items::Model::keep(&ctx.db, &title, &user.name, &kept).await?;
    course.remove(&ctx.db).await?;
    activity_logs::Model::record(&ctx.db, &user.name, "حذف", "دورة", &title).await?;
    format::redirect("/admin/courses")
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/admin")
        .add("/courses", get(index))
        .add("/login", get(login_page))
        .add("/login", post(login))
        .add("/logout", post(logout))
        .add("/courses", post(create))
        .add("/courses/new", get(new_course))
        .add("/courses/{id}", post(update))
        .add("/courses/{id}/edit", get(edit))
        .add("/courses/{id}/publish", post(publish))
        .add("/courses/{id}/delete", post(remove))
}
