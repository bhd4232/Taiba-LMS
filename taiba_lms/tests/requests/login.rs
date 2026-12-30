//! Sign-in protection: guessing is limited, and a session can be ended.

use axum::http::StatusCode;
use loco_rs::{app::AppContext, boot::run_task, task, testing::prelude::*};
use sea_orm::{sea_query::Expr, EntityTrait};
use serial_test::serial;
use taiba_lms::{
    app::App,
    models::login_attempts::{self, PER_ACCOUNT, PER_ADDRESS, WINDOW_SECONDS},
};

use super::cms::{world, PASSWORD};

const ADMIN: &str = "admin@test.localhost";
const EDITOR: &str = "editor@test.localhost";

async fn try_sign_in(request: &loco_rs::TestServer, email: &str, password: &str) -> StatusCode {
    request
        .post("/admin/login")
        .form(&[("email", email), ("password", password)])
        .await
        .status_code()
}

/// Moves every recorded try out of the window.
async fn let_the_window_pass(ctx: &AppContext) {
    login_attempts::Entity::update_many()
        .col_expr(
            login_attempts::Column::AttemptedAt,
            Expr::value(chrono::Utc::now().timestamp() - WINDOW_SECONDS - 1),
        )
        .exec(&ctx.db)
        .await
        .unwrap();
}

#[tokio::test]
#[serial]
async fn repeated_wrong_passwords_lock_the_account_for_a_while() {
    request::<App, _, _>(|request, ctx| async move {
        world(&ctx).await;
        for _ in 0..PER_ACCOUNT {
            let status = try_sign_in(&request, ADMIN, "wrong").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        }

        // Even the right password, however the address is typed.
        let status = try_sign_in(&request, " Admin@Test.Localhost ", PASSWORD).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        // A colleague at the same address is not caught up in it.
        let status = try_sign_in(&request, EDITOR, PASSWORD).await;
        assert_eq!(status, StatusCode::SEE_OTHER);

        let_the_window_pass(&ctx).await;
        let status = try_sign_in(&request, ADMIN, PASSWORD).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn one_address_cannot_try_account_after_account() {
    request::<App, _, _>(|request, ctx| async move {
        world(&ctx).await;
        for n in 0..PER_ADDRESS {
            let email = format!("nobody{n}@test.localhost");
            let status = try_sign_in(&request, &email, "wrong").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        }
        let status = try_sign_in(&request, ADMIN, PASSWORD).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn signing_in_forgets_earlier_misses() {
    request::<App, _, _>(|request, ctx| async move {
        world(&ctx).await;
        for _ in 1..PER_ACCOUNT {
            try_sign_in(&request, ADMIN, "wrong").await;
        }
        let status = try_sign_in(&request, ADMIN, PASSWORD).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        for _ in 0..PER_ACCOUNT {
            let status = try_sign_in(&request, ADMIN, "wrong").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        }
    })
    .await;
}

#[tokio::test]
#[serial]
async fn signing_out_ends_the_session_on_the_server() {
    request::<App, _, _>(|mut request, ctx| async move {
        world(&ctx).await;
        let signed_in = request
            .post("/admin/login")
            .form(&[("email", ADMIN), ("password", PASSWORD)])
            .save_cookies()
            .await;
        let cookie = signed_in.cookie("loco_session");
        request.get("/admin").await.assert_status_ok();

        request.post("/admin/logout").save_cookies().await;

        // Someone who copied the cookie earlier gets nothing with it.
        request.clear_cookies();
        let replayed = request.get("/admin").add_cookie(cookie).await;
        replayed.assert_status(StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_new_password_signs_out_and_unlocks() {
    request::<App, _, _>(|mut request, ctx| async move {
        world(&ctx).await;
        let signed_in = request
            .post("/admin/login")
            .form(&[("email", ADMIN), ("password", PASSWORD)])
            .save_cookies()
            .await;
        let cookie = signed_in.cookie("loco_session");
        request.clear_cookies();
        for _ in 0..=PER_ACCOUNT {
            try_sign_in(&request, ADMIN, "wrong").await;
        }

        let vars = task::Vars::from_cli_args(vec![
            ("email".to_string(), ADMIN.to_string()),
            ("password".to_string(), "a-brand-new-password".to_string()),
        ]);
        run_task::<App>(&ctx, Some(&"user:password".to_string()), &vars)
            .await
            .unwrap();

        let old = request.get("/admin").add_cookie(cookie).await;
        old.assert_status(StatusCode::UNAUTHORIZED);
        let status = try_sign_in(&request, ADMIN, PASSWORD).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let status = try_sign_in(&request, ADMIN, "a-brand-new-password").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
    })
    .await;
}
