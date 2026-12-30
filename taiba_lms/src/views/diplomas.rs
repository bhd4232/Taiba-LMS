//! What the diploma templates receive, admin and public.

use serde::Serialize;

use super::{
    admin::{ImageOption, PublishRow, Status},
    public::{Fact, PageView, SiteView},
};
use crate::models::diploma_draft::DiplomaDraft;

#[derive(Debug, Serialize)]
pub struct AdminRow {
    pub id: i64,
    pub title: String,
    pub accredited: bool,
    pub featured: bool,
    pub statuses: Vec<Status>,
    pub can_edit: bool,
}

#[derive(Debug, Serialize)]
pub struct AdminList {
    pub user_name: String,
    pub diplomas: Vec<AdminRow>,
}

#[derive(Debug, Serialize)]
pub struct PartInput {
    pub name: String,
    pub label: &'static str,
    pub value: String,
}

/// The fields of one language tab.
#[derive(Debug, Serialize)]
pub struct Pane {
    pub code: &'static str,
    pub dir: &'static str,
    pub title_label: &'static str,
    pub slug_label: &'static str,
    pub title: String,
    pub slug: String,
    pub parts: Vec<PartInput>,
}

/// A semester card with both languages side by side.
#[derive(Debug, Serialize)]
pub struct Card {
    pub title_ar: String,
    pub subjects_ar: String,
    pub title_en: String,
    pub subjects_en: String,
}

#[derive(Debug, Serialize)]
pub struct AdminForm {
    pub user_name: String,
    pub diploma_id: Option<i64>,
    pub action: String,
    pub error: Option<String>,
    pub form: DiplomaDraft,
    pub images: Vec<ImageOption>,
    pub panes: Vec<Pane>,
    pub cards: Vec<Card>,
    pub publish: Vec<PublishRow>,
    pub can_delete: bool,
}

#[derive(Debug, Serialize)]
pub struct Tile {
    pub title: String,
    pub url: String,
    pub summary: String,
    pub image: Option<String>,
    pub tone: usize,
    pub note: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct ListPage {
    pub site: SiteView,
    pub page: PageView,
    pub heading: &'static str,
    pub lead: &'static str,
    pub empty: &'static str,
    pub diplomas: Vec<Tile>,
}

#[derive(Debug, Serialize)]
pub struct Part {
    pub heading: &'static str,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct SemesterView {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct DiplomaView {
    pub title: String,
    pub summary: String,
    pub badge: &'static str,
    pub image: Option<String>,
    pub tone: usize,
    pub note: Option<&'static str>,
    pub facts: Vec<Fact>,
    pub parts: Vec<Part>,
    pub semesters_label: &'static str,
    pub semesters: Vec<SemesterView>,
    pub list_url: &'static str,
    pub list_label: &'static str,
    pub apply_url: Option<String>,
    pub apply_label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct DiplomaPage {
    pub site: SiteView,
    pub page: PageView,
    pub diploma: DiplomaView,
}
