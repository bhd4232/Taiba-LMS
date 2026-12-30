//! The public sites. Which site is served is decided by the request's host.

use std::collections::HashSet;

use axum::{
    extract::Query,
    http::{header, HeaderMap},
};
use chrono::Datelike;
use loco_rs::prelude::*;
use serde::Deserialize;

use crate::{
    controllers::{fields, site_pages as institute},
    models::{
        _entities::{contents as texts, entries as rows},
        contents::{self, Values},
        courses, diplomas, entries, page_fields,
        site_pages::{self, Menu},
        sites, training_fields,
    },
    views::{
        public::{
            CoursePage, CourseView, Fact, FooterLink, FooterView, ListPage, ModuleView, NavLink,
            PageView, SiteView, Tab, Tile,
        },
        site::{DiplomaCard, HomeLabels, HomePage},
    },
};

/// Number of card header colours defined in `public.css`.
pub(super) const TONES: usize = 4;
/// How many diplomas and courses the home page shows.
const HOME_DIPLOMAS: usize = 3;
const HOME_COURSES: usize = 6;

#[derive(Debug, Deserialize)]
pub struct ListFilter {
    /// Key of the training field to show; anything else shows every course.
    field: Option<String>,
}

fn host(headers: &HeaderMap) -> &str {
    headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
}

/// The site that answers on this request's host.
pub(super) async fn site_of(ctx: &AppContext, headers: &HeaderMap) -> Result<Option<sites::Model>> {
    Ok(sites::Model::find_by_host(&ctx.db, host(headers)).await?)
}

/// Social fields of the site settings and what the footer calls them.
const SOCIAL: &[(&str, &str)] = &[
    ("x", "X"),
    ("instagram", "Instagram"),
    ("facebook", "Facebook"),
    ("youtube", "YouTube"),
    ("linkedin", "LinkedIn"),
    ("tiktok", "TikTok"),
    ("snapchat", "Snapchat"),
];

/// `/diplomas` -> `/en/diplomas` on the English pages.
pub(super) fn localized(path: &str, locale: &str) -> String {
    match (locale, path) {
        ("en", "/") => "/en".to_string(),
        ("en", path) => format!("/en{path}"),
        (_, path) => path.to_string(),
    }
}

fn footer(settings: &Values, locale: &str) -> FooterView {
    let digits = |number: &str| -> String {
        number
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '+')
            .collect()
    };
    let line = |label: String, url: String| FooterLink { label, url };
    let mut contacts = Vec::new();
    let address = settings.get("address", locale);
    if !address.is_empty() {
        contacts.push(line(address.to_string(), String::new()));
    }
    let phone = settings.get("phone", "");
    if !phone.is_empty() {
        contacts.push(line(phone.to_string(), format!("tel:{}", digits(phone))));
    }
    let whatsapp = settings.get("whatsapp", "");
    if !whatsapp.is_empty() {
        contacts.push(line(
            format!("WhatsApp: {whatsapp}"),
            format!("https://wa.me/{}", digits(whatsapp).trim_start_matches('+')),
        ));
    }
    let email = settings.get("email", "");
    if !email.is_empty() {
        contacts.push(line(email.to_string(), format!("mailto:{email}")));
    }
    FooterView {
        about: settings.get("footer_about", locale).to_string(),
        links: Vec::new(),
        policies: Vec::new(),
        contacts,
        social: SOCIAL
            .iter()
            .filter(|(key, _)| !settings.get(key, "").is_empty())
            .map(|(key, label)| line((*label).to_string(), settings.get(key, "").to_string()))
            .collect(),
        year: chrono::Utc::now().year(),
    }
}

/// The pages with something to show in this language, so that no menu link
/// leads to an empty page.
pub(super) async fn live_pages(
    ctx: &AppContext,
    site_id: i64,
    locale: &str,
) -> Result<HashSet<&'static str>> {
    let written = texts::Entity::find()
        .filter(texts::Column::SiteId.eq(site_id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    let listed: HashSet<String> = rows::Entity::find()
        .filter(rows::Column::SiteId.eq(site_id))
        .filter(rows::Column::Published.eq(true))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .filter(|entry| !entries::Model::text(&entry.values(), "title", locale).is_empty())
        .map(|entry| entry.collection)
        .collect();
    Ok(site_pages::PAGES
        .iter()
        .filter(|page| {
            let key = page.section.key;
            key == "contact"
                || written.iter().any(|text| {
                    text.section == key
                        && text.locale == locale
                        && !text.value.is_empty()
                        && (text.key == "intro" || page.parts.iter().any(|p| p.key == text.key))
                })
                || page
                    .collection
                    .is_some_and(|list| listed.contains(list.section.key))
        })
        .map(|page| page.section.key)
        .collect())
}

/// The header menu and the footer's two link columns. Staff cannot change the
/// menu: a page appears in it once it has content.
async fn menu(
    ctx: &AppContext,
    site_id: i64,
    locale: &str,
    current: &str,
) -> Result<(Vec<NavLink>, Vec<FooterLink>, Vec<FooterLink>)> {
    let en = locale == "en";
    let link = |path: &str, arabic: &str, english: &str| NavLink {
        label: if en { english } else { arabic }.to_string(),
        url: localized(path, locale),
        active: path == current,
        children: Vec::new(),
    };
    let live = live_pages(ctx, site_id, locale).await?;
    let pages = |menu: Menu| -> Vec<NavLink> {
        site_pages::PAGES
            .iter()
            .filter(|page| page.menu == menu && live.contains(page.section.key))
            .map(|page| link(&format!("/{}", page.section.key), page.ar, page.en))
            .collect()
    };

    let mut nav = vec![link("/", "الرئيسية", "Home")];
    if !diplomas::Model::list_published(&ctx.db, site_id, locale)
        .await?
        .is_empty()
    {
        nav.push(link("/diplomas", "الدبلومات", "Diplomas"));
    }
    nav.push(link("/courses", "الدورات", "Courses"));
    nav.push(link("/fields", "مجالات التدريب", "Fields"));

    let footer_link = |item: &NavLink| FooterLink {
        label: item.label.clone(),
        url: item.url.clone(),
    };
    let institute_pages = pages(Menu::Institute);
    let header_pages = pages(Menu::Header);
    let mut links: Vec<FooterLink> = nav
        .iter()
        .chain(&institute_pages)
        .chain(&header_pages)
        .map(footer_link)
        .collect();
    links.push(FooterLink {
        label: if en {
            "Verify a certificate"
        } else {
            "التحقق من الشهادة"
        }
        .to_string(),
        url: "/verify".to_string(),
    });
    let policies = pages(Menu::Policy).iter().map(footer_link).collect();

    if !institute_pages.is_empty() {
        nav.push(NavLink {
            label: if en {
                "The institute"
            } else {
                "عن المعهد"
            }
            .to_string(),
            url: String::new(),
            active: institute_pages.iter().any(|page| page.active),
            children: institute_pages,
        });
    }
    nav.extend(header_pages);
    // The student area is written in Arabic only.
    nav.push(NavLink {
        label: if en { "My account" } else { "حسابي" }.to_string(),
        url: "/account".to_string(),
        active: matches!(current, "/account" | "/login" | "/register"),
        children: Vec::new(),
    });
    Ok((nav, links, policies))
}

/// Header and footer of a page. `current` is the menu path the page is under.
pub(super) async fn site_view(
    ctx: &AppContext,
    site: &sites::Model,
    locale: &str,
    current: &str,
) -> Result<SiteView> {
    let settings = contents::Model::load(&ctx.db, site.id, page_fields::SETTINGS.key).await?;
    let written = settings.get("site_name", locale);
    let name = match (written, locale) {
        ("", "en") => site.name_en.clone(),
        ("", _) => site.name_ar.clone(),
        (written, _) => written.to_string(),
    };
    let taiba = site.theme == "taiba";
    let (nav, links, policies) = menu(ctx, site.id, locale, current).await?;
    Ok(SiteView {
        name,
        theme: site.theme.clone(),
        logo: taiba.then_some("/static/img/logo.png"),
        footer_logo: taiba.then_some("/static/img/logo-white.png"),
        nav,
        footer: FooterView {
            links,
            policies,
            ..footer(&settings, locale)
        },
    })
}

pub(super) fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn url_for(locale: &str, slug: &str) -> String {
    if locale == "en" {
        format!("/en/courses/{slug}")
    } else {
        format!("/courses/{slug}")
    }
}

fn duration(course: &courses::Model, locale: &str) -> String {
    let (hours, days) = if locale == "en" {
        ("hours", "days")
    } else {
        ("ساعة", "أيام")
    };
    [
        course.duration_hours.map(|n| format!("{n} {hours}")),
        course.duration_days.map(|n| format!("{n} {days}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

fn delivery_modes(course: &courses::Model, locale: &str) -> Vec<&'static str> {
    let en = locale == "en";
    course
        .delivery_modes
        .split(',')
        .filter_map(|mode| match mode {
            "online" => Some(if en { "Online" } else { "أون لاين" }),
            "onsite" => Some(if en {
                "At the institute"
            } else {
                "مقر المعهد"
            }),
            _ => None,
        })
        .collect()
}

fn facts(course: &courses::Model, locale: &str) -> Vec<Fact> {
    let en = locale == "en";
    let modes = delivery_modes(course, locale).join(if en { ", " } else { "، " });

    let mut facts = Vec::new();
    if let Some(hours) = course.duration_hours {
        facts.push(Fact {
            label: if en { "Hours" } else { "عدد الساعات" },
            value: hours.to_string(),
        });
    }
    if let Some(days) = course.duration_days {
        facts.push(Fact {
            label: if en { "Days" } else { "عدد الأيام" },
            value: days.to_string(),
        });
    }
    if !modes.is_empty() {
        facts.push(Fact {
            label: if en {
                "Delivery"
            } else {
                "طريقة الحضور"
            },
            value: modes,
        });
    }
    facts
}

async fn render_list(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
    filter: &ListFilter,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        return not_found();
    };
    let published = courses::Model::list_published(&ctx.db, site.id, locale).await?;

    // Only fields with something to show on this site, each with its colour.
    let fields: Vec<(usize, training_fields::Model)> = training_fields::Model::all(&ctx.db)
        .await?
        .into_iter()
        .enumerate()
        .filter(|(_, field)| {
            published
                .iter()
                .any(|(course, _)| course.field_id == field.id)
        })
        .map(|(position, field)| (position % TONES, field))
        .collect();
    let selected = filter
        .field
        .as_deref()
        .and_then(|key| fields.iter().find(|(_, field)| field.key == key))
        .map(|(_, field)| field);

    let (home, other, all_label) = if locale == "en" {
        ("/en/courses", "/courses", "All")
    } else {
        ("/courses", "/en/courses", "الكل")
    };
    let tabs = std::iter::once(Tab {
        label: all_label.to_string(),
        url: format!("{home}#courses"),
        active: selected.is_none(),
    })
    .chain(fields.iter().map(|(_, field)| Tab {
        label: field.name(locale),
        url: format!("{home}?field={}#courses", field.key),
        active: selected.is_some_and(|s| s.id == field.id),
    }))
    .collect();

    let courses = fields
        .iter()
        .filter(|(_, field)| selected.is_none_or(|s| s.id == field.id))
        .flat_map(|(tone, field)| {
            published
                .iter()
                .filter(|(course, _)| course.field_id == field.id)
                .map(|(course, text)| Tile {
                    title: text.title.clone(),
                    url: url_for(locale, &text.slug),
                    field_name: field.name(locale),
                    tone: *tone,
                    modes: delivery_modes(course, locale),
                    duration: duration(course, locale),
                })
        })
        .collect();

    let other_url = selected.map_or_else(
        || other.to_string(),
        |field| format!("{other}?field={}", field.key),
    );
    format::render().view(
        v,
        "public/list.html",
        ListPage {
            site: site_view(ctx, &site, locale, "/courses").await?,
            page: PageView::new(locale, Some(other_url)),
            tabs,
            courses,
            course_count: published.len(),
            field_count: fields.len(),
        },
    )
}

async fn render_course(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
    slug: &str,
) -> Result<Response> {
    let Some(site) = sites::Model::find_by_host(&ctx.db, host(headers)).await? else {
        return not_found();
    };
    let Some((course, text)) =
        courses::Model::find_published(&ctx.db, site.id, locale, slug).await?
    else {
        return not_found();
    };

    let other_locale = if locale == "en" { "ar" } else { "en" };
    let other_url = course
        .translation(&ctx.db, other_locale)
        .await?
        .map(|other| url_for(other_locale, &other.slug));

    let (tone, field_name) = training_fields::Model::all(&ctx.db)
        .await?
        .into_iter()
        .enumerate()
        .find(|(_, field)| field.id == course.field_id)
        .map(|(position, field)| (position % TONES, field.name(locale)))
        .unwrap_or_default();

    let modules = course
        .modules(&ctx.db)
        .await?
        .into_iter()
        .filter_map(|(_, texts)| texts.into_iter().find(|t| t.locale == locale))
        .map(|module| ModuleView {
            title: module.title,
            lines: lines(&module.description),
        })
        .collect();

    format::render().view(
        v,
        "public/course.html",
        CoursePage {
            site: site_view(ctx, &site, locale, "/courses").await?,
            page: PageView::new(locale, other_url),
            course: CourseView {
                title: text.title,
                field_name,
                tone,
                intro: text.intro,
                objectives: lines(&text.objectives),
                modules,
                facts: facts(&course, locale),
                register_url: Some(localized(&format!("/apply?course={}", course.id), locale)),
            },
        },
    )
}

/// The featured ones, or the first few when none is marked.
fn picked<T>(all: Vec<T>, featured: impl Fn(&T) -> bool, limit: usize) -> Vec<T> {
    let any = all.iter().any(&featured);
    all.into_iter()
        .filter(|item| !any || featured(item))
        .take(limit)
        .collect()
}

async fn render_home(
    ctx: &AppContext,
    v: &TeraView,
    headers: &HeaderMap,
    locale: &str,
) -> Result<Response> {
    let Some(site) = site_of(ctx, headers).await? else {
        // Not one of the public domains: this is where staff sign in.
        return format::redirect("/admin");
    };
    let en = locale == "en";
    let home = contents::Model::load(&ctx.db, site.id, site_pages::HOME.key).await?;
    let view = site_view(ctx, &site, locale, "/").await?;
    let page = PageView::new(locale, Some(if en { "/" } else { "/en" }.to_string()));
    let written = |key: &str, default: &str| {
        let value = home.get(key, locale);
        if value.is_empty() {
            default.to_string()
        } else {
            value.to_string()
        }
    };

    let published = diplomas::Model::list_published(&ctx.db, site.id, locale).await?;
    let diplomas = picked(published, |(diploma, _)| diploma.featured, HOME_DIPLOMAS)
        .into_iter()
        .enumerate()
        .map(|(position, (diploma, text))| DiplomaCard {
            url: localized(&format!("/diplomas/{}", text.slug), locale),
            title: text.title,
            summary: text.summary,
            image: diploma.image.map(|name| format!("/media/{name}")),
            tone: position % TONES,
            note: (!diploma.accredited).then_some(if en {
                "This diploma is not accredited yet"
            } else {
                "لم يتم اعتماد الدبلوم حتى تاريخه"
            }),
        })
        .collect();

    let all_fields = training_fields::Model::all(&ctx.db).await?;
    let published = courses::Model::list_published(&ctx.db, site.id, locale).await?;
    let courses = picked(
        published,
        |(course, _)| course.featured == Some(true),
        HOME_COURSES,
    )
    .into_iter()
    .map(|(course, text)| {
        let field = all_fields
            .iter()
            .enumerate()
            .find(|(_, field)| field.id == course.field_id);
        Tile {
            url: url_for(locale, &text.slug),
            title: text.title,
            field_name: field.map(|(_, f)| f.name(locale)).unwrap_or_default(),
            tone: field.map_or(0, |(position, _)| position % TONES),
            modes: delivery_modes(&course, locale),
            duration: duration(&course, locale),
        }
    })
    .collect();

    let mut numbers = institute::items(ctx, site.id, "numbers", locale).await?;
    numbers.retain(|item| !item.number.is_empty());
    let image = home.get("image", "");

    format::render().view(
        v,
        "public/home.html",
        HomePage {
            kicker: written("hero_kicker", ""),
            title: written("hero_title", &view.name),
            text: written("hero_text", page.hero_text),
            image: (!image.is_empty()).then(|| format!("/media/{image}")),
            labels: HomeLabels {
                apply: if en { "Apply now" } else { "قدّم الآن" },
                browse_diplomas: if en {
                    "Browse diplomas"
                } else {
                    "استعرض الدبلومات"
                },
                diplomas: if en { "Diplomas" } else { "الدبلومات" },
                courses: if en {
                    "Training courses"
                } else {
                    "الدورات التدريبية"
                },
                fields: if en {
                    "Training fields"
                } else {
                    "مجالات التدريب"
                },
                branches: if en { "Branches" } else { "الفروع" },
                testimonials: if en {
                    "What trainees say"
                } else {
                    "آراء المتدربين"
                },
                all: if en { "See all" } else { "عرض الكل" },
            },
            apply_url: localized("/apply", locale),
            diplomas_url: localized("/diplomas", locale),
            courses_url: localized("/courses", locale),
            fields_url: localized("/fields", locale),
            branches_url: localized("/branches", locale),
            numbers,
            diplomas,
            courses,
            fields: fields::cards(ctx, site.id, locale).await?,
            branches: institute::items(ctx, site.id, "branches", locale).await?,
            testimonials: institute::items(ctx, site.id, "testimonials", locale).await?,
            site: view,
            page,
        },
    )
}

#[debug_handler]
async fn home(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    render_home(&ctx, &v, &headers, "ar").await
}

#[debug_handler]
async fn home_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
) -> Result<Response> {
    render_home(&ctx, &v, &headers, "en").await
}

#[debug_handler]
async fn list(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(filter): Query<ListFilter>,
) -> Result<Response> {
    render_list(&ctx, &v, &headers, "ar", &filter).await
}

#[debug_handler]
async fn list_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Query(filter): Query<ListFilter>,
) -> Result<Response> {
    render_list(&ctx, &v, &headers, "en", &filter).await
}

#[debug_handler]
async fn course(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response> {
    render_course(&ctx, &v, &headers, "ar", &slug).await
}

#[debug_handler]
async fn course_en(
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response> {
    render_course(&ctx, &v, &headers, "en", &slug).await
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/", get(home))
        .add("/en", get(home_en))
        .add("/courses", get(list))
        .add("/en/courses", get(list_en))
        .add("/courses/{slug}", get(course))
        .add("/en/courses/{slug}", get(course_en))
}
