//! The four things the prototype has to prove: roles checked on the server,
//! two sites from one panel, the course form, and the locked public page.

use axum::http::{header, StatusCode};
use loco_rs::{app::AppContext, testing::prelude::*};
use serial_test::serial;
use taiba_lms::{
    app::App,
    models::{
        courses,
        site_users::{self, Role},
        sites, training_fields,
        users::{self, RegisterParams},
    },
};

pub(super) const PASSWORD: &str = "test-password-123";

pub(super) struct World {
    pub(super) main: sites::Model,
    pub(super) second: sites::Model,
    pub(super) field_id: String,
    pub(super) admin: users::Model,
    pub(super) editor: users::Model,
}

async fn user(ctx: &AppContext, email: &str) -> users::Model {
    users::Model::create_with_password(
        &ctx.db,
        &RegisterParams {
            email: email.to_string(),
            password: PASSWORD.to_string(),
            name: "Staff".to_string(),
        },
    )
    .await
    .unwrap()
}

/// Two sites; an admin of both and an editor of the first only.
pub(super) async fn world(ctx: &AppContext) -> World {
    let main = sites::Model::ensure(&ctx.db, "main", "الأول", "First", "one.localhost", "taiba")
        .await
        .unwrap();
    let second = sites::Model::ensure(
        &ctx.db,
        "second",
        "الثاني",
        "Second",
        "two.localhost",
        "second",
    )
    .await
    .unwrap();
    let field = training_fields::Model::ensure(&ctx.db, "eng", "هندسة", "Engineering", 0)
        .await
        .unwrap();
    let admin = user(ctx, "admin@test.localhost").await;
    let editor = user(ctx, "editor@test.localhost").await;
    for (who, site, role) in [
        (&admin, &main, Role::Admin),
        (&admin, &second, Role::Admin),
        (&editor, &main, Role::Editor),
    ] {
        site_users::Model::grant(&ctx.db, who.id, site.id, role)
            .await
            .unwrap();
    }
    World {
        main,
        second,
        field_id: field.id.to_string(),
        admin,
        editor,
    }
}

pub(super) async fn sign_in_as(
    request: &mut loco_rs::TestServer,
    ctx: &AppContext,
    user: &users::Model,
) {
    request.clear_cookies();
    sign_in(request, ctx, user.pid.to_string()).await.unwrap();
}

/// Creates a course through the form and returns it.
async fn create_course(
    request: &loco_rs::TestServer,
    ctx: &AppContext,
    world: &World,
) -> courses::Model {
    let response = request
        .post("/admin/courses")
        .form(&[
            ("field_id", world.field_id.as_str()),
            ("title_ar", "إدارة المشاريع"),
            ("title_en", "Project Management"),
            ("duration_hours", "16"),
            ("duration_days", ""),
            ("mode_online", "on"),
            ("objectives_ar", "هدف أول\nهدف ثان"),
            ("module_title_ar", "المحور ب"),
            ("module_description_ar", "<script>alert(1)</script>"),
            ("module_title_en", "Module B"),
            ("module_description_en", ""),
            ("module_title_ar", "المحور أ"),
            ("module_description_ar", ""),
            ("module_title_en", ""),
            ("module_description_en", ""),
        ])
        .await;
    response.assert_status(StatusCode::SEE_OTHER);
    let newest = courses::Model::overview(&ctx.db).await.unwrap().remove(0);
    newest.course
}

#[tokio::test]
#[serial]
async fn signed_out_visitor_is_sent_to_the_login_page() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request
            .get("/admin")
            .add_header(header::ACCEPT, "text/html")
            .await;
        response.assert_status(StatusCode::SEE_OTHER);
        let location = response.header(header::LOCATION);
        assert!(location.to_str().unwrap().starts_with("/admin/login"));

        // Nor can a change be made without signing in.
        let response = request.post("/admin/courses/1/delete").await;
        assert_ne!(response.status_code(), StatusCode::OK);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn password_sign_in_opens_the_panel() {
    request::<App, _, _>(|request, ctx| async move {
        world(&ctx).await;

        let wrong = request
            .post("/admin/login")
            .form(&[("email", "admin@test.localhost"), ("password", "nope")])
            .await;
        wrong.assert_status(StatusCode::UNAUTHORIZED);

        let right = request
            .post("/admin/login")
            .form(&[("email", "admin@test.localhost"), ("password", PASSWORD)])
            .save_cookies()
            .await;
        right.assert_status(StatusCode::SEE_OTHER);
        request.get("/admin").await.assert_status_ok();
    })
    .await;
}

#[tokio::test]
#[serial]
async fn there_is_no_public_sign_up() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request
            .post("/api/auth/register")
            .json(&serde_json::json!({"name": "x", "email": "x@y.zz", "password": "123456789012"}))
            .await;
        response.assert_status(StatusCode::NOT_FOUND);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn form_keeps_module_order_and_both_languages() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.editor).await;
        let course = create_course(&request, &ctx, &world).await;

        let draft = course.draft(&ctx.db).await.unwrap();
        let titles: Vec<_> = draft.modules.iter().map(|m| m.title_ar.as_str()).collect();
        assert_eq!(titles, ["المحور ب", "المحور أ"]);
        assert_eq!(draft.modules[0].title_en, "Module B");
        assert_eq!(draft.title_en, "Project Management");
        assert_eq!(draft.duration_hours, "16");
        assert_eq!(draft.duration_days, "");
        assert!(draft.mode_online && !draft.mode_onsite);

        // Saving again with the cards swapped and one removed.
        let response = request
            .post(&format!("/admin/courses/{}", course.id))
            .form(&[
                ("field_id", world.field_id.as_str()),
                ("title_ar", "إدارة المشاريع"),
                ("module_title_ar", "المحور أ"),
                ("module_description_ar", ""),
                ("module_title_en", ""),
                ("module_description_en", ""),
            ])
            .await;
        response.assert_status(StatusCode::SEE_OTHER);
        let draft = course.draft(&ctx.db).await.unwrap();
        assert_eq!(draft.modules.len(), 1);
        assert_eq!(draft.modules[0].title_ar, "المحور أ");
        assert_eq!(draft.title_en, "", "an emptied language is removed");

        request.get("/admin").await.assert_status_ok();
        request.get("/admin/courses/new").await.assert_status_ok();
        request
            .get(&format!("/admin/courses/{}/edit", course.id))
            .await
            .assert_status_ok();
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_rejected_form_is_shown_again_and_nothing_is_saved() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.editor).await;

        let response = request
            .post("/admin/courses")
            .form(&[
                ("field_id", world.field_id.as_str()),
                ("title_ar", "دورة"),
                ("source_url", "javascript:alert(1)"),
            ])
            .await;
        response.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        assert!(courses::Model::overview(&ctx.db).await.unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
#[serial]
async fn roles_are_enforced_on_the_server() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.editor).await;
        let course = create_course(&request, &ctx, &world).await;
        let publish = format!("/admin/courses/{}/publish", course.id);
        let delete = format!("/admin/courses/{}/delete", course.id);
        let edit = format!("/admin/courses/{}/edit", course.id);
        let main = world.main.id.to_string();
        let second = world.second.id.to_string();

        // The editor posts directly, without any button.
        request
            .post(&publish)
            .form(&[("site_id", main.as_str()), ("published", "true")])
            .await
            .assert_status(StatusCode::FORBIDDEN);
        request
            .post(&delete)
            .await
            .assert_status(StatusCode::FORBIDDEN);
        assert!(course.published_site_ids(&ctx.db).await.unwrap().is_empty());

        // Once it is live on a site where they have no role, hands off.
        sign_in_as(&mut request, &ctx, &world.admin).await;
        request
            .post(&publish)
            .form(&[("site_id", second.as_str()), ("published", "true")])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        sign_in_as(&mut request, &ctx, &world.editor).await;
        request
            .get(&edit)
            .await
            .assert_status(StatusCode::FORBIDDEN);

        // An account with no role on any site sees nothing.
        let outsider = user(&ctx, "outsider@test.localhost").await;
        sign_in_as(&mut request, &ctx, &outsider).await;
        request
            .get("/admin")
            .await
            .assert_status(StatusCode::FORBIDDEN);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_course_shows_only_on_the_sites_it_is_published_to() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.admin).await;
        let course = create_course(&request, &ctx, &world).await;
        let slug = course
            .translation(&ctx.db, "ar")
            .await
            .unwrap()
            .unwrap()
            .slug;
        let encoded: String = format!("/courses/{slug}")
            .bytes()
            .map(|b| {
                if b.is_ascii() {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        request
            .get(&encoded)
            .add_header(header::HOST, "one.localhost")
            .await
            .assert_status_not_found();

        request
            .post(&format!("/admin/courses/{}/publish", course.id))
            .form(&[
                ("site_id", world.main.id.to_string().as_str()),
                ("published", "true"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        request.clear_cookies();
        let get = |host: &'static str| request.get(&encoded).add_header(header::HOST, host);

        let page = get("one.localhost").await;
        page.assert_status_ok();
        let html = page.text();
        assert!(html.contains(r#"dir="rtl""#));
        assert!(html.contains("إدارة المشاريع"));
        assert!(html.contains("هدف ثان"));
        assert!(!html.contains("<script>alert(1)"), "content is escaped");
        get("two.localhost").await.assert_status_not_found();

        let english = request
            .get("/en/courses/project-management")
            .add_header(header::HOST, "one.localhost")
            .await;
        english.assert_status_ok();
        assert!(english.text().contains(r#"dir="ltr""#));

        let list = request
            .get("/courses")
            .add_header(header::HOST, "one.localhost")
            .await;
        assert!(list.text().contains("إدارة المشاريع"));
        let other = request
            .get("/courses")
            .add_header(header::HOST, "two.localhost")
            .await;
        assert!(!other.text().contains("إدارة المشاريع"));
    })
    .await;
}

#[tokio::test]
#[serial]
async fn the_course_list_can_be_filtered_by_field() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        let law = training_fields::Model::ensure(&ctx.db, "law", "قانون", "Law", 1)
            .await
            .unwrap();
        sign_in_as(&mut request, &ctx, &world.admin).await;
        let first = create_course(&request, &ctx, &world).await;
        request
            .post("/admin/courses")
            .form(&[
                ("field_id", law.id.to_string().as_str()),
                ("title_ar", "صياغة العقود"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let main = world.main.id.to_string();
        for course in courses::Model::overview(&ctx.db).await.unwrap() {
            request
                .post(&format!("/admin/courses/{}/publish", course.course.id))
                .form(&[("site_id", main.as_str()), ("published", "true")])
                .await
                .assert_status(StatusCode::SEE_OTHER);
        }
        assert_eq!(first.published_site_ids(&ctx.db).await.unwrap().len(), 1);
        request.clear_cookies();

        for (path, engineering, legal) in [
            ("/courses", true, true),
            ("/courses?field=eng", true, false),
            ("/courses?field=law", false, true),
            ("/courses?field=unknown", true, true),
        ] {
            let page = request
                .get(path)
                .add_header(header::HOST, "one.localhost")
                .await;
            page.assert_status_ok();
            let html = page.text();
            assert_eq!(html.contains("إدارة المشاريع"), engineering, "{path}");
            assert_eq!(html.contains("صياغة العقود"), legal, "{path}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_form_posted_from_another_site_is_refused() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        sign_in_as(&mut request, &ctx, &world.admin).await;

        let response = request
            .post("/admin/courses")
            .add_header(header::HOST, "one.localhost")
            .add_header(header::ORIGIN, "https://evil.example")
            .form(&[("field_id", world.field_id.as_str()), ("title_ar", "دورة")])
            .await;
        response.assert_status(StatusCode::FORBIDDEN);
        assert!(courses::Model::overview(&ctx.db).await.unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
#[serial]
async fn site_settings_are_shown_on_that_site_only_and_only_an_admin_writes_them() {
    request::<App, _, _>(|mut request, ctx| async move {
        let world = world(&ctx).await;
        let save = "/admin/pages/settings?site=main";

        sign_in_as(&mut request, &ctx, &world.editor).await;
        request
            .post(save)
            .form(&[("f.phone.", "+966 11 000 0000")])
            .await
            .assert_status(StatusCode::FORBIDDEN);

        sign_in_as(&mut request, &ctx, &world.admin).await;
        request.get("/admin/pages").await.assert_status_ok();
        request
            .post(save)
            .form(&[
                ("f.phone.", "+966 11 000 0000"),
                ("f.x.", "javascript:alert(1)"),
            ])
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        request
            .post(save)
            .form(&[
                ("f.phone.", "+966 11 000 0000"),
                ("f.address.ar", "شارع <b>الاختبار</b>"),
                ("f.x.", "https://x.com/taiba"),
            ])
            .await
            .assert_status(StatusCode::SEE_OTHER);
        let form = request.get(save).await;
        form.assert_status_ok();
        assert!(form.text().contains("+966 11 000 0000"));
        request.clear_cookies();

        let first = request
            .get("/")
            .add_header(header::HOST, "one.localhost")
            .await
            .text();
        assert!(first.contains("tel:+966110000000"));
        assert!(first.contains("https://x.com/taiba"));
        assert!(!first.contains("<b>الاختبار"), "settings are escaped");
        let second = request
            .get("/")
            .add_header(header::HOST, "two.localhost")
            .await
            .text();
        assert!(!second.contains("+966 11 000 0000"));
    })
    .await;
}
