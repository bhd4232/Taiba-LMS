//! The student's side: registration, sign-in, their courses, lessons, quizzes,
//! certificates. Every handler that shows a student's own data looks the row up
//! through the signed-in student, never by the address alone.

use std::collections::{HashMap, HashSet};

use axum::{extract::Query, http::HeaderMap, http::StatusCode, Form};
use loco_rs::{
    auth::session::{CurrentUser, Session},
    controller::middleware::remote_ip::RemoteIP,
    prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::{
    controllers::public::{site_of, site_view},
    models::{
        _entities::{
            assessments, attendances, certificates, enrollments, invoices, lesson_completions,
            lessons, students, submissions,
        },
        courses, diplomas, learning, login_attempts, sites,
        users::{self, RegisterParams},
    },
    views::public::{PageView, SiteView},
};

type MaybeUser = Option<CurrentUser<users::Model>>;

/// Shorter than the staff minimum: a student account opens only their own page.
const PASSWORD_LENGTH: usize = 8;

#[derive(Debug, Serialize)]
struct Shell {
    site: SiteView,
    page: PageView,
}

async fn shell(ctx: &AppContext, site: &sites::Model, current: &str) -> Result<Shell> {
    Ok(Shell {
        site: site_view(ctx, site, "ar", current).await?,
        page: PageView::new("ar", None),
    })
}

struct Student {
    user: users::Model,
    profile: students::Model,
}

async fn student(ctx: &AppContext, user: MaybeUser) -> Result<Option<Student>> {
    let Some(CurrentUser(user)) = user else {
        return Ok(None);
    };
    let profile = students::Entity::find()
        .filter(students::Column::UserId.eq(user.id))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    Ok(profile.map(|profile| Student { user, profile }))
}

fn client_ip(remote: &RemoteIP) -> String {
    match remote {
        RemoteIP::Forwarded(ip) | RemoteIP::Socket(ip) => ip.to_string(),
        RemoteIP::None => "unknown".to_string(),
    }
}

/// `DD` of the Saudi day, which is three hours ahead of UTC all year.
pub(super) fn today() -> String {
    (chrono::Utc::now() + chrono::Duration::hours(3))
        .format("%Y-%m-%d")
        .to_string()
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct SignUp {
    #[serde(default)]
    name: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    email: String,
    #[serde(default, skip_serializing)]
    password: String,
    consent: Option<String>,
    /// Hidden from people; only form-filling robots write in it.
    #[serde(default, skip_serializing)]
    website: String,
}

#[derive(Debug, Serialize)]
struct AccessPage {
    #[serde(flatten)]
    shell: Shell,
    registering: bool,
    form: SignUp,
    error: Option<&'static str>,
}

async fn access_page(
    ctx: &AppContext,
    v: &TeraView,
    site: &sites::Model,
    registering: bool,
    form: SignUp,
    refused: Option<(StatusCode, &'static str)>,
) -> Result<Response> {
    let path = if registering { "/register" } else { "/login" };
    format::render()
        .status(refused.map_or(StatusCode::OK, |(status, _)| status))
        .view(
            v,
            "portal/access.html",
            AccessPage {
                shell: shell(ctx, site, path).await?,
                registering,
                form,
                error: refused.map(|(_, message)| message),
            },
        )
}

#[debug_handler]
async fn login_page(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    access_page(&ctx, &v, &site, false, SignUp::default(), None).await
}

#[debug_handler]
async fn login(
    remote: RemoteIP,
    session: Session,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Form(form): Form<SignUp>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let ip = client_ip(&remote);
    if !login_attempts::Model::admit(&ctx.db, &ip, &form.email).await? {
        let refused = (
            StatusCode::TOO_MANY_REQUESTS,
            "محاولات كثيرة. انتظر ربع ساعة ثم حاول مرة أخرى",
        );
        return access_page(&ctx, &v, &site, false, form, Some(refused)).await;
    }
    if let Some(user) = users::Model::authenticate(&ctx.db, &form.email, &form.password).await? {
        login_attempts::Model::clear(&ctx.db, &ip, &form.email).await?;
        let session = session.renew().set_user_id(user.pid.to_string());
        let next = crate::controllers::admin::landing(&ctx, &user).await?;
        return Ok((session, format::redirect(next)?).into_response());
    }
    let refused = (
        StatusCode::UNAUTHORIZED,
        "البريد الإلكتروني أو كلمة المرور غير صحيحة",
    );
    access_page(&ctx, &v, &site, false, form, Some(refused)).await
}

#[debug_handler]
async fn register_page(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    access_page(&ctx, &v, &site, true, SignUp::default(), None).await
}

fn problem_with(form: &SignUp) -> Option<&'static str> {
    let digits = form.phone.chars().filter(char::is_ascii_digit).count();
    if form.name.trim().chars().count() < 3 {
        Some("اكتب اسمك الكامل")
    } else if digits < 8
        || form.phone.chars().count() > 30
        || !form
            .phone
            .chars()
            .all(|c| c.is_ascii_digit() || " +-()".contains(c))
    {
        Some("اكتب رقم جوال صحيحاً")
    } else if !form.email.contains('@') || !form.email.contains('.') {
        Some("البريد الإلكتروني غير صحيح")
    } else if form.password.chars().count() < PASSWORD_LENGTH {
        Some("كلمة المرور يجب ألا تقل عن 8 أحرف")
    } else if form.consent.is_none() {
        Some("يلزم الموافقة على حفظ بياناتك")
    } else {
        None
    }
}

#[debug_handler]
async fn register(
    remote: RemoteIP,
    session: Session,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Form(mut form): Form<SignUp>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    // A robot is sent on its way and nothing is stored.
    if !form.website.is_empty() {
        return format::redirect("/login");
    }
    form.email = form.email.trim().to_lowercase();
    let refuse = |message| Some((StatusCode::UNPROCESSABLE_ENTITY, message));
    if let Some(problem) = problem_with(&form) {
        return access_page(&ctx, &v, &site, true, form, refuse(problem)).await;
    }
    // Counted like sign-in tries, so accounts cannot be made in bulk.
    if !login_attempts::Model::admit(&ctx.db, &client_ip(&remote), "register").await? {
        let message = "طلبات كثيرة من اتصالك. حاول مرة أخرى لاحقاً";
        let refused = Some((StatusCode::TOO_MANY_REQUESTS, message));
        return access_page(&ctx, &v, &site, true, form, refused).await;
    }
    if users::Model::find_by_email(&ctx.db, &form.email)
        .await
        .is_ok()
    {
        let message = "يوجد حساب بهذا البريد. استخدم صفحة الدخول";
        return access_page(&ctx, &v, &site, true, form, refuse(message)).await;
    }
    let user = users::Model::create_with_password(
        &ctx.db,
        &RegisterParams {
            email: form.email.clone(),
            password: form.password.clone(),
            name: form.name.trim().chars().take(120).collect(),
        },
    )
    .await?;
    students::ActiveModel {
        user_id: ActiveValue::set(user.id),
        site_id: ActiveValue::set(site.id),
        phone: ActiveValue::set(form.phone.trim().to_string()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .map_err(ModelError::from)?;
    let session = session.renew().set_user_id(user.pid.to_string());
    Ok((session, format::redirect("/account")?).into_response())
}

#[debug_handler]
async fn logout(session: Session, State(_ctx): State<AppContext>) -> Result<Response> {
    Ok((session.clear(), format::redirect("/login")?).into_response())
}

#[derive(Debug, Serialize)]
struct Mine {
    id: i64,
    title: String,
    kind_label: &'static str,
    status_label: &'static str,
    open: bool,
    completed: bool,
    progress: usize,
    lesson_count: usize,
    grade: String,
    attendance: Option<usize>,
    certificate: Option<String>,
}

#[derive(Debug, Serialize)]
struct Bill {
    number: String,
    title: String,
    amount: String,
    vat: String,
    total: String,
    paid: bool,
    paid_on: String,
}

#[derive(Debug, Serialize)]
struct Choice {
    value: String,
    label: String,
}

#[derive(Debug, Serialize)]
struct AccountPage {
    #[serde(flatten)]
    shell: Shell,
    name: String,
    mine: Vec<Mine>,
    bills: Vec<Bill>,
    choices: Vec<Choice>,
}

fn kind_label(kind: &str) -> &'static str {
    if kind == "course" {
        "دورة"
    } else {
        "دبلوم"
    }
}

/// Everything about each of the student's enrolments, newest first.
async fn my_enrollments(ctx: &AppContext, profile: &students::Model) -> Result<Vec<Mine>> {
    let db = &ctx.db;
    let rows = enrollments::Entity::find()
        .filter(enrollments::Column::StudentId.eq(profile.id))
        .order_by_desc(enrollments::Column::Id)
        .all(db)
        .await
        .map_err(ModelError::from)?;
    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let done = lesson_completions::Entity::find()
        .filter(lesson_completions::Column::EnrollmentId.is_in(ids.clone()))
        .all(db)
        .await
        .map_err(ModelError::from)?;
    let days = attendances::Entity::find()
        .filter(attendances::Column::EnrollmentId.is_in(ids.clone()))
        .all(db)
        .await
        .map_err(ModelError::from)?;
    let issued = certificates::Entity::find()
        .filter(certificates::Column::EnrollmentId.is_in(ids))
        .filter(certificates::Column::Revoked.eq(false))
        .all(db)
        .await
        .map_err(ModelError::from)?;

    let mut mine = Vec::new();
    for row in rows {
        let lesson_ids: HashSet<i64> = lessons::Entity::find()
            .filter(lessons::Column::Kind.eq(row.kind.as_str()))
            .filter(lessons::Column::ItemId.eq(row.item_id))
            .all(db)
            .await
            .map_err(ModelError::from)?
            .into_iter()
            .map(|lesson| lesson.id)
            .collect();
        let finished = done
            .iter()
            .filter(|c| c.enrollment_id == row.id && lesson_ids.contains(&c.lesson_id))
            .count();
        let recorded: Vec<_> = days.iter().filter(|d| d.enrollment_id == row.id).collect();
        let present = recorded.iter().filter(|d| d.present).count();
        mine.push(Mine {
            id: row.id,
            kind_label: kind_label(&row.kind),
            status_label: learning::status_label(&row.status),
            open: learning::is_open(&row.status),
            completed: row.status == "completed",
            progress: if lesson_ids.is_empty() {
                0
            } else {
                finished * 100 / lesson_ids.len()
            },
            lesson_count: lesson_ids.len(),
            grade: row.grade.unwrap_or_default(),
            attendance: learning::attendance_percent(present, recorded.len()),
            certificate: issued
                .iter()
                .find(|c| c.enrollment_id == row.id)
                .map(|c| c.code.clone()),
            title: row.item_title,
        });
    }
    Ok(mine)
}

async fn my_bills(ctx: &AppContext, profile: &students::Model) -> Result<Vec<Bill>> {
    let titles: HashMap<i64, String> = enrollments::Entity::find()
        .filter(enrollments::Column::StudentId.eq(profile.id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| (row.id, row.item_title))
        .collect();
    Ok(invoices::Entity::find()
        .filter(invoices::Column::EnrollmentId.is_in(titles.keys().copied()))
        .filter(invoices::Column::Status.ne("cancelled"))
        .order_by_desc(invoices::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| {
            let vat = learning::vat(row.amount, row.vat_percent);
            Bill {
                title: titles.get(&row.enrollment_id).cloned().unwrap_or_default(),
                number: row.number,
                amount: learning::riyals(row.amount),
                vat: learning::riyals(vat),
                total: learning::riyals(row.amount + vat),
                paid: row.status == "paid",
                paid_on: row.paid_on.unwrap_or_default(),
            }
        })
        .collect())
}

/// What the student may still ask to join: everything live on their site.
async fn open_choices(ctx: &AppContext, profile: &students::Model) -> Result<Vec<Choice>> {
    let taken: HashSet<(String, i64)> = enrollments::Entity::find()
        .filter(enrollments::Column::StudentId.eq(profile.id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| (row.kind, row.item_id))
        .collect();
    let diplomas = diplomas::Model::list_published(&ctx.db, profile.site_id, "ar")
        .await?
        .into_iter()
        .map(|(diploma, text)| ("diploma", diploma.id, text.title));
    let courses = courses::Model::list_published(&ctx.db, profile.site_id, "ar")
        .await?
        .into_iter()
        .map(|(course, text)| ("course", course.id, text.title));
    Ok(diplomas
        .chain(courses)
        .filter(|(kind, id, _)| !taken.contains(&((*kind).to_string(), *id)))
        .map(|(kind, id, title)| Choice {
            value: format!("{kind}:{id}"),
            label: format!("{}: {title}", kind_label(kind)),
        })
        .collect())
}

#[debug_handler]
async fn account(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    format::render().view(
        &v,
        "portal/account.html",
        AccountPage {
            shell: shell(&ctx, &site, "/account").await?,
            name: me.user.name,
            mine: my_enrollments(&ctx, &me.profile).await?,
            bills: my_bills(&ctx, &me.profile).await?,
            choices: open_choices(&ctx, &me.profile).await?,
        },
    )
}

#[derive(Debug, Deserialize)]
struct EnrollForm {
    /// `course:12` or `diploma:3`.
    item: String,
}

#[debug_handler]
async fn enroll(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    Form(form): Form<EnrollForm>,
) -> Result<Response> {
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    // Only what is offered to them can be asked for.
    let Some(choice) = open_choices(&ctx, &me.profile)
        .await?
        .into_iter()
        .find(|choice| choice.value == form.item)
    else {
        return format::redirect("/account");
    };
    let (kind, id) = choice.value.split_once(':').unwrap_or_default();
    let id: i64 = id.parse().map_err(|_| Error::NotFound)?;
    enrollments::ActiveModel {
        student_id: ActiveValue::set(me.profile.id),
        kind: ActiveValue::set(kind.to_string()),
        item_id: ActiveValue::set(id),
        item_title: ActiveValue::set(learning::item_title(&ctx.db, kind, id, "ar").await?),
        status: ActiveValue::set("pending".to_string()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .map_err(ModelError::from)?;
    format::redirect("/account")
}

/// The enrolment, only if it is this student's and its lessons are open.
async fn open_enrollment(ctx: &AppContext, me: &Student, id: i64) -> Result<enrollments::Model> {
    enrollments::Entity::find_by_id(id)
        .filter(enrollments::Column::StudentId.eq(me.profile.id))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .filter(|row| learning::is_open(&row.status))
        .ok_or(Error::NotFound)
}

#[derive(Debug, Serialize)]
struct Step {
    id: i64,
    title: String,
    done: bool,
}

#[derive(Debug, Serialize)]
struct Task_ {
    id: i64,
    title: String,
    is_quiz: bool,
    result: String,
}

#[derive(Debug, Serialize)]
struct CourseRoom {
    #[serde(flatten)]
    shell: Shell,
    enrollment_id: i64,
    title: String,
    lessons: Vec<Step>,
    tasks: Vec<Task_>,
}

async fn lessons_of(ctx: &AppContext, row: &enrollments::Model) -> Result<Vec<lessons::Model>> {
    Ok(lessons::Entity::find()
        .filter(lessons::Column::Kind.eq(row.kind.as_str()))
        .filter(lessons::Column::ItemId.eq(row.item_id))
        .order_by_asc(lessons::Column::Position)
        .order_by_asc(lessons::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?)
}

async fn finished(ctx: &AppContext, enrollment_id: i64) -> Result<HashSet<i64>> {
    Ok(lesson_completions::Entity::find()
        .filter(lesson_completions::Column::EnrollmentId.eq(enrollment_id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| row.lesson_id)
        .collect())
}

fn result_of(task: &assessments::Model, sent: Option<&submissions::Model>) -> String {
    match sent {
        None => String::new(),
        Some(sent) => match sent.score {
            None => "أُرسل، بانتظار التصحيح".to_string(),
            Some(score) if score >= task.pass_mark => format!("ناجح: {score}%"),
            Some(score) => format!("لم تنجح: {score}%"),
        },
    }
}

#[debug_handler]
async fn room(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    let row = open_enrollment(&ctx, &me, id).await?;
    let done = finished(&ctx, row.id).await?;
    let sent = submissions::Entity::find()
        .filter(submissions::Column::EnrollmentId.eq(row.id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    let tasks = assessments::Entity::find()
        .filter(assessments::Column::Kind.eq(row.kind.as_str()))
        .filter(assessments::Column::ItemId.eq(row.item_id))
        .order_by_asc(assessments::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|task| Task_ {
            id: task.id,
            result: result_of(&task, sent.iter().find(|s| s.assessment_id == task.id)),
            is_quiz: task.style == "quiz",
            title: task.title,
        })
        .collect();
    let lessons = lessons_of(&ctx, &row)
        .await?
        .into_iter()
        .map(|lesson| Step {
            id: lesson.id,
            done: done.contains(&lesson.id),
            title: lesson.title_ar,
        })
        .collect();
    format::render().view(
        &v,
        "portal/room.html",
        CourseRoom {
            shell: shell(&ctx, &site, "/account").await?,
            enrollment_id: row.id,
            title: row.item_title,
            lessons,
            tasks,
        },
    )
}

#[derive(Debug, Serialize)]
struct LessonPage {
    #[serde(flatten)]
    shell: Shell,
    enrollment_id: i64,
    course_title: String,
    id: i64,
    title: String,
    body: String,
    player: Option<String>,
    link: Option<String>,
    done: bool,
    next: Option<i64>,
}

#[debug_handler]
async fn lesson(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path((id, lesson_id)): Path<(i64, i64)>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    let row = open_enrollment(&ctx, &me, id).await?;
    let all = lessons_of(&ctx, &row).await?;
    let Some(index) = all.iter().position(|l| l.id == lesson_id) else {
        return not_found();
    };
    let next = all.get(index + 1).map(|l| l.id);
    let lesson = all.into_iter().nth(index).ok_or(Error::NotFound)?;
    let player = learning::embed_url(&lesson.video_url);
    let link = (player.is_none() && lesson.video_url.starts_with("https://"))
        .then(|| lesson.video_url.clone());
    format::render().view(
        &v,
        "portal/lesson.html",
        LessonPage {
            shell: shell(&ctx, &site, "/account").await?,
            enrollment_id: row.id,
            course_title: row.item_title.clone(),
            id: lesson.id,
            title: lesson.title_ar,
            body: lesson.body_ar,
            player,
            link,
            done: finished(&ctx, row.id).await?.contains(&lesson_id),
            next,
        },
    )
}

#[debug_handler]
async fn finish_lesson(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    Path((id, lesson_id)): Path<(i64, i64)>,
) -> Result<Response> {
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    let row = open_enrollment(&ctx, &me, id).await?;
    if !lessons_of(&ctx, &row)
        .await?
        .iter()
        .any(|l| l.id == lesson_id)
    {
        return not_found();
    }
    if !finished(&ctx, row.id).await?.contains(&lesson_id) {
        lesson_completions::ActiveModel {
            enrollment_id: ActiveValue::set(row.id),
            lesson_id: ActiveValue::set(lesson_id),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    }
    format::redirect(&format!("/learn/{id}"))
}

/// The quiz or assignment, only if it belongs to what was enrolled in.
async fn task_of(
    ctx: &AppContext,
    row: &enrollments::Model,
    id: i64,
) -> Result<assessments::Model> {
    assessments::Entity::find_by_id(id)
        .filter(assessments::Column::Kind.eq(row.kind.as_str()))
        .filter(assessments::Column::ItemId.eq(row.item_id))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .ok_or(Error::NotFound)
}

async fn sent_for(
    ctx: &AppContext,
    enrollment_id: i64,
    assessment_id: i64,
) -> Result<Option<submissions::Model>> {
    Ok(submissions::Entity::find()
        .filter(submissions::Column::EnrollmentId.eq(enrollment_id))
        .filter(submissions::Column::AssessmentId.eq(assessment_id))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?)
}

#[derive(Debug, Serialize)]
struct Asked {
    name: String,
    text: String,
    options: Vec<String>,
}

#[derive(Debug, Serialize)]
struct TaskPage {
    #[serde(flatten)]
    shell: Shell,
    enrollment_id: i64,
    course_title: String,
    title: String,
    is_quiz: bool,
    action: String,
    body: String,
    questions: Vec<Asked>,
    result: String,
    feedback: String,
    answer: String,
    /// Whether the form is offered: not after passing, nor while waiting.
    open: bool,
}

#[debug_handler]
async fn task(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path((id, task_id)): Path<(i64, i64)>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    let row = open_enrollment(&ctx, &me, id).await?;
    let task = task_of(&ctx, &row, task_id).await?;
    let sent = sent_for(&ctx, row.id, task.id).await?;
    let is_quiz = task.style == "quiz";
    let questions = if is_quiz {
        learning::parse_quiz(&task.body)
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(i, q)| Asked {
                name: format!("q{i}"),
                text: q.text,
                options: q.options,
            })
            .collect()
    } else {
        Vec::new()
    };
    let open = match &sent {
        None => true,
        Some(sent) => sent.score.is_some_and(|score| score < task.pass_mark),
    };
    format::render().view(
        &v,
        "portal/task.html",
        TaskPage {
            shell: shell(&ctx, &site, "/account").await?,
            enrollment_id: row.id,
            course_title: row.item_title,
            result: result_of(&task, sent.as_ref()),
            feedback: sent
                .as_ref()
                .map(|s| s.feedback.clone())
                .unwrap_or_default(),
            answer: sent
                .as_ref()
                .filter(|_| !is_quiz)
                .map(|s| s.answers.clone())
                .unwrap_or_default(),
            action: format!("/learn/{id}/tasks/{task_id}"),
            body: if is_quiz { String::new() } else { task.body },
            title: task.title,
            is_quiz,
            questions,
            open,
        },
    )
}

#[debug_handler]
async fn send_task(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    Path((id, task_id)): Path<(i64, i64)>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response> {
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    let row = open_enrollment(&ctx, &me, id).await?;
    let task = task_of(&ctx, &row, task_id).await?;
    let back = format!("/learn/{id}/tasks/{task_id}");
    let old = sent_for(&ctx, row.id, task.id).await?;
    // Passed or waiting to be marked: nothing to send again.
    if old
        .as_ref()
        .is_some_and(|s| s.score.is_none_or(|score| score >= task.pass_mark))
    {
        return format::redirect(&back);
    }
    let (answers, score) = if task.style == "quiz" {
        let questions = learning::parse_quiz(&task.body).map_err(|_| Error::NotFound)?;
        let chosen: Vec<Option<usize>> = (0..questions.len())
            .map(|i| form.get(&format!("q{i}")).and_then(|v| v.parse().ok()))
            .collect();
        let score = learning::grade(&questions, &chosen);
        let answers = chosen
            .iter()
            .map(|c| c.map_or_else(|| "-".to_string(), |n| n.to_string()))
            .collect::<Vec<_>>()
            .join(",");
        (answers, Some(score))
    } else {
        let answer: String = form
            .get("answer")
            .map_or("", |v| v.trim())
            .chars()
            .take(20_000)
            .collect();
        if answer.is_empty() {
            return format::redirect(&back);
        }
        (answer, None)
    };
    match old {
        Some(old) => {
            let mut old = old.into_active_model();
            old.answers = ActiveValue::set(answers);
            old.score = ActiveValue::set(score);
            old.feedback = ActiveValue::set(String::new());
            old.update(&ctx.db).await.map_err(ModelError::from)?;
        }
        None => {
            submissions::ActiveModel {
                assessment_id: ActiveValue::set(task.id),
                enrollment_id: ActiveValue::set(row.id),
                answers: ActiveValue::set(answers),
                score: ActiveValue::set(score),
                feedback: ActiveValue::set(String::new()),
                ..Default::default()
            }
            .insert(&ctx.db)
            .await
            .map_err(ModelError::from)?;
        }
    }
    format::redirect(&back)
}

#[derive(Debug, Serialize)]
struct TranscriptPage {
    #[serde(flatten)]
    shell: Shell,
    name: String,
    today: String,
    mine: Vec<Mine>,
}

#[debug_handler]
async fn transcript(
    user: MaybeUser,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let Some(me) = student(&ctx, user).await? else {
        return format::redirect("/login");
    };
    let mine = my_enrollments(&ctx, &me.profile)
        .await?
        .into_iter()
        .filter(|row| row.open)
        .collect();
    format::render().view(
        &v,
        "portal/transcript.html",
        TranscriptPage {
            shell: shell(&ctx, &site, "/account").await?,
            name: me.user.name,
            today: today(),
            mine,
        },
    )
}

#[derive(Debug, Serialize)]
struct Proof {
    code: String,
    student_name: String,
    item_title: String,
    issued_on: String,
    revoked: bool,
}

async fn proof(ctx: &AppContext, code: &str) -> Result<Option<Proof>> {
    Ok(certificates::Entity::find()
        .filter(certificates::Column::Code.eq(code.trim().to_uppercase()))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .map(|row| Proof {
            code: row.code,
            student_name: row.student_name,
            item_title: row.item_title,
            issued_on: row.issued_on,
            revoked: row.revoked,
        }))
}

#[derive(Debug, Serialize)]
struct VerifyPage {
    #[serde(flatten)]
    shell: Shell,
    code: String,
    searched: bool,
    proof: Option<Proof>,
}

#[derive(Debug, Deserialize)]
struct Wanted {
    #[serde(default)]
    code: String,
}

#[debug_handler]
async fn verify(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(wanted): Query<Wanted>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let code = wanted.code.trim().to_string();
    let found = if code.is_empty() {
        None
    } else {
        proof(&ctx, &code).await?
    };
    format::render().view(
        &v,
        "portal/verify.html",
        VerifyPage {
            shell: shell(&ctx, &site, "/verify").await?,
            searched: !code.is_empty(),
            code,
            proof: found,
        },
    )
}

#[debug_handler]
async fn certificate(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let Some(found) = proof(&ctx, &code).await?.filter(|p| !p.revoked) else {
        return not_found();
    };
    format::render().view(
        &v,
        "portal/certificate.html",
        VerifyPage {
            shell: shell(&ctx, &site, "/verify").await?,
            searched: true,
            code,
            proof: Some(found),
        },
    )
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/login", get(login_page))
        .add("/login", post(login))
        .add("/register", get(register_page))
        .add("/register", post(register))
        .add("/logout", post(logout))
        .add("/account", get(account))
        .add("/account/enroll", post(enroll))
        .add("/account/transcript", get(transcript))
        .add("/learn/{id}", get(room))
        .add("/learn/{id}/lessons/{lesson_id}", get(lesson))
        .add("/learn/{id}/lessons/{lesson_id}", post(finish_lesson))
        .add("/learn/{id}/tasks/{task_id}", get(task))
        .add("/learn/{id}/tasks/{task_id}", post(send_task))
        .add("/verify", get(verify))
        .add("/certificate/{code}", get(certificate))
}
