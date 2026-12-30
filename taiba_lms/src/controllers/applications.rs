//! The public "apply" form and the list of what came in.

use axum::{
    extract::Query,
    http::{header, HeaderMap, StatusCode},
    Form,
};
use loco_rs::{
    auth::session::CurrentUser,
    controller::{middleware::remote_ip::RemoteIP, ErrorDetail},
    prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::{
    controllers::{
        admin::{access, forbidden},
        public::{localized, site_of, site_view},
    },
    models::{
        applications::{self, Request, Subject, STATUSES},
        courses, diplomas, sites, users,
    },
    views::public::{PageView, SiteView},
};

type SignedIn = CurrentUser<users::Model>;

#[derive(Debug, Default, Deserialize)]
struct Wanted {
    course: Option<i64>,
    diploma: Option<i64>,
    /// `contact` for a message sent from the contact page.
    about: Option<String>,
    #[serde(default)]
    sent: bool,
}

#[derive(Debug, Serialize)]
struct ApplyLabels {
    heading: &'static str,
    about: &'static str,
    name: &'static str,
    phone: &'static str,
    email: &'static str,
    city: &'static str,
    message: &'static str,
    consent: &'static str,
    send: &'static str,
    sent_title: &'static str,
    sent_text: &'static str,
    back: &'static str,
}

fn labels(locale: &str) -> ApplyLabels {
    if locale == "en" {
        ApplyLabels {
            heading: "Apply",
            about: "You are applying for",
            name: "Full name",
            phone: "Mobile number",
            email: "Email (optional)",
            city: "City (optional)",
            message: "Message (optional)",
            consent: "I agree that the institute may contact me about this application",
            send: "Send application",
            sent_title: "Your application has been received",
            sent_text: "We will contact you on the number you gave.",
            back: "Back to the home page",
        }
    } else {
        ApplyLabels {
            heading: "طلب التسجيل",
            about: "أنت تتقدّم إلى",
            name: "الاسم الكامل",
            phone: "رقم الجوال",
            email: "البريد الإلكتروني (اختياري)",
            city: "المدينة (اختياري)",
            message: "ملاحظات (اختياري)",
            consent: "أوافق على تواصل المعهد معي بخصوص هذا الطلب",
            send: "إرسال الطلب",
            sent_title: "تم استلام طلبك",
            sent_text: "سنتواصل معك على الرقم الذي أدخلته.",
            back: "العودة إلى الصفحة الرئيسية",
        }
    }
}

#[derive(Debug, Serialize)]
struct ApplyPage {
    site: SiteView,
    page: PageView,
    labels: ApplyLabels,
    action: String,
    subject: String,
    form: Request,
    error: Option<&'static str>,
    sent: bool,
}

/// The course or diploma named in the address, if it is live on this site;
/// otherwise a general application.
async fn subject(ctx: &AppContext, site: &sites::Model, wanted: &Wanted) -> Result<Subject> {
    if let Some(id) = wanted.course {
        let course = courses::Model::find(&ctx.db, id).await?;
        if !course.published_site_ids(&ctx.db).await?.contains(&site.id) {
            return Err(Error::NotFound);
        }
        let title = course.translation(&ctx.db, "ar").await?.map(|t| t.title);
        return Ok(Subject {
            kind: "course",
            id: Some(id),
            title: title.unwrap_or_default(),
        });
    }
    if let Some(id) = wanted.diploma {
        let diploma = diplomas::Model::find(&ctx.db, id).await?;
        if !diploma
            .published_site_ids(&ctx.db)
            .await?
            .contains(&site.id)
        {
            return Err(Error::NotFound);
        }
        let title = diploma.translation(&ctx.db, "ar").await?.map(|t| t.title);
        return Ok(Subject {
            kind: "diploma",
            id: Some(id),
            title: title.unwrap_or_default(),
        });
    }
    let contact = wanted.about.as_deref() == Some("contact");
    Ok(Subject {
        kind: if contact { "contact" } else { "general" },
        id: None,
        title: if contact {
            "رسالة من صفحة تواصل معنا".to_string()
        } else {
            String::new()
        },
    })
}

/// The wording for the contact page's messages.
fn contact_labels(locale: &str) -> ApplyLabels {
    let base = labels(locale);
    if locale == "en" {
        ApplyLabels {
            heading: "Contact us",
            send: "Send message",
            sent_title: "Your message has been received",
            ..base
        }
    } else {
        ApplyLabels {
            heading: "تواصل معنا",
            send: "إرسال الرسالة",
            sent_title: "تم استلام رسالتك",
            ..base
        }
    }
}

/// The subject's name in the visitor's language, falling back to Arabic.
async fn shown_title(ctx: &AppContext, subject: &Subject, locale: &str) -> Result<String> {
    let Some(id) = subject.id else {
        return Ok(String::new());
    };
    let title = match subject.kind {
        "course" => courses::Model::find(&ctx.db, id)
            .await?
            .translation(&ctx.db, locale)
            .await?
            .map(|t| t.title),
        _ => diplomas::Model::find(&ctx.db, id)
            .await?
            .translation(&ctx.db, locale)
            .await?
            .map(|t| t.title),
    };
    Ok(title.unwrap_or_else(|| subject.title.clone()))
}

fn query_of(subject: &Subject) -> String {
    match subject.id {
        Some(id) => format!("{}={id}", subject.kind),
        None if subject.kind == "contact" => "about=contact".to_string(),
        None => String::new(),
    }
}

struct Shown {
    subject: Subject,
    form: Request,
    error: Option<&'static str>,
    sent: bool,
}

async fn render(
    ctx: &AppContext,
    v: &TeraView,
    site: &sites::Model,
    locale: &str,
    shown: Shown,
) -> Result<Response> {
    let query = query_of(&shown.subject);
    let other_locale = if locale == "en" { "ar" } else { "en" };
    let status = if shown.error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "public/apply.html",
        ApplyPage {
            site: site_view(ctx, site, locale, "/apply").await?,
            page: PageView::new(
                locale,
                Some(format!("{}?{query}", localized("/apply", other_locale))),
            ),
            labels: if shown.subject.kind == "contact" {
                contact_labels(locale)
            } else {
                labels(locale)
            },
            action: format!("{}?{query}", localized("/apply", locale)),
            subject: shown_title(ctx, &shown.subject, locale).await?,
            form: shown.form,
            error: shown.error,
            sent: shown.sent,
        },
    )
}

async fn show(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
    wanted: Wanted,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let shown = Shown {
        subject: subject(ctx, &site, &wanted).await?,
        form: Request::default(),
        error: None,
        sent: wanted.sent,
    };
    render(ctx, v, &site, locale, shown).await
}

struct Visit<'a> {
    headers: &'a HeaderMap,
    ip: RemoteIP,
    locale: &'static str,
}

async fn send(
    ctx: &AppContext,
    v: &TeraView,
    visit: Visit<'_>,
    wanted: Wanted,
    request: Request,
) -> Result<Response> {
    let Some(site) = site_of(ctx, visit.headers).await? else {
        return not_found();
    };
    let subject = subject(ctx, &site, &wanted).await?;
    let locale = visit.locale;
    let done = || {
        let query = query_of(&subject);
        format::redirect(&format!(
            "{}?{query}&sent=true",
            localized("/apply", locale)
        ))
    };
    // A robot is told all is well and nothing is stored.
    if !request.website.is_empty() {
        return done();
    }
    let ip = match visit.ip {
        RemoteIP::Forwarded(ip) | RemoteIP::Socket(ip) => ip.to_string(),
        RemoteIP::None => "unknown".to_string(),
    };
    let checked = match request.check(locale) {
        Ok(checked) if !applications::Model::too_many_from(&ctx.db, &ip).await? => checked,
        outcome => {
            let error = outcome.err().unwrap_or(if locale == "en" {
                "Too many applications from your connection. Please try again later"
            } else {
                "طلبات كثيرة من اتصالك. حاول مرة أخرى لاحقاً"
            });
            let shown = Shown {
                subject,
                form: request,
                error: Some(error),
                sent: false,
            };
            return render(ctx, v, &site, locale, shown).await;
        }
    };
    applications::Model::submit(&ctx.db, site.id, locale, &ip, subject.clone(), checked).await?;
    done()
}

#[debug_handler]
async fn show_ar(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(wanted): Query<Wanted>,
) -> Result<Response> {
    show(&ctx, &v, &headers, "ar", wanted).await
}

#[debug_handler]
async fn show_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(wanted): Query<Wanted>,
) -> Result<Response> {
    show(&ctx, &v, &headers, "en", wanted).await
}

#[debug_handler]
async fn send_ar(
    ip: RemoteIP,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(wanted): Query<Wanted>,
    Form(request): Form<Request>,
) -> Result<Response> {
    let visit = Visit {
        headers: &headers,
        ip,
        locale: "ar",
    };
    send(&ctx, &v, visit, wanted, request).await
}

#[debug_handler]
async fn send_en(
    ip: RemoteIP,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(wanted): Query<Wanted>,
    Form(request): Form<Request>,
) -> Result<Response> {
    let visit = Visit {
        headers: &headers,
        ip,
        locale: "en",
    };
    send(&ctx, &v, visit, wanted, request).await
}

#[derive(Debug, Deserialize)]
struct Filter {
    status: Option<String>,
}

#[derive(Debug, Serialize)]
struct Option_ {
    key: &'static str,
    label: &'static str,
    selected: bool,
}

#[derive(Debug, Serialize)]
struct Row {
    id: i64,
    date: String,
    site_name: String,
    item_title: String,
    name: String,
    phone: String,
    email: String,
    city: String,
    message: String,
    statuses: Vec<Option_>,
}

#[derive(Debug, Serialize)]
struct AdminPage {
    user_name: String,
    filters: Vec<Option_>,
    rows: Vec<Row>,
}

/// The sites whose applications this user may read.
async fn admin_sites(ctx: &AppContext, user: &users::Model) -> Result<Vec<sites::Model>> {
    let access = access(ctx, user).await?;
    let sites: Vec<_> = sites::Model::all(&ctx.db)
        .await?
        .into_iter()
        .filter(|site| access.is_admin_of(site.id))
        .collect();
    if sites.is_empty() {
        return Err(forbidden());
    }
    Ok(sites)
}

fn options(selected: &str) -> Vec<Option_> {
    STATUSES
        .iter()
        .map(|&(key, label)| Option_ {
            key,
            label,
            selected: key == selected,
        })
        .collect()
}

fn date(row: &applications::Model) -> String {
    // Saudi Arabia is three hours ahead of UTC all year.
    (row.created_at + chrono::Duration::hours(3))
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

#[debug_handler]
async fn admin_list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Query(filter): Query<Filter>,
) -> Result<Response> {
    let sites = admin_sites(&ctx, &user).await?;
    let ids: Vec<i64> = sites.iter().map(|site| site.id).collect();
    let status = filter.status.as_deref().filter(|s| !s.is_empty());
    let rows = applications::Model::on_sites(&ctx.db, &ids, status)
        .await?
        .into_iter()
        .map(|row| Row {
            id: row.id,
            date: date(&row),
            site_name: sites
                .iter()
                .find(|site| site.id == row.site_id)
                .map(|site| site.name_ar.clone())
                .unwrap_or_default(),
            statuses: options(&row.status),
            item_title: row.item_title,
            name: row.name,
            phone: row.phone,
            email: row.email,
            city: row.city,
            message: row.message,
        })
        .collect();
    format::render().view(
        &v,
        "admin/applications.html",
        AdminPage {
            user_name: user.name,
            filters: options(status.unwrap_or_default()),
            rows,
        },
    )
}

/// The application, if this user is an admin of the site it came to.
async fn owned(ctx: &AppContext, user: &users::Model, id: i64) -> Result<applications::Model> {
    let sites = admin_sites(ctx, user).await?;
    let row = applications::Model::find(&ctx.db, id).await?;
    if sites.iter().any(|site| site.id == row.site_id) {
        Ok(row)
    } else {
        Err(forbidden())
    }
}

#[derive(Debug, Deserialize)]
struct StatusForm {
    status: String,
}

#[debug_handler]
async fn set_status(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<StatusForm>,
) -> Result<Response> {
    let row = owned(&ctx, &user, id).await?;
    if !STATUSES.iter().any(|(key, _)| *key == form.status) {
        return Err(Error::CustomError(
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorDetail::new("status", "حالة غير معروفة"),
        ));
    }
    row.set_status(&ctx.db, &form.status).await?;
    format::redirect("/admin/applications")
}

#[debug_handler]
async fn export(CurrentUser(user): SignedIn, State(ctx): State<AppContext>) -> Result<Response> {
    let sites = admin_sites(&ctx, &user).await?;
    let ids: Vec<i64> = sites.iter().map(|site| site.id).collect();
    // The byte order mark makes Excel read the Arabic correctly.
    let mut csv = String::from("\u{feff}date,for,name,phone,email,city,message,status\r\n");
    for row in applications::Model::on_sites(&ctx.db, &ids, None).await? {
        let cells = [
            date(&row),
            row.item_title.clone(),
            row.name.clone(),
            row.phone.clone(),
            row.email.clone(),
            row.city.clone(),
            row.message.clone(),
            row.status.clone(),
        ];
        let line: Vec<String> = cells.iter().map(|c| applications::csv_cell(c)).collect();
        csv.push_str(&line.join(","));
        csv.push_str("\r\n");
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"applications.csv\"",
            ),
        ],
        csv,
    )
        .into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/apply", get(show_ar))
        .add("/apply", post(send_ar))
        .add("/en/apply", get(show_en))
        .add("/en/apply", post(send_en))
        .add("/admin/applications", get(admin_list))
        .add("/admin/applications/export", get(export))
        .add("/admin/applications/{id}/status", post(set_status))
}
