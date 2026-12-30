//! The staff side of the student area: lessons and quizzes, students and their
//! enrolments, invoices, certificates, and the instructor's pages.

use std::collections::HashMap;

use axum::{extract::Query, http::StatusCode, Form};
use loco_rs::{auth::session::CurrentUser, controller::ErrorDetail, prelude::*};
use serde::{Deserialize, Serialize};

use crate::{
    controllers::{
        admin::{access, forbidden},
        portal::today,
    },
    models::{
        _entities::{
            assessments, attendances, certificates, enrollments, invoices, lessons, students,
            submissions, teachings,
        },
        activity_logs, courses, diplomas, learning,
        site_users::Access,
        sites, users,
    },
};

type SignedIn = CurrentUser<users::Model>;

fn refused(message: &str) -> Error {
    Error::CustomError(
        StatusCode::UNPROCESSABLE_ENTITY,
        ErrorDetail::new("refused", message),
    )
}

fn db_err(err: sea_orm::DbErr) -> Error {
    ModelError::from(err).into()
}

/// The sites this user administers. None means no business with students.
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

fn kind_label(kind: &str) -> &'static str {
    if kind == "course" {
        "دورة"
    } else {
        "دبلوم"
    }
}

#[derive(Debug, Serialize)]
struct Choice {
    value: String,
    label: String,
}

/// Every course and diploma, as `kind:id`.
async fn every_item(ctx: &AppContext) -> Result<Vec<(&'static str, i64, String)>> {
    let mut items: Vec<_> = diplomas::Model::overview(&ctx.db)
        .await?
        .into_iter()
        .map(|(diploma, title, _)| ("diploma", diploma.id, title))
        .collect();
    items.extend(
        courses::Model::overview(&ctx.db)
            .await?
            .into_iter()
            .map(|item| ("course", item.course.id, item.title)),
    );
    Ok(items)
}

fn choices(items: &[(&'static str, i64, String)]) -> Vec<Choice> {
    items
        .iter()
        .map(|(kind, id, title)| Choice {
            value: format!("{kind}:{id}"),
            label: format!("{}: {title}", kind_label(kind)),
        })
        .collect()
}

fn split_item(value: &str) -> Result<(String, i64)> {
    let (kind, id) = value.split_once(':').ok_or(Error::NotFound)?;
    if !learning::is_kind(kind) {
        return Err(Error::NotFound);
    }
    Ok((kind.to_string(), id.parse().map_err(|_| Error::NotFound)?))
}

// ---------------------------------------------------------------- students

#[derive(Debug, Serialize)]
struct StudentRow {
    id: i64,
    name: String,
    email: String,
    phone: String,
    site_name: String,
    pending: usize,
    total: usize,
}

#[derive(Debug, Serialize)]
struct StudentsPage {
    user_name: String,
    rows: Vec<StudentRow>,
}

#[debug_handler]
async fn student_list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let sites = admin_sites(&ctx, &user).await?;
    let found = students::Entity::find()
        .filter(students::Column::SiteId.is_in(sites.iter().map(|s| s.id)))
        .order_by_desc(students::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let accounts: HashMap<i64, users::Model> = users::Entity::find()
        .filter(users::users::Column::Id.is_in(found.iter().map(|s| s.user_id)))
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|u| (u.id, u))
        .collect();
    let joined = enrollments::Entity::find()
        .filter(enrollments::Column::StudentId.is_in(found.iter().map(|s| s.id)))
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let rows = found
        .into_iter()
        .filter_map(|student| {
            let account = accounts.get(&student.user_id)?;
            let own: Vec<_> = joined
                .iter()
                .filter(|e| e.student_id == student.id)
                .collect();
            Some(StudentRow {
                id: student.id,
                name: account.name.clone(),
                email: account.email.clone(),
                phone: student.phone,
                site_name: sites
                    .iter()
                    .find(|s| s.id == student.site_id)
                    .map(|s| s.name_ar.clone())
                    .unwrap_or_default(),
                pending: own.iter().filter(|e| e.status == "pending").count(),
                total: own.len(),
            })
        })
        .collect();
    format::render().view(
        &v,
        "admin/students.html",
        StudentsPage {
            user_name: user.name,
            rows,
        },
    )
}

/// The student, if they belong to a site this user administers.
async fn owned_student(ctx: &AppContext, user: &users::Model, id: i64) -> Result<students::Model> {
    let sites = admin_sites(ctx, user).await?;
    let student = students::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    if sites.iter().any(|s| s.id == student.site_id) {
        Ok(student)
    } else {
        Err(forbidden())
    }
}

async fn owned_enrollment(
    ctx: &AppContext,
    user: &users::Model,
    id: i64,
) -> Result<enrollments::Model> {
    let row = enrollments::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    owned_student(ctx, user, row.student_id).await?;
    Ok(row)
}

#[derive(Debug, Serialize)]
struct StatusOption {
    key: &'static str,
    label: &'static str,
    selected: bool,
}

#[derive(Debug, Serialize)]
struct Bill {
    id: i64,
    number: String,
    total: String,
    status: String,
    paid_on: String,
    method: String,
}

#[derive(Debug, Serialize)]
struct Paper {
    id: i64,
    code: String,
    issued_on: String,
    revoked: bool,
}

#[derive(Debug, Serialize)]
struct Joined {
    id: i64,
    title: String,
    kind_label: &'static str,
    statuses: Vec<StatusOption>,
    completed: bool,
    grade: String,
    attendance: Option<usize>,
    bills: Vec<Bill>,
    papers: Vec<Paper>,
    can_issue: bool,
}

#[derive(Debug, Serialize)]
struct StudentPage {
    user_name: String,
    id: i64,
    /// The account, for setting a new password.
    account_id: i64,
    name: String,
    email: String,
    phone: String,
    rows: Vec<Joined>,
    choices: Vec<Choice>,
}

#[debug_handler]
async fn student_show(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let student = owned_student(&ctx, &user, id).await?;
    let account = users::Entity::find_by_id(student.user_id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    let joined = enrollments::Entity::find()
        .filter(enrollments::Column::StudentId.eq(student.id))
        .order_by_desc(enrollments::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let ids: Vec<i64> = joined.iter().map(|e| e.id).collect();
    let bills = invoices::Entity::find()
        .filter(invoices::Column::EnrollmentId.is_in(ids.clone()))
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let papers = certificates::Entity::find()
        .filter(certificates::Column::EnrollmentId.is_in(ids.clone()))
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let days = attendances::Entity::find()
        .filter(attendances::Column::EnrollmentId.is_in(ids))
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let rows = joined
        .into_iter()
        .map(|row| {
            let recorded: Vec<_> = days.iter().filter(|d| d.enrollment_id == row.id).collect();
            let present = recorded.iter().filter(|d| d.present).count();
            let own: Vec<Paper> = papers
                .iter()
                .filter(|p| p.enrollment_id == row.id)
                .map(|p| Paper {
                    id: p.id,
                    code: p.code.clone(),
                    issued_on: p.issued_on.clone(),
                    revoked: p.revoked,
                })
                .collect();
            Joined {
                id: row.id,
                kind_label: kind_label(&row.kind),
                statuses: learning::STATUSES
                    .iter()
                    .map(|&(key, label)| StatusOption {
                        key,
                        label,
                        selected: key == row.status,
                    })
                    .collect(),
                completed: row.status == "completed",
                attendance: learning::attendance_percent(present, recorded.len()),
                bills: bills
                    .iter()
                    .filter(|b| b.enrollment_id == row.id)
                    .map(|b| Bill {
                        id: b.id,
                        number: b.number.clone(),
                        total: learning::riyals(b.amount + learning::vat(b.amount, b.vat_percent)),
                        status: b.status.clone(),
                        paid_on: b.paid_on.clone().unwrap_or_default(),
                        method: b.method.clone(),
                    })
                    .collect(),
                can_issue: row.status == "completed" && own.iter().all(|p| p.revoked),
                papers: own,
                grade: row.grade.unwrap_or_default(),
                title: row.item_title,
            }
        })
        .collect();
    format::render().view(
        &v,
        "admin/student.html",
        StudentPage {
            user_name: user.name,
            id: student.id,
            account_id: account.id,
            name: account.name,
            email: account.email,
            phone: student.phone,
            rows,
            choices: choices(&every_item(&ctx).await?),
        },
    )
}

#[derive(Debug, Deserialize)]
struct ItemForm {
    item: String,
}

#[debug_handler]
async fn student_enroll(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<ItemForm>,
) -> Result<Response> {
    let student = owned_student(&ctx, &user, id).await?;
    let (kind, item_id) = split_item(&form.item)?;
    let title = learning::item_title(&ctx.db, &kind, item_id, "ar").await?;
    let exists = enrollments::Entity::find()
        .filter(enrollments::Column::StudentId.eq(student.id))
        .filter(enrollments::Column::Kind.eq(kind.as_str()))
        .filter(enrollments::Column::ItemId.eq(item_id))
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .is_some();
    if !exists {
        enrollments::ActiveModel {
            student_id: ActiveValue::set(student.id),
            kind: ActiveValue::set(kind),
            item_id: ActiveValue::set(item_id),
            item_title: ActiveValue::set(title.clone()),
            status: ActiveValue::set("active".to_string()),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .map_err(db_err)?;
        activity_logs::Model::record(&ctx.db, &user.name, "تسجيل", "طالب", &title).await?;
    }
    format::redirect(&format!("/admin/students/{id}"))
}

#[derive(Debug, Deserialize)]
struct EnrollmentForm {
    status: String,
    #[serde(default)]
    grade: String,
}

#[debug_handler]
async fn enrollment_update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<EnrollmentForm>,
) -> Result<Response> {
    let row = owned_enrollment(&ctx, &user, id).await?;
    if !learning::STATUSES
        .iter()
        .any(|(key, _)| *key == form.status)
    {
        return Err(refused("حالة غير معروفة"));
    }
    let (student_id, title) = (row.student_id, row.item_title.clone());
    let completed_on =
        (form.status == "completed").then(|| row.completed_on.clone().unwrap_or_else(today));
    let grade: String = form.grade.trim().chars().take(20).collect();
    let mut row = row.into_active_model();
    row.status = ActiveValue::set(form.status);
    row.grade = ActiveValue::set((!grade.is_empty()).then_some(grade));
    row.completed_on = ActiveValue::set(completed_on);
    row.update(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "تعديل", "تسجيل", &title).await?;
    format::redirect(&format!("/admin/students/{student_id}"))
}

#[derive(Debug, Deserialize)]
struct InvoiceForm {
    amount: String,
    vat_percent: String,
}

#[debug_handler]
async fn invoice_create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<InvoiceForm>,
) -> Result<Response> {
    let row = owned_enrollment(&ctx, &user, id).await?;
    let amount = learning::parse_amount(&form.amount)
        .filter(|amount| *amount > 0)
        .ok_or_else(|| refused("المبلغ غير صحيح"))?;
    let vat_percent: i64 = form
        .vat_percent
        .trim()
        .parse()
        .ok()
        .filter(|p| (0..=100).contains(p))
        .ok_or_else(|| refused("نسبة الضريبة غير صحيحة"))?;
    let invoice = invoices::ActiveModel {
        enrollment_id: ActiveValue::set(row.id),
        // Replaced by the number made from the id just below.
        number: ActiveValue::set(uuid::Uuid::new_v4().to_string()),
        amount: ActiveValue::set(amount),
        vat_percent: ActiveValue::set(vat_percent),
        status: ActiveValue::set("unpaid".to_string()),
        method: ActiveValue::set(String::new()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .map_err(db_err)?;
    let number = format!("INV-{:06}", invoice.id);
    let mut invoice = invoice.into_active_model();
    invoice.number = ActiveValue::set(number.clone());
    invoice.update(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "إضافة", "فاتورة", &number).await?;
    format::redirect(&format!("/admin/students/{}", row.student_id))
}

#[derive(Debug, Deserialize)]
struct PayForm {
    /// Empty to cancel the invoice instead.
    #[serde(default)]
    method: String,
}

#[debug_handler]
async fn invoice_update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<PayForm>,
) -> Result<Response> {
    let invoice = invoices::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    let row = owned_enrollment(&ctx, &user, invoice.enrollment_id).await?;
    // A paid or cancelled invoice is a record; it is not changed again.
    if invoice.status != "unpaid" {
        return Err(refused("لا يمكن تعديل هذه الفاتورة"));
    }
    let method: String = form.method.trim().chars().take(40).collect();
    let number = invoice.number.clone();
    let mut invoice = invoice.into_active_model();
    let action = if method.is_empty() {
        invoice.status = ActiveValue::set("cancelled".to_string());
        "إلغاء"
    } else {
        invoice.status = ActiveValue::set("paid".to_string());
        invoice.paid_on = ActiveValue::set(Some(today()));
        invoice.method = ActiveValue::set(method);
        "تسجيل دفع"
    };
    invoice.update(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, action, "فاتورة", &number).await?;
    format::redirect(&format!("/admin/students/{}", row.student_id))
}

/// Ten characters without look-alikes, from a random UUID.
fn certificate_code() -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    uuid::Uuid::new_v4()
        .as_bytes()
        .iter()
        .take(10)
        .map(|byte| LETTERS[usize::from(*byte) % LETTERS.len()] as char)
        .collect()
}

#[debug_handler]
async fn certificate_issue(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let row = owned_enrollment(&ctx, &user, id).await?;
    if row.status != "completed" {
        return Err(refused("تصدر الشهادة بعد اكتمال الدراسة فقط"));
    }
    let valid = certificates::Entity::find()
        .filter(certificates::Column::EnrollmentId.eq(row.id))
        .filter(certificates::Column::Revoked.eq(false))
        .one(&ctx.db)
        .await
        .map_err(db_err)?;
    if valid.is_none() {
        let student = owned_student(&ctx, &user, row.student_id).await?;
        let account = users::Entity::find_by_id(student.user_id)
            .one(&ctx.db)
            .await
            .map_err(db_err)?
            .ok_or(Error::NotFound)?;
        certificates::ActiveModel {
            enrollment_id: ActiveValue::set(row.id),
            code: ActiveValue::set(certificate_code()),
            student_name: ActiveValue::set(account.name.clone()),
            item_title: ActiveValue::set(row.item_title.clone()),
            issued_on: ActiveValue::set(today()),
            revoked: ActiveValue::set(false),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .map_err(db_err)?;
        activity_logs::Model::record(&ctx.db, &user.name, "إصدار", "شهادة", &account.name).await?;
    }
    format::redirect(&format!("/admin/students/{}", row.student_id))
}

#[debug_handler]
async fn certificate_revoke(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let paper = certificates::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    let row = owned_enrollment(&ctx, &user, paper.enrollment_id).await?;
    let code = paper.code.clone();
    let mut paper = paper.into_active_model();
    paper.revoked = ActiveValue::set(true);
    paper.update(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "إلغاء", "شهادة", &code).await?;
    format::redirect(&format!("/admin/students/{}", row.student_id))
}

// ---------------------------------------------------------------- lessons

#[derive(Debug, Serialize)]
struct ItemRow {
    kind: &'static str,
    id: i64,
    label: &'static str,
    title: String,
    lessons: usize,
    tasks: usize,
}

#[derive(Debug, Serialize)]
struct LearningList {
    user_name: String,
    rows: Vec<ItemRow>,
}

#[debug_handler]
async fn learning_list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    access(&ctx, &user).await?;
    let written = lessons::Entity::find().all(&ctx.db).await.map_err(db_err)?;
    let tasks = assessments::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let rows = every_item(&ctx)
        .await?
        .into_iter()
        .map(|(kind, id, title)| ItemRow {
            lessons: written
                .iter()
                .filter(|l| l.kind == kind && l.item_id == id)
                .count(),
            tasks: tasks
                .iter()
                .filter(|t| t.kind == kind && t.item_id == id)
                .count(),
            label: kind_label(kind),
            kind,
            id,
            title,
        })
        .collect();
    format::render().view(
        &v,
        "admin/learning.html",
        LearningList {
            user_name: user.name,
            rows,
        },
    )
}

/// Lessons are part of a course that may be live on both sites, so changing
/// them takes the same rights as changing the course itself.
async fn may_write(
    ctx: &AppContext,
    user: &users::Model,
    kind: &str,
    item_id: i64,
) -> Result<Access> {
    let access = access(ctx, user).await?;
    let published_on = match kind {
        "course" => {
            courses::Model::find(&ctx.db, item_id)
                .await?
                .published_site_ids(&ctx.db)
                .await?
        }
        "diploma" => {
            diplomas::Model::find(&ctx.db, item_id)
                .await?
                .published_site_ids(&ctx.db)
                .await?
        }
        _ => return Err(Error::NotFound),
    };
    if access.can_edit(&published_on) {
        Ok(access)
    } else {
        Err(forbidden())
    }
}

#[derive(Debug, Serialize)]
struct LessonForm {
    id: i64,
    position: i64,
    title_ar: String,
    title_en: String,
    body_ar: String,
    body_en: String,
    video_url: String,
}

#[derive(Debug, Serialize)]
struct TaskRow {
    id: i64,
    title: String,
    is_quiz: bool,
    pass_mark: i64,
    body: String,
}

#[derive(Debug, Serialize)]
struct LearningPage {
    user_name: String,
    kind: String,
    item_id: i64,
    title: String,
    lessons: Vec<LessonForm>,
    tasks: Vec<TaskRow>,
    next_position: i64,
}

#[debug_handler]
async fn learning_show(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path((kind, item_id)): Path<(String, i64)>,
) -> Result<Response> {
    may_write(&ctx, &user, &kind, item_id).await?;
    let written: Vec<LessonForm> = lessons::Entity::find()
        .filter(lessons::Column::Kind.eq(kind.as_str()))
        .filter(lessons::Column::ItemId.eq(item_id))
        .order_by_asc(lessons::Column::Position)
        .order_by_asc(lessons::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|l| LessonForm {
            id: l.id,
            position: l.position,
            title_ar: l.title_ar,
            title_en: l.title_en,
            body_ar: l.body_ar,
            body_en: l.body_en,
            video_url: l.video_url,
        })
        .collect();
    let tasks = assessments::Entity::find()
        .filter(assessments::Column::Kind.eq(kind.as_str()))
        .filter(assessments::Column::ItemId.eq(item_id))
        .order_by_asc(assessments::Column::Id)
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|t| TaskRow {
            id: t.id,
            is_quiz: t.style == "quiz",
            title: t.title,
            pass_mark: t.pass_mark,
            body: t.body,
        })
        .collect();
    let next_position = written.iter().map(|l| l.position).max().unwrap_or(0) + 1;
    format::render().view(
        &v,
        "admin/lessons.html",
        LearningPage {
            user_name: user.name,
            title: learning::item_title(&ctx.db, &kind, item_id, "ar").await?,
            kind,
            item_id,
            lessons: written,
            tasks,
            next_position,
        },
    )
}

#[derive(Debug, Deserialize)]
struct LessonInput {
    #[serde(default)]
    position: i64,
    title_ar: String,
    #[serde(default)]
    title_en: String,
    #[serde(default)]
    body_ar: String,
    #[serde(default)]
    body_en: String,
    #[serde(default)]
    video_url: String,
}

fn check_lesson(input: &LessonInput) -> Result<()> {
    let video = input.video_url.trim();
    if input.title_ar.trim().is_empty() {
        Err(refused("عنوان الدرس بالعربية مطلوب"))
    } else if !video.is_empty() && !video.starts_with("https://") {
        Err(refused("رابط الفيديو يجب أن يبدأ بـ https://"))
    } else {
        Ok(())
    }
}

fn fill_lesson(row: &mut lessons::ActiveModel, input: LessonInput) {
    row.position = ActiveValue::set(input.position);
    row.title_ar = ActiveValue::set(input.title_ar.trim().to_string());
    row.title_en = ActiveValue::set(input.title_en.trim().to_string());
    row.body_ar = ActiveValue::set(input.body_ar.trim().to_string());
    row.body_en = ActiveValue::set(input.body_en.trim().to_string());
    row.video_url = ActiveValue::set(input.video_url.trim().to_string());
}

#[debug_handler]
async fn lesson_create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path((kind, item_id)): Path<(String, i64)>,
    Form(input): Form<LessonInput>,
) -> Result<Response> {
    may_write(&ctx, &user, &kind, item_id).await?;
    check_lesson(&input)?;
    let title = input.title_ar.trim().to_string();
    let mut row = <lessons::ActiveModel as sea_orm::ActiveModelTrait>::default();
    row.kind = ActiveValue::set(kind.clone());
    row.item_id = ActiveValue::set(item_id);
    fill_lesson(&mut row, input);
    row.insert(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "إضافة", "درس", &title).await?;
    format::redirect(&format!("/admin/learning/{kind}/{item_id}"))
}

async fn writable_lesson(ctx: &AppContext, user: &users::Model, id: i64) -> Result<lessons::Model> {
    let row = lessons::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    may_write(ctx, user, &row.kind, row.item_id).await?;
    Ok(row)
}

#[debug_handler]
async fn lesson_update(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(input): Form<LessonInput>,
) -> Result<Response> {
    let row = writable_lesson(&ctx, &user, id).await?;
    check_lesson(&input)?;
    let back = format!("/admin/learning/{}/{}", row.kind, row.item_id);
    let title = input.title_ar.trim().to_string();
    let mut row = row.into_active_model();
    fill_lesson(&mut row, input);
    row.update(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "تعديل", "درس", &title).await?;
    format::redirect(&back)
}

#[debug_handler]
async fn lesson_delete(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let row = writable_lesson(&ctx, &user, id).await?;
    let back = format!("/admin/learning/{}/{}", row.kind, row.item_id);
    let title = row.title_ar.clone();
    row.delete(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "حذف", "درس", &title).await?;
    format::redirect(&back)
}

#[derive(Debug, Deserialize)]
struct TaskInput {
    style: String,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    pass_mark: i64,
}

#[debug_handler]
async fn task_create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path((kind, item_id)): Path<(String, i64)>,
    Form(input): Form<TaskInput>,
) -> Result<Response> {
    may_write(&ctx, &user, &kind, item_id).await?;
    let title = input.title.trim().to_string();
    if title.is_empty() || input.body.trim().is_empty() {
        return Err(refused("العنوان والنص مطلوبان"));
    }
    if !(0..=100).contains(&input.pass_mark) {
        return Err(refused("درجة النجاح بين 0 و 100"));
    }
    match input.style.as_str() {
        "quiz" => {
            learning::parse_quiz(&input.body).map_err(|message| refused(&message))?;
        }
        "assignment" => {}
        _ => return Err(refused("نوع غير معروف")),
    }
    assessments::ActiveModel {
        kind: ActiveValue::set(kind.clone()),
        item_id: ActiveValue::set(item_id),
        style: ActiveValue::set(input.style),
        title: ActiveValue::set(title.clone()),
        body: ActiveValue::set(input.body.trim().to_string()),
        pass_mark: ActiveValue::set(input.pass_mark),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "إضافة", "اختبار", &title).await?;
    format::redirect(&format!("/admin/learning/{kind}/{item_id}"))
}

#[debug_handler]
async fn task_delete(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let task = assessments::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    may_write(&ctx, &user, &task.kind, task.item_id).await?;
    let answered = submissions::Entity::find()
        .filter(submissions::Column::AssessmentId.eq(task.id))
        .one(&ctx.db)
        .await
        .map_err(db_err)?;
    if answered.is_some() {
        return Err(refused("أجاب عليه طلاب، فلا يمكن حذفه"));
    }
    let back = format!("/admin/learning/{}/{}", task.kind, task.item_id);
    let title = task.title.clone();
    task.delete(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "حذف", "اختبار", &title).await?;
    format::redirect(&back)
}

// ---------------------------------------------------------------- instructors

#[derive(Debug, Serialize)]
struct TeachingRow {
    id: i64,
    name: String,
    title: String,
    site_name: String,
}

#[derive(Debug, Serialize)]
struct SiteChoice {
    id: i64,
    name: String,
}

#[derive(Debug, Serialize)]
struct TeachingAdmin {
    user_name: String,
    rows: Vec<TeachingRow>,
    choices: Vec<Choice>,
    sites: Vec<SiteChoice>,
}

#[debug_handler]
async fn teaching_list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let sites = admin_sites(&ctx, &user).await?;
    let found = teachings::Entity::find()
        .filter(teachings::Column::SiteId.is_in(sites.iter().map(|s| s.id)))
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let items = every_item(&ctx).await?;
    let accounts: HashMap<i64, String> = users::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|u| (u.id, u.name))
        .collect();
    let rows = found
        .into_iter()
        .map(|row| TeachingRow {
            id: row.id,
            name: accounts.get(&row.user_id).cloned().unwrap_or_default(),
            title: items
                .iter()
                .find(|(kind, id, _)| *kind == row.kind && *id == row.item_id)
                .map(|(_, _, title)| title.clone())
                .unwrap_or_default(),
            site_name: sites
                .iter()
                .find(|s| s.id == row.site_id)
                .map(|s| s.name_ar.clone())
                .unwrap_or_default(),
        })
        .collect();
    format::render().view(
        &v,
        "admin/teaching.html",
        TeachingAdmin {
            user_name: user.name,
            rows,
            choices: choices(&items),
            sites: sites
                .into_iter()
                .map(|s| SiteChoice {
                    id: s.id,
                    name: s.name_ar,
                })
                .collect(),
        },
    )
}

#[derive(Debug, Deserialize)]
struct AssignForm {
    email: String,
    item: String,
    site_id: i64,
}

#[debug_handler]
async fn teaching_create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Form(form): Form<AssignForm>,
) -> Result<Response> {
    let sites = admin_sites(&ctx, &user).await?;
    if !sites.iter().any(|s| s.id == form.site_id) {
        return Err(forbidden());
    }
    let (kind, item_id) = split_item(&form.item)?;
    let title = learning::item_title(&ctx.db, &kind, item_id, "ar").await?;
    let instructor =
        users::Model::find_by_email(&ctx.db, form.email.trim().to_lowercase().as_str())
            .await
            .map_err(|_| refused("لا يوجد حساب بهذا البريد. أنشئه أولاً"))?;
    let exists = teachings::Entity::find()
        .filter(teachings::Column::UserId.eq(instructor.id))
        .filter(teachings::Column::SiteId.eq(form.site_id))
        .filter(teachings::Column::Kind.eq(kind.as_str()))
        .filter(teachings::Column::ItemId.eq(item_id))
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .is_some();
    if !exists {
        teachings::ActiveModel {
            user_id: ActiveValue::set(instructor.id),
            site_id: ActiveValue::set(form.site_id),
            kind: ActiveValue::set(kind),
            item_id: ActiveValue::set(item_id),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .map_err(db_err)?;
        activity_logs::Model::record(&ctx.db, &user.name, "تعيين", "مدرب", &title).await?;
    }
    format::redirect("/admin/teaching")
}

#[debug_handler]
async fn teaching_delete(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let sites = admin_sites(&ctx, &user).await?;
    let row = teachings::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    if !sites.iter().any(|s| s.id == row.site_id) {
        return Err(forbidden());
    }
    row.delete(&ctx.db).await.map_err(db_err)?;
    activity_logs::Model::record(&ctx.db, &user.name, "إلغاء تعيين", "مدرب", "").await?;
    format::redirect("/admin/teaching")
}

#[derive(Debug, Serialize)]
struct MyClass {
    id: i64,
    title: String,
}

#[derive(Debug, Serialize)]
struct InstructorHome {
    user_name: String,
    classes: Vec<MyClass>,
}

#[debug_handler]
async fn instructor_home(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let mut classes = Vec::new();
    for row in teachings::Entity::find()
        .filter(teachings::Column::UserId.eq(user.id))
        .all(&ctx.db)
        .await
        .map_err(db_err)?
    {
        classes.push(MyClass {
            id: row.id,
            title: learning::item_title(&ctx.db, &row.kind, row.item_id, "ar").await?,
        });
    }
    format::render().view(
        &v,
        "instructor/home.html",
        InstructorHome {
            user_name: user.name,
            classes,
        },
    )
}

/// The assignment, only if it is this instructor's own.
async fn my_class(ctx: &AppContext, user: &users::Model, id: i64) -> Result<teachings::Model> {
    teachings::Entity::find_by_id(id)
        .filter(teachings::Column::UserId.eq(user.id))
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)
}

/// Enrolments the instructor teaches: this item, open, students of this site.
async fn class_members(
    ctx: &AppContext,
    class: &teachings::Model,
) -> Result<Vec<(enrollments::Model, String)>> {
    let here: HashMap<i64, i64> = students::Entity::find()
        .filter(students::Column::SiteId.eq(class.site_id))
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|s| (s.id, s.user_id))
        .collect();
    let names: HashMap<i64, String> = users::Entity::find()
        .filter(users::users::Column::Id.is_in(here.values().copied()))
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|u| (u.id, u.name))
        .collect();
    Ok(enrollments::Entity::find()
        .filter(enrollments::Column::Kind.eq(class.kind.as_str()))
        .filter(enrollments::Column::ItemId.eq(class.item_id))
        .filter(enrollments::Column::Status.is_in(["active", "completed"]))
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .filter_map(|row| {
            let user_id = here.get(&row.student_id)?;
            let name = names.get(user_id)?.clone();
            Some((row, name))
        })
        .collect())
}

#[derive(Debug, Serialize)]
struct Member {
    enrollment_id: i64,
    name: String,
    present: bool,
    attendance: Option<usize>,
}

#[derive(Debug, Serialize)]
struct Waiting {
    id: i64,
    name: String,
    task: String,
    answer: String,
}

#[derive(Debug, Serialize)]
struct ClassPage {
    user_name: String,
    id: i64,
    title: String,
    day: String,
    members: Vec<Member>,
    waiting: Vec<Waiting>,
}

#[derive(Debug, Deserialize)]
struct DayQuery {
    day: Option<String>,
}

fn valid_day(day: &str) -> bool {
    chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok() && day <= today().as_str()
}

#[debug_handler]
async fn instructor_class(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
    Query(query): Query<DayQuery>,
) -> Result<Response> {
    let class = my_class(&ctx, &user, id).await?;
    let day = query.day.filter(|d| valid_day(d)).unwrap_or_else(today);
    let members = class_members(&ctx, &class).await?;
    let ids: Vec<i64> = members.iter().map(|(row, _)| row.id).collect();
    let days = attendances::Entity::find()
        .filter(attendances::Column::EnrollmentId.is_in(ids.clone()))
        .all(&ctx.db)
        .await
        .map_err(db_err)?;
    let tasks: HashMap<i64, String> = assessments::Entity::find()
        .filter(assessments::Column::Kind.eq(class.kind.as_str()))
        .filter(assessments::Column::ItemId.eq(class.item_id))
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|t| (t.id, t.title))
        .collect();
    let waiting = submissions::Entity::find()
        .filter(submissions::Column::EnrollmentId.is_in(ids))
        .filter(submissions::Column::Score.is_null())
        .all(&ctx.db)
        .await
        .map_err(db_err)?
        .into_iter()
        .map(|sent| Waiting {
            id: sent.id,
            name: members
                .iter()
                .find(|(row, _)| row.id == sent.enrollment_id)
                .map(|(_, name)| name.clone())
                .unwrap_or_default(),
            task: tasks.get(&sent.assessment_id).cloned().unwrap_or_default(),
            answer: sent.answers,
        })
        .collect();
    let members = members
        .into_iter()
        .map(|(row, name)| {
            let own: Vec<_> = days.iter().filter(|d| d.enrollment_id == row.id).collect();
            Member {
                enrollment_id: row.id,
                name,
                present: own.iter().any(|d| d.day == day && d.present),
                attendance: learning::attendance_percent(
                    own.iter().filter(|d| d.present).count(),
                    own.len(),
                ),
            }
        })
        .collect();
    format::render().view(
        &v,
        "instructor/class.html",
        ClassPage {
            user_name: user.name,
            id,
            title: learning::item_title(&ctx.db, &class.kind, class.item_id, "ar").await?,
            day,
            members,
            waiting,
        },
    )
}

#[debug_handler]
async fn attendance_save(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response> {
    let class = my_class(&ctx, &user, id).await?;
    let day = form.get("day").cloned().unwrap_or_default();
    if !valid_day(&day) {
        return Err(refused("تاريخ غير صحيح"));
    }
    for (row, _) in class_members(&ctx, &class).await? {
        let present = form.contains_key(&format!("present_{}", row.id));
        let existing = attendances::Entity::find()
            .filter(attendances::Column::EnrollmentId.eq(row.id))
            .filter(attendances::Column::Day.eq(day.as_str()))
            .one(&ctx.db)
            .await
            .map_err(db_err)?;
        if let Some(existing) = existing {
            let mut existing = existing.into_active_model();
            existing.present = ActiveValue::set(present);
            existing.update(&ctx.db).await.map_err(db_err)?;
        } else {
            attendances::ActiveModel {
                enrollment_id: ActiveValue::set(row.id),
                day: ActiveValue::set(day.clone()),
                present: ActiveValue::set(present),
                ..Default::default()
            }
            .insert(&ctx.db)
            .await
            .map_err(db_err)?;
        }
    }
    format::redirect(&format!("/instructor/{id}?day={day}"))
}

#[derive(Debug, Deserialize)]
struct ScoreForm {
    score: i64,
    #[serde(default)]
    feedback: String,
}

#[debug_handler]
async fn score(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path((id, submission_id)): Path<(i64, i64)>,
    Form(form): Form<ScoreForm>,
) -> Result<Response> {
    let class = my_class(&ctx, &user, id).await?;
    let sent = submissions::Entity::find_by_id(submission_id)
        .one(&ctx.db)
        .await
        .map_err(db_err)?
        .ok_or(Error::NotFound)?;
    // Only work from this instructor's own students.
    if !class_members(&ctx, &class)
        .await?
        .iter()
        .any(|(row, _)| row.id == sent.enrollment_id)
    {
        return Err(forbidden());
    }
    if !(0..=100).contains(&form.score) {
        return Err(refused("الدرجة بين 0 و 100"));
    }
    let mut sent = sent.into_active_model();
    sent.score = ActiveValue::set(Some(form.score));
    sent.feedback = ActiveValue::set(form.feedback.trim().chars().take(2000).collect());
    sent.update(&ctx.db).await.map_err(db_err)?;
    format::redirect(&format!("/instructor/{id}"))
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/admin/students", get(student_list))
        .add("/admin/students/{id}", get(student_show))
        .add("/admin/students/{id}/enroll", post(student_enroll))
        .add("/admin/enrollments/{id}", post(enrollment_update))
        .add("/admin/enrollments/{id}/invoice", post(invoice_create))
        .add(
            "/admin/enrollments/{id}/certificate",
            post(certificate_issue),
        )
        .add("/admin/invoices/{id}", post(invoice_update))
        .add("/admin/certificates/{id}/revoke", post(certificate_revoke))
        .add("/admin/learning", get(learning_list))
        .add("/admin/learning/{kind}/{item_id}", get(learning_show))
        .add(
            "/admin/learning/{kind}/{item_id}/lessons",
            post(lesson_create),
        )
        .add("/admin/learning/{kind}/{item_id}/tasks", post(task_create))
        .add("/admin/lessons/{id}", post(lesson_update))
        .add("/admin/lessons/{id}/delete", post(lesson_delete))
        .add("/admin/tasks/{id}/delete", post(task_delete))
        .add("/admin/teaching", get(teaching_list))
        .add("/admin/teaching", post(teaching_create))
        .add("/admin/teaching/{id}/delete", post(teaching_delete))
        .add("/instructor", get(instructor_home))
        .add("/instructor/{id}", get(instructor_class))
        .add("/instructor/{id}/attendance", post(attendance_save))
        .add("/instructor/{id}/grade/{submission_id}", post(score))
}
