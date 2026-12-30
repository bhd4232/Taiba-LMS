//! The image library shared by both sites, and the public address that serves
//! its files.

use std::path::PathBuf;

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Multipart, Query},
    http::{header, StatusCode},
};
use loco_rs::{auth::session::CurrentUser, controller::ErrorDetail, prelude::*};
use serde::Deserialize;

use crate::{
    controllers::admin::{access, forbidden},
    models::{images, users},
    views::admin::{ImageRow, ImagesPage},
};

type SignedIn = CurrentUser<users::Model>;

/// Room for the largest image plus the rest of the form.
const BODY_LIMIT: usize = images::MAX_BYTES + 64 * 1024;

#[derive(Debug, Deserialize)]
struct Notice {
    #[serde(default)]
    in_use: bool,
}

async fn render(
    ctx: &AppContext,
    v: &TeraView,
    user: &users::Model,
    error: Option<&'static str>,
) -> Result<Response> {
    let access = access(ctx, user).await?;
    let images = images::Model::all(&ctx.db)
        .await?
        .into_iter()
        .map(|image| ImageRow {
            id: image.id,
            url: image.url(),
            title: image.title,
            kilobytes: image.size / 1024,
        })
        .collect();
    let status = if error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    format::render().status(status).view(
        v,
        "admin/images.html",
        ImagesPage {
            user_name: user.name.clone(),
            images,
            can_delete: access.is_admin_anywhere(),
            error,
        },
    )
}

#[debug_handler]
async fn index(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Query(notice): Query<Notice>,
) -> Result<Response> {
    let error = notice
        .in_use
        .then_some("هذه الصورة مستخدمة في إحدى الصفحات، أزلها منها أولاً");
    render(&ctx, &v, &user, error).await
}

#[debug_handler]
async fn upload(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    mut multipart: Multipart,
) -> Result<Response> {
    access(&ctx, &user).await?;
    let bad = |_| Error::BadRequest("upload".to_string());
    let mut title = String::new();
    let mut file: Option<Bytes> = None;
    while let Some(part) = multipart.next_field().await.map_err(bad)? {
        match part.name() {
            Some("title") => title = part.text().await.map_err(bad)?,
            Some("file") => file = Some(part.bytes().await.map_err(bad)?),
            _ => {}
        }
    }
    let Some(file) = file.filter(|bytes| !bytes.is_empty()) else {
        return render(&ctx, &v, &user, Some("اختر ملف صورة")).await;
    };
    if let Err(message) = images::Model::add(&ctx, user.id, title.trim(), file).await? {
        return render(&ctx, &v, &user, Some(message)).await;
    }
    format::redirect("/admin/images")
}

#[debug_handler]
async fn remove(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let access = access(&ctx, &user).await?;
    if !access.is_admin_anywhere() {
        return Err(forbidden());
    }
    let image = images::Model::find(&ctx.db, id).await?;
    if image.is_in_use(&ctx.db).await? {
        return format::redirect("/admin/images?in_use=true");
    }
    image.remove(&ctx).await?;
    format::redirect("/admin/images")
}

/// Public: an uploaded image by its file name.
#[debug_handler]
async fn file(State(ctx): State<AppContext>, Path(filename): Path<String>) -> Result<Response> {
    let Some(image) = images::Model::find_by_filename(&ctx.db, &filename).await? else {
        return not_found();
    };
    let bytes: Vec<u8> = ctx
        .storage
        .download(&PathBuf::from(&image.filename))
        .await
        .map_err(|_| {
            Error::CustomError(
                StatusCode::NOT_FOUND,
                ErrorDetail::new("not_found", "missing"),
            )
        })?;
    Ok((
        [
            (header::CONTENT_TYPE, image.content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            // The name is random and never reused.
            (
                header::CACHE_CONTROL,
                "public, max-age=31536000, immutable".to_string(),
            ),
        ],
        bytes,
    )
        .into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/media/{filename}", get(file))
        .add("/admin/images", get(index))
        .add(
            "/admin/images",
            post(upload).layer(DefaultBodyLimit::max(BODY_LIMIT)),
        )
        .add("/admin/images/{id}/delete", post(remove))
}
