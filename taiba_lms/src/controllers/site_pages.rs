//! The institute's public pages: texts and lists filled in the admin panel,
//! laid out here.

use axum::http::HeaderMap;
use loco_rs::prelude::*;

use crate::{
    controllers::public::{localized, site_of, site_view},
    models::{
        contents, entries,
        site_pages::{self, Layout},
    },
    views::{
        public::PageView,
        site::{ContactForm, Item, TextPage, TextPart},
    },
};

/// An entry in one language, ready to show.
pub(super) fn item(entry: &entries::Model, locale: &str) -> Item {
    let values = entry.values();
    let text = |key: &str| entries::Model::text(&values, key, locale);
    let shared = |key: &str| entries::Model::text(&values, key, "");
    let image = shared("image");
    Item {
        title: text("title"),
        subtitle: text("subtitle"),
        text: text("text"),
        number: shared("number"),
        phone: shared("phone"),
        link: shared("link"),
        image: (!image.is_empty()).then(|| format!("/media/{image}")),
    }
}

/// A list's visible entries in this language. An entry without a title in the
/// language is left out rather than shown half empty.
pub(super) async fn items(
    ctx: &AppContext,
    site_id: i64,
    collection: &str,
    locale: &str,
) -> Result<Vec<Item>> {
    Ok(entries::Model::published(&ctx.db, site_id, collection)
        .await?
        .iter()
        .map(|entry| item(entry, locale))
        .filter(|item| !item.title.is_empty())
        .collect())
}

fn contact_form(locale: &str) -> ContactForm {
    let en = locale == "en";
    ContactForm {
        action: format!("{}?about=contact", localized("/apply", locale)),
        name: if en {
            "Full name"
        } else {
            "الاسم الكامل"
        },
        phone: if en {
            "Mobile number"
        } else {
            "رقم الجوال"
        },
        email: if en {
            "Email (optional)"
        } else {
            "البريد الإلكتروني (اختياري)"
        },
        message: if en { "Your message" } else { "رسالتك" },
        consent: if en {
            "I agree that the institute may contact me"
        } else {
            "أوافق على تواصل المعهد معي"
        },
        send: if en {
            "Send message"
        } else {
            "إرسال الرسالة"
        },
    }
}

async fn render(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
    key: &str,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let Some(page) = site_pages::page(key) else {
        return not_found();
    };
    let en = locale == "en";
    let values = contents::Model::load(&ctx.db, site.id, key).await?;
    let parts: Vec<TextPart> = page
        .parts
        .iter()
        .filter(|part| !values.get(part.key, locale).is_empty())
        .map(|part| TextPart {
            heading: if en { part.en } else { part.ar },
            text: values.get(part.key, locale).to_string(),
        })
        .collect();
    let (layout, items) = match page.collection {
        Some(collection) => (
            match collection.layout {
                Layout::Questions => "questions",
                _ => "cards",
            },
            items(ctx, site.id, collection.section.key, locale).await?,
        ),
        None => ("", Vec::new()),
    };
    let image = values.get("image", "");
    let contact = (key == "contact").then(|| contact_form(locale));
    let empty = if parts.is_empty() && items.is_empty() && contact.is_none() {
        if en {
            "This page is being prepared."
        } else {
            "محتوى هذه الصفحة قيد الإعداد."
        }
    } else {
        ""
    };
    let other_locale = if en { "ar" } else { "en" };
    let path = format!("/{key}");

    format::render().view(
        v,
        "public/page.html",
        TextPage {
            site: site_view(ctx, &site, locale, &path).await?,
            page: PageView::new(locale, Some(localized(&path, other_locale))),
            heading: if en { page.en } else { page.ar },
            intro: values.get("intro", locale).to_string(),
            image: (!image.is_empty()).then(|| format!("/media/{image}")),
            parts,
            layout,
            items,
            link_label: if en {
                "Open the link"
            } else {
                "فتح الرابط"
            },
            number_label: if en { "Number" } else { "الرقم" },
            empty,
            contact,
        },
    )
}

#[debug_handler]
async fn show_ar(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(key): Path<String>,
) -> Result<Response> {
    render(&ctx, &v, &headers, "ar", &key).await
}

#[debug_handler]
async fn show_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(key): Path<String>,
) -> Result<Response> {
    render(&ctx, &v, &headers, "en", &key).await
}

/// Every address not taken by another route is looked up as a page.
pub fn routes() -> Routes {
    Routes::new()
        .add("/{page}", get(show_ar))
        .add("/en/{page}", get(show_en))
}
