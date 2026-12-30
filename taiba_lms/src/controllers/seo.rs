//! What search engines see: `robots.txt`, the sitemap, and the addresses of
//! the old website, which lead to the same content here.

use std::{collections::HashMap, fmt::Write as _};

use axum::{
    extract::Request,
    http::{header, HeaderMap, Method, StatusCode},
    middleware::Next,
};
use loco_rs::prelude::*;

use crate::{
    controllers::public::{live_pages, localized, site_of},
    models::{_entities::courses as course_rows, courses, diplomas},
};

/// The old website, whose course addresses are kept in `courses.source_url`.
const OLD_SITE: &str = "https://taibainstitute.com.sa";

/// Percent-encodes a path, so that Arabic addresses are valid in XML and in
/// headers.
fn encode(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// `https://<host>`, taken from the request once it named a known site.
fn origin(headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let scheme = if host.contains("localhost") {
        "http"
    } else {
        "https"
    };
    format!("{scheme}://{host}")
}

/// One page of the site with its address in each language it is written in.
struct Address {
    ar: Option<String>,
    en: Option<String>,
}

impl Address {
    fn both(path: &str) -> Self {
        Self {
            ar: Some(path.to_string()),
            en: Some(localized(path, "en")),
        }
    }
}

async fn addresses(ctx: &AppContext, site_id: i64) -> Result<Vec<Address>> {
    let mut out = vec![
        Address::both("/"),
        Address::both("/courses"),
        Address::both("/fields"),
    ];

    let diplomas_ar = diplomas::Model::list_published(&ctx.db, site_id, "ar").await?;
    let mut diplomas_en: HashMap<i64, String> =
        diplomas::Model::list_published(&ctx.db, site_id, "en")
            .await?
            .into_iter()
            .map(|(diploma, text)| (diploma.id, text.slug))
            .collect();
    if !diplomas_ar.is_empty() {
        out.push(Address {
            ar: Some("/diplomas".to_string()),
            en: (!diplomas_en.is_empty()).then(|| "/en/diplomas".to_string()),
        });
    }
    for (diploma, text) in diplomas_ar {
        out.push(Address {
            ar: Some(format!("/diplomas/{}", text.slug)),
            en: diplomas_en
                .remove(&diploma.id)
                .map(|slug| format!("/en/diplomas/{slug}")),
        });
    }

    let mut courses_en: HashMap<i64, String> =
        courses::Model::list_published(&ctx.db, site_id, "en")
            .await?
            .into_iter()
            .map(|(course, text)| (course.id, text.slug))
            .collect();
    for (course, text) in courses::Model::list_published(&ctx.db, site_id, "ar").await? {
        out.push(Address {
            ar: Some(format!("/courses/{}", text.slug)),
            en: courses_en
                .remove(&course.id)
                .map(|slug| format!("/en/courses/{slug}")),
        });
    }

    let pages_ar = live_pages(ctx, site_id, "ar").await?;
    let pages_en = live_pages(ctx, site_id, "en").await?;
    for page in crate::models::site_pages::PAGES {
        let key = page.section.key;
        let address = Address {
            ar: pages_ar.contains(key).then(|| format!("/{key}")),
            en: pages_en.contains(key).then(|| format!("/en/{key}")),
        };
        if address.ar.is_some() || address.en.is_some() {
            out.push(address);
        }
    }
    Ok(out)
}

fn sitemap_xml(origin: &str, addresses: &[Address]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" \
         xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n",
    );
    for address in addresses {
        let versions: Vec<(&str, String)> = [("ar", &address.ar), ("en", &address.en)]
            .into_iter()
            .filter_map(|(locale, path)| {
                path.as_ref()
                    .map(|path| (locale, format!("{origin}{}", encode(path))))
            })
            .collect();
        for (_, url) in &versions {
            let _ = write!(xml, "<url><loc>{url}</loc>");
            for (locale, other) in &versions {
                let _ = write!(
                    xml,
                    "<xhtml:link rel=\"alternate\" hreflang=\"{locale}\" href=\"{other}\"/>"
                );
            }
            xml.push_str("</url>\n");
        }
    }
    xml.push_str("</urlset>\n");
    xml
}

#[debug_handler]
async fn sitemap(State(ctx): State<AppContext>, headers: HeaderMap) -> Result<Response> {
    let Some(site) = site_of(&ctx, &headers).await? else {
        return not_found();
    };
    let body = sitemap_xml(&origin(&headers), &addresses(&ctx, site.id).await?);
    Ok((
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        body,
    )
        .into_response())
}

#[debug_handler]
async fn robots(State(ctx): State<AppContext>, headers: HeaderMap) -> Result<Response> {
    if site_of(&ctx, &headers).await?.is_none() {
        return not_found();
    }
    format::text(&format!(
        "User-agent: *\n\
         Disallow: /admin\n\
         Disallow: /instructor\n\
         Disallow: /account\n\
         Disallow: /learn\n\
         Sitemap: {}/sitemap.xml\n",
        origin(&headers)
    ))
}

fn moved_to(path: &str) -> Response {
    (
        StatusCode::MOVED_PERMANENTLY,
        [(header::LOCATION, encode(path))],
    )
        .into_response()
}

/// Sends an old course address to the course; to the list when it is gone.
async fn old_course(
    ctx: &AppContext,
    headers: &HeaderMap,
    section: &str,
    slug: &str,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let old = format!("{OLD_SITE}/{section}/{slug}");
    let row = course_rows::Entity::find()
        .filter(course_rows::Column::SourceUrl.is_in([format!("{old}/"), old]))
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    if let Some(course) = row {
        if course.published_site_ids(&ctx.db).await?.contains(&site.id) {
            if let Some(text) = course.translation(&ctx.db, "ar").await? {
                return Ok(moved_to(&format!("/courses/{}", text.slug)));
            }
        }
    }
    Ok(moved_to("/courses"))
}

#[debug_handler]
async fn old_offline(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response> {
    old_course(&ctx, &headers, "offline-course", &slug).await
}

#[debug_handler]
async fn old_qualifying(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response> {
    old_course(&ctx, &headers, "qualifying-programs", &slug).await
}

#[debug_handler]
async fn old_catalogue() -> Result<Response> {
    Ok(moved_to("/courses"))
}

#[debug_handler]
async fn old_section() -> Result<Response> {
    Ok(moved_to("/fields"))
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/sitemap.xml", get(sitemap))
        .add("/robots.txt", get(robots))
        .add("/offline-course/{slug}", get(old_offline))
        .add("/qualifying-programs/{slug}", get(old_qualifying))
        .add("/training-courses", get(old_catalogue))
        .add("/course-sections/{slug}", get(old_section))
}

/// The same address without its closing slash, when there is one to drop.
fn without_slash(path: &str) -> Option<String> {
    // A backslash is read as a slash by browsers, which could turn the answer
    // into the address of another website.
    if path == "/" || !path.ends_with('/') || path.contains('\\') {
        return None;
    }
    // Exactly one leading slash: two would also name another website.
    Some(format!("/{}", path.trim_matches('/')))
}

/// The old website's addresses end with a slash, and the router does not treat
/// `/x/` as `/x`.
pub async fn drop_trailing_slash(request: Request, next: Next) -> Response {
    let reading = matches!(*request.method(), Method::GET | Method::HEAD);
    match without_slash(request.uri().path()) {
        Some(mut to) if reading => {
            if let Some(query) = request.uri().query() {
                to.push('?');
                to.push_str(query);
            }
            (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, to)]).into_response()
        }
        _ => next.run(request).await,
    }
}

#[cfg(test)]
mod tests {
    use super::{encode, sitemap_xml, without_slash, Address};

    #[test]
    fn a_closing_slash_is_dropped_without_leaving_the_site() {
        assert_eq!(without_slash("/courses/").as_deref(), Some("/courses"));
        assert_eq!(
            without_slash("//evil.example/").as_deref(),
            Some("/evil.example")
        );
        for kept in ["/", "/courses", "/\\evil.example/"] {
            assert_eq!(without_slash(kept), None, "{kept}");
        }
    }

    #[test]
    fn arabic_addresses_are_percent_encoded() {
        assert_eq!(
            encode("/courses/دورة-1"),
            "/courses/%D8%AF%D9%88%D8%B1%D8%A9-1"
        );
    }

    #[test]
    fn a_page_in_two_languages_lists_both_as_alternates() {
        let xml = sitemap_xml("https://example.test", &[Address::both("/courses")]);
        assert_eq!(xml.matches("<url>").count(), 2);
        assert_eq!(xml.matches("hreflang=\"en\"").count(), 2);
        assert!(xml.contains("<loc>https://example.test/en/courses</loc>"));
    }
}
