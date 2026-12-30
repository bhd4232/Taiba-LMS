//! What the institute pages and the home page receive.

use serde::Serialize;

use super::public::{PageView, SiteView, Tile};

#[derive(Debug, Serialize)]
pub struct TextPart {
    pub heading: &'static str,
    pub text: String,
}

/// One entry of a list, whatever the list is.
#[derive(Debug, Default, Serialize)]
pub struct Item {
    pub title: String,
    pub subtitle: String,
    pub text: String,
    pub number: String,
    pub phone: String,
    pub link: String,
    pub image: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ContactForm {
    pub action: String,
    pub name: &'static str,
    pub phone: &'static str,
    pub email: &'static str,
    pub message: &'static str,
    pub consent: &'static str,
    pub send: &'static str,
}

#[derive(Debug, Serialize)]
pub struct TextPage {
    pub site: SiteView,
    pub page: PageView,
    pub heading: &'static str,
    pub intro: String,
    pub image: Option<String>,
    pub parts: Vec<TextPart>,
    /// `cards` or `questions`; empty when the page has no list.
    pub layout: &'static str,
    pub items: Vec<Item>,
    pub link_label: &'static str,
    pub number_label: &'static str,
    pub empty: &'static str,
    pub contact: Option<ContactForm>,
}

#[derive(Debug, Serialize)]
pub struct FieldCard {
    pub name: String,
    pub description: String,
    pub image: Option<String>,
    pub tone: usize,
    pub url: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct FieldsPage {
    pub site: SiteView,
    pub page: PageView,
    pub heading: &'static str,
    pub lead: &'static str,
    pub count_label: &'static str,
    pub fields: Vec<FieldCard>,
}

#[derive(Debug, Serialize)]
pub struct HomeLabels {
    pub apply: &'static str,
    pub browse_diplomas: &'static str,
    pub diplomas: &'static str,
    pub courses: &'static str,
    pub fields: &'static str,
    pub branches: &'static str,
    pub testimonials: &'static str,
    pub all: &'static str,
}

#[derive(Debug, Serialize)]
pub struct DiplomaCard {
    pub title: String,
    pub url: String,
    pub summary: String,
    pub image: Option<String>,
    pub tone: usize,
    pub note: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct HomePage {
    pub site: SiteView,
    pub page: PageView,
    pub labels: HomeLabels,
    pub kicker: String,
    pub title: String,
    pub text: String,
    pub image: Option<String>,
    pub apply_url: String,
    pub diplomas_url: String,
    pub courses_url: String,
    pub fields_url: String,
    pub branches_url: String,
    pub numbers: Vec<Item>,
    pub diplomas: Vec<DiplomaCard>,
    pub courses: Vec<Tile>,
    pub fields: Vec<FieldCard>,
    pub branches: Vec<Item>,
    pub testimonials: Vec<Item>,
}
