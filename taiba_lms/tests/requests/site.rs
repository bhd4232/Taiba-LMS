//! Diplomas, the application form, the institute pages, lists and images.

use axum::http::{header, StatusCode};
use loco_rs::testing::prelude::*;
use serial_test::serial;
use taiba_lms::{
    app::App,
    models::{applications, courses, diplomas, images, trash_items, users},
};

use super::cms::{sign_in_as, world};

const ONE: &str = "one.localhost";
const TWO: &str = "two.localhost";

#[tokio::test]
#[serial]
async fn a_diploma_is_public_only_where_published_and_deleting_it_is_reversible() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.admin).await;
        request
            .post("/admin/diplomas")
            .form(&[
                ("title_ar", "دبلوم الاختبار"),
                ("title_en", "Test Diploma"),
                ("overview_ar", "نبذة <script>alert(1)</script>"),
                ("semester_title_ar", "الفصل الأول"),
                ("semester_subjects_ar", "مقدمة\nتطبيقات"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let (diploma, ..) = diplomas::Model::overview(&ctx.db).await.unwrap().remove(0);
        request
            .post(&format!("/admin/diplomas/{}/publish", diploma.id))
            .form(&[
                ("site_id", world.main.id.to_string().as_str()),
                ("published", "true"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        request.get("/admin/diplomas").await.assert_status_ok();
        request
            .get(&format!("/admin/diplomas/{}/edit", diploma.id))
            .await
            .assert_status_ok();

        let detail = request
            .get("/en/diplomas/test-diploma")
            .add_header(header::HOST, ONE)
            .await;
        detail.assert_status_ok();
        for (host, visible) in [(ONE, true), (TWO, false)] {
            let list = request
                .get("/diplomas")
                .add_header(header::HOST, host)
                .await;
            list.assert_status_ok();
            assert_eq!(list.text().contains("دبلوم الاختبار"), visible, "{host}");
        }

        request
            .post(&format!("/admin/diplomas/{}/delete", diploma.id))
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let trashed = trash_items::Model::all(&ctx.db).await.unwrap();
        assert_eq!(trashed.len(), 1);
        trashed
            .into_iter()
            .next()
            .unwrap()
            .restore(&ctx.db)
            .await
            .unwrap();
        assert_eq!(diplomas::Model::overview(&ctx.db).await.unwrap().len(), 1);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn an_application_is_stored_and_only_an_admin_reads_it() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        let send = |form: &'static [(&'static str, &'static str)]| {
            request
                .post("/apply")
                .add_header(header::HOST, ONE)
                .form(form)
        };
        send(&[("name", "متقدم تجريبي"), ("phone", "0500000000")])
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        send(&[
            ("name", "متقدم تجريبي"),
            ("phone", "0500000000"),
            ("consent", "on"),
        ])
        .await
        .assert_status(StatusCode::SEE_OTHER);
        // What a form-filling robot sends is not stored.
        send(&[
            ("name", "robot"),
            ("phone", "0500000000"),
            ("consent", "on"),
            ("website", "http://spam.example"),
        ])
        .await
        .assert_status(StatusCode::SEE_OTHER);
        let stored = applications::Model::on_sites(&ctx.db, &[world.main.id], None)
            .await
            .unwrap();
        assert_eq!(stored.len(), 1);

        sign_in_as(&mut request, &ctx, &world.editor).await;
        request
            .get("/admin/applications")
            .await
            .assert_status(StatusCode::FORBIDDEN);
        sign_in_as(&mut request, &ctx, &world.admin).await;
        let list = request.get("/admin/applications").await;
        list.assert_status_ok();
        assert!(list.text().contains("متقدم تجريبي"));
        let csv = request.get("/admin/applications/export").await;
        csv.assert_status_ok();
        assert!(csv.text().contains("متقدم تجريبي"));
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_page_joins_the_menu_once_it_has_content() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        let home = |host: &'static str| request.get("/").add_header(header::HOST, host);
        let first = home(ONE).await;
        first.assert_status_ok();
        assert!(!first.text().contains(r#"href="/about""#));

        sign_in_as(&mut request, &ctx, &world.admin).await;
        request
            .post("/admin/pages/about?site=main")
            .form(&[("f.body.ar", "نص من نحن <b>x</b>")])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        request
            .post("/admin/lists/faq?site=main")
            .form(&[
                ("f.title.ar", "سؤال تجريبي؟"),
                ("f.text.ar", "جواب"),
                ("published", "on"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        request
            .get("/admin/lists/faq?site=main")
            .await
            .assert_status_ok();
        request
            .get("/admin/lists/faq/new?site=main")
            .await
            .assert_status_ok();
        request.clear_cookies();

        for (host, linked) in [(ONE, true), (TWO, false)] {
            let page = request.get("/").add_header(header::HOST, host).await.text();
            assert_eq!(page.contains(r#"href="/about""#), linked, "{host}");
            assert_eq!(page.contains(r#"href="/faq""#), linked, "{host}");
        }
        let about = request.get("/about").add_header(header::HOST, ONE).await;
        about.assert_status_ok();
        assert!(!about.text().contains("<b>x</b>"), "page text is escaped");
        let faq = request.get("/faq").add_header(header::HOST, ONE).await;
        assert!(faq.text().contains("سؤال تجريبي؟"));

        for path in ["/fields", "/contact", "/en", "/en/about", "/apply"] {
            request
                .get(path)
                .add_header(header::HOST, ONE)
                .await
                .assert_status_ok();
        }
        request
            .get("/no-such-page")
            .add_header(header::HOST, ONE)
            .await
            .assert_status_not_found();
    })
    .await;
}

#[tokio::test]
#[serial]
async fn only_real_pictures_can_be_uploaded() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.editor).await;
        let upload = |content: &[u8]| {
            let mut body = b"--XX\r\nContent-Disposition: form-data; name=\"file\"; \
                             filename=\"a.png\"\r\n\r\n"
                .to_vec();
            body.extend_from_slice(content);
            body.extend_from_slice(b"\r\n--XX--\r\n");
            request
                .post("/admin/images")
                .bytes(body.into())
                .content_type("multipart/form-data; boundary=XX")
        };
        upload(b"<svg onload=alert(1)>")
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        upload(b"\x89PNG\r\n\x1a\n-test-")
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let image = images::Model::all(&ctx.db).await.unwrap().remove(0);

        request.get("/admin/images").await.assert_status_ok();
        // Editors do not delete.
        request
            .post(&format!("/admin/images/{}/delete", image.id))
            .await
            .assert_status(StatusCode::FORBIDDEN);
        request.clear_cookies();
        let served = request.get(&image.url()).await;
        served.assert_status_ok();
        assert_eq!(served.header(header::CONTENT_TYPE), "image/png");
    })
    .await;
}

#[tokio::test]
#[serial]
async fn an_admin_manages_staff_and_brings_back_what_was_deleted() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        let main = format!("role_{}", world.main.id);

        sign_in_as(&mut request, &ctx, &world.editor).await;
        for path in ["/admin/users", "/admin/activity", "/admin/trash"] {
            request.get(path).await.assert_status(StatusCode::FORBIDDEN);
        }
        request.get("/admin").await.assert_status_ok();

        sign_in_as(&mut request, &ctx, &world.admin).await;
        request.get("/admin/users/new").await.assert_status_ok();
        let form = |password: &'static str| {
            request.post("/admin/users").form(&[
                ("name", "موظف تجريبي"),
                ("email", "staff@test.localhost"),
                ("password", password),
                (main.as_str(), "editor"),
            ])
        };
        form("short")
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        form("long-enough-password")
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let staff = users::Model::find_by_email(&ctx.db, "staff@test.localhost")
            .await
            .unwrap();
        request
            .get(&format!("/admin/users/{}", staff.id))
            .await
            .assert_status_ok();
        request.get("/admin/users").await.assert_status_ok();

        request
            .post("/admin/courses")
            .form(&[
                ("field_id", world.field_id.as_str()),
                ("title_ar", "دورة تحذف"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let id = courses::Model::overview(&ctx.db)
            .await
            .unwrap()
            .remove(0)
            .course
            .id;
        request
            .post(&format!("/admin/courses/{id}/delete"))
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let trash = request.get("/admin/trash").await;
        assert!(trash.text().contains("دورة تحذف"));
        let item = trash_items::Model::all(&ctx.db).await.unwrap().remove(0);
        request
            .post(&format!("/admin/trash/{}/restore", item.id))
            .await
            .assert_status(StatusCode::SEE_OTHER);
        assert_eq!(courses::Model::overview(&ctx.db).await.unwrap().len(), 1);
        assert!(trash_items::Model::all(&ctx.db).await.unwrap().is_empty());

        let log = request.get("/admin/activity").await;
        log.assert_status_ok();
        assert!(log.text().contains("دورة تحذف"));
        let home = request.get("/admin").await;
        home.assert_status_ok();
        assert!(home.text().contains("آخر التغييرات"));
    })
    .await;
}
