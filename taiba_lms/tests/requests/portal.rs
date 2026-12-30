//! The student area: what a student, an instructor and a second student can and
//! cannot reach, and the way from registration to a verified certificate.

use axum::http::{header, StatusCode};
use loco_rs::testing::prelude::*;
use sea_orm::EntityTrait;
use serial_test::serial;
use taiba_lms::{
    app::App,
    models::{
        _entities::{certificates, enrollments, invoices, students, submissions, teachings},
        courses,
        site_users::{self, Role},
        users::{self, RegisterParams},
    },
};

use super::cms::{sign_in_as, world, PASSWORD};

const ONE: &str = "one.localhost";

async fn register(request: &mut loco_rs::TestServer, email: &str) {
    request.clear_cookies();
    let response = request
        .post("/register")
        .form(&[
            ("name", "طالب الاختبار"),
            ("phone", "0500000000"),
            ("email", email),
            ("password", PASSWORD),
            ("consent", "on"),
        ])
        .add_header(header::HOST, ONE)
        .save_cookies()
        .await;
    response.assert_status(StatusCode::SEE_OTHER);
}

async fn sign_in_form(request: &mut loco_rs::TestServer, email: &str, at: &str) -> String {
    request.clear_cookies();
    let response = request
        .post(at)
        .form(&[("email", email), ("password", PASSWORD)])
        .add_header(header::HOST, ONE)
        .save_cookies()
        .await;
    response.assert_status(StatusCode::SEE_OTHER);
    response
        .header(header::LOCATION)
        .to_str()
        .unwrap()
        .to_string()
}

async fn page(request: &loco_rs::TestServer, path: &str) -> (StatusCode, String) {
    let response = request.get(path).add_header(header::HOST, ONE).await;
    (response.status_code(), response.text())
}

async fn send(request: &loco_rs::TestServer, path: &str, form: &[(&str, &str)]) -> StatusCode {
    request
        .post(path)
        .form(&form)
        .add_header(header::HOST, ONE)
        .await
        .status_code()
}

#[tokio::test]
#[serial]
async fn from_registration_to_a_certificate_that_can_be_verified() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;

        // A published course with a lesson, a quiz and an assignment.
        sign_in_as(&mut request, &ctx, &world.admin).await;
        send(
            &request,
            "/admin/courses",
            &[
                ("field_id", world.field_id.as_str()),
                ("title_ar", "دورة البوابة"),
                ("title_en", "Portal Course"),
            ],
        )
        .await;
        let course = courses::Model::overview(&ctx.db)
            .await
            .unwrap()
            .remove(0)
            .course
            .id;
        let main = world.main.id.to_string();
        send(
            &request,
            &format!("/admin/courses/{course}/publish"),
            &[("site_id", main.as_str()), ("published", "true")],
        )
        .await;
        let learning = format!("/admin/learning/course/{course}");
        for (path, form) in [
            (
                format!("{learning}/lessons"),
                vec![
                    ("position", "1"),
                    ("title_ar", "الدرس الأول"),
                    ("body_ar", "نص <script>alert(1)</script>"),
                    ("video_url", "https://youtu.be/abc123"),
                ],
            ),
            (
                format!("{learning}/tasks"),
                vec![
                    ("style", "quiz"),
                    ("title", "اختبار قصير"),
                    ("body", "كم واحد زائد واحد؟\n- ثلاثة\n* اثنان"),
                    ("pass_mark", "60"),
                ],
            ),
            (
                format!("{learning}/tasks"),
                vec![
                    ("style", "assignment"),
                    ("title", "واجب"),
                    ("body", "اكتب فقرة"),
                    ("pass_mark", "60"),
                ],
            ),
        ] {
            assert_eq!(
                send(&request, &path, &form).await,
                StatusCode::SEE_OTHER,
                "{path}"
            );
        }
        for path in ["/admin/learning", learning.as_str()] {
            assert_eq!(page(&request, path).await.0, StatusCode::OK, "{path}");
        }

        register(&mut request, "student@test.localhost").await;
        let (status, account) = page(&request, "/account").await;
        assert_eq!(status, StatusCode::OK);
        assert!(account.contains("دورة البوابة"));
        let item = format!("course:{course}");
        assert_eq!(
            send(&request, "/account/enroll", &[("item", item.as_str())]).await,
            StatusCode::SEE_OTHER
        );
        let joined = enrollments::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(joined.status, "pending");
        let room = format!("/learn/{}", joined.id);
        // Closed until the institute activates it.
        assert_eq!(page(&request, &room).await.0, StatusCode::NOT_FOUND);

        // A student has no business on any staff page.
        for path in [
            "/admin",
            "/admin/courses",
            "/admin/courses/new",
            "/admin/diplomas",
            "/admin/applications",
            "/admin/fields",
            "/admin/images",
            "/admin/pages",
            "/admin/users",
            "/admin/activity",
            "/admin/trash",
            "/admin/students",
            "/admin/students/1",
            "/admin/learning",
            learning.as_str(),
            "/admin/teaching",
        ] {
            assert_eq!(
                page(&request, path).await.0,
                StatusCode::FORBIDDEN,
                "{path}"
            );
        }
        let activate = format!("/admin/enrollments/{}", joined.id);
        assert_eq!(
            send(&request, &activate, &[("status", "active")]).await,
            StatusCode::FORBIDDEN
        );

        sign_in_as(&mut request, &ctx, &world.admin).await;
        let student = students::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap();
        for path in [
            "/admin/students".to_string(),
            format!("/admin/students/{}", student.id),
        ] {
            assert_eq!(page(&request, &path).await.0, StatusCode::OK, "{path}");
        }
        assert_eq!(
            send(&request, &activate, &[("status", "active")]).await,
            StatusCode::SEE_OTHER
        );
        let bill = format!("{activate}/invoice");
        send(
            &request,
            &bill,
            &[("amount", "1000"), ("vat_percent", "15")],
        )
        .await;
        let invoice = invoices::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap();
        let pay = format!("/admin/invoices/{}", invoice.id);
        assert_eq!(
            send(&request, &pay, &[("method", "نقداً")]).await,
            StatusCode::SEE_OTHER
        );
        // A paid invoice is a record.
        assert_eq!(
            send(&request, &pay, &[("method", "")]).await,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        // No certificate before the course is completed.
        let issue = format!("{activate}/certificate");
        assert_eq!(
            send(&request, &issue, &[]).await,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        // The student works through the course.
        sign_in_form(&mut request, "student@test.localhost", "/login").await;
        let (status, listed) = page(&request, &room).await;
        assert_eq!(status, StatusCode::OK);
        assert!(listed.contains("الدرس الأول"));
        let lesson_id = listed
            .split("/lessons/")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap()
            .to_string();
        let lesson = format!("{room}/lessons/{lesson_id}");
        let (status, text) = page(&request, &lesson).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("youtube-nocookie.com/embed/abc123"));
        assert!(!text.contains("<script>alert(1)"));
        assert_eq!(send(&request, &lesson, &[]).await, StatusCode::SEE_OTHER);

        let quiz = listed
            .split("/tasks/")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap()
            .to_string();
        let homework = listed
            .split("/tasks/")
            .nth(2)
            .and_then(|rest| rest.split('"').next())
            .unwrap()
            .to_string();
        let quiz = format!("{room}/tasks/{quiz}");
        let homework = format!("{room}/tasks/{homework}");
        assert_eq!(page(&request, &quiz).await.0, StatusCode::OK);
        assert_eq!(
            send(&request, &quiz, &[("q0", "1")]).await,
            StatusCode::SEE_OTHER
        );
        assert!(page(&request, &quiz).await.1.contains("100%"));
        assert_eq!(
            send(&request, &homework, &[("answer", "هذه إجابتي")]).await,
            StatusCode::SEE_OTHER
        );
        assert_eq!(page(&request, &homework).await.0, StatusCode::OK);

        // Another student cannot open or change the first one's course.
        register(&mut request, "other@test.localhost").await;
        for path in [&room, &lesson, &quiz] {
            assert_eq!(
                page(&request, path).await.0,
                StatusCode::NOT_FOUND,
                "{path}"
            );
        }
        assert_eq!(send(&request, &lesson, &[]).await, StatusCode::NOT_FOUND);

        // An instructor is an account without a role, assigned to the course.
        sign_in_as(&mut request, &ctx, &world.admin).await;
        assert_eq!(
            send(
                &request,
                "/admin/users",
                &[
                    ("name", "مدرب تجريبي"),
                    ("email", "teacher@test.localhost"),
                    ("password", PASSWORD),
                ],
            )
            .await,
            StatusCode::SEE_OTHER
        );
        assert_eq!(
            send(
                &request,
                "/admin/teaching",
                &[
                    ("email", "teacher@test.localhost"),
                    ("item", item.as_str()),
                    ("site_id", main.as_str()),
                ],
            )
            .await,
            StatusCode::SEE_OTHER
        );
        assert_eq!(page(&request, "/admin/teaching").await.0, StatusCode::OK);
        let class = teachings::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap();
        // Not another instructor's page, even for an admin.
        let classroom = format!("/instructor/{}", class.id);
        assert_eq!(page(&request, &classroom).await.0, StatusCode::NOT_FOUND);

        let landed = sign_in_form(&mut request, "teacher@test.localhost", "/admin/login").await;
        assert_eq!(landed, "/instructor");
        assert_eq!(page(&request, "/admin").await.0, StatusCode::FORBIDDEN);
        assert_eq!(
            page(&request, "/admin/students").await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(page(&request, "/instructor").await.0, StatusCode::OK);
        let (status, text) = page(&request, &classroom).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("هذه إجابتي"));
        let present = format!("present_{}", joined.id);
        assert_eq!(
            send(
                &request,
                &format!("{classroom}/attendance"),
                &[("day", "2026-01-05"), (present.as_str(), "on")],
            )
            .await,
            StatusCode::SEE_OTHER
        );
        let waiting = submissions::Entity::find()
            .all(&ctx.db)
            .await
            .unwrap()
            .into_iter()
            .find(|sent| sent.score.is_none())
            .unwrap();
        assert_eq!(
            send(
                &request,
                &format!("{classroom}/grade/{}", waiting.id),
                &[("score", "80"), ("feedback", "جيد")],
            )
            .await,
            StatusCode::SEE_OTHER
        );

        // Completion, certificate, verification.
        sign_in_as(&mut request, &ctx, &world.admin).await;
        send(
            &request,
            &activate,
            &[("status", "completed"), ("grade", "ممتاز")],
        )
        .await;
        assert_eq!(send(&request, &issue, &[]).await, StatusCode::SEE_OTHER);
        let paper = certificates::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap();
        request.clear_cookies();
        let checked = format!("/verify?code={}", paper.code.to_lowercase());
        let (status, text) = page(&request, &checked).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("طالب الاختبار"));
        let certificate = format!("/certificate/{}", paper.code);
        assert_eq!(page(&request, &certificate).await.0, StatusCode::OK);

        sign_in_form(&mut request, "student@test.localhost", "/login").await;
        let (status, text) = page(&request, "/account/transcript").await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains(&paper.code));
        assert!(text.contains("ممتاز"));
        let (_, account) = page(&request, "/account").await;
        assert!(account.contains("INV-000001"));
        assert!(account.contains("1150.00"));

        sign_in_as(&mut request, &ctx, &world.admin).await;
        send(
            &request,
            &format!("/admin/certificates/{}/revoke", paper.id),
            &[],
        )
        .await;
        assert_eq!(page(&request, &certificate).await.0, StatusCode::NOT_FOUND);
        assert!(page(&request, &checked).await.1.contains("ملغاة"));
    })
    .await;
}

#[tokio::test]
#[serial]
async fn only_the_admin_of_a_students_site_reaches_the_student() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        register(&mut request, "student@test.localhost").await;
        let student = students::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap();

        let other = users::Model::create_with_password(
            &ctx.db,
            &RegisterParams {
                email: "second@test.localhost".to_string(),
                password: PASSWORD.to_string(),
                name: "Second admin".to_string(),
            },
        )
        .await
        .unwrap();
        site_users::Model::grant(&ctx.db, other.id, world.second.id, Role::Admin)
            .await
            .unwrap();

        sign_in_as(&mut request, &ctx, &other).await;
        let shown = format!("/admin/students/{}", student.id);
        assert_eq!(page(&request, &shown).await.0, StatusCode::FORBIDDEN);
        let account = format!("/admin/users/{}", student.user_id);
        assert_eq!(
            send(
                &request,
                &account,
                &[("name", "x y"), ("password", "a-new-long-password")],
            )
            .await,
            StatusCode::FORBIDDEN
        );

        sign_in_as(&mut request, &ctx, &world.editor).await;
        assert_eq!(page(&request, &shown).await.0, StatusCode::FORBIDDEN);

        // Students are not listed among the staff.
        sign_in_as(&mut request, &ctx, &world.admin).await;
        let (status, staff) = page(&request, "/admin/users").await;
        assert_eq!(status, StatusCode::OK);
        assert!(!staff.contains("student@test.localhost"));
    })
    .await;
}

#[tokio::test]
#[serial]
async fn search_engines_get_a_map_and_old_addresses_move_on() {
    request::<App, _, _>(|request, ctx| async move {
        world(&ctx).await;
        let (status, map) = page(&request, "/sitemap.xml").await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            map.contains("<loc>https://one.localhost/courses</loc>") || map.contains("/courses")
        );
        let (status, robots) = page(&request, "/robots.txt").await;
        assert_eq!(status, StatusCode::OK);
        assert!(robots.contains("Disallow: /admin"));
        let moved = request
            .get("/offline-course/no-such-course/")
            .add_header(header::HOST, ONE)
            .await;
        moved.assert_status(StatusCode::MOVED_PERMANENTLY);
        assert_eq!(
            moved.header(header::LOCATION).to_str().unwrap(),
            "/offline-course/no-such-course"
        );
        let landed = request
            .get("/offline-course/no-such-course")
            .add_header(header::HOST, ONE)
            .await;
        assert_eq!(
            landed.header(header::LOCATION).to_str().unwrap(),
            "/courses"
        );
    })
    .await;
}
