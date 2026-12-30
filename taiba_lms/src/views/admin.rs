//! What the admin templates receive.

use serde::Serialize;

use crate::models::courses::Draft;

#[derive(Debug, Serialize)]
pub struct LoginPage {
    pub email: String,
    pub error: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct SiteBadge {
    pub name: String,
    pub role_label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub site_name: String,
    pub published: bool,
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub id: i64,
    pub title: String,
    pub field_name: String,
    pub statuses: Vec<Status>,
    pub can_edit: bool,
}

#[derive(Debug, Serialize)]
pub struct ListPage {
    pub user_name: String,
    pub sites: Vec<SiteBadge>,
    pub courses: Vec<Row>,
}

#[derive(Debug, Serialize)]
pub struct FieldOption {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct PublishRow {
    pub site_id: i64,
    pub site_name: String,
    pub published: bool,
    pub can_publish: bool,
}

#[derive(Debug, Serialize)]
pub struct FormPage {
    pub user_name: String,
    pub course_id: Option<i64>,
    pub action: String,
    pub error: Option<String>,
    pub fields: Vec<FieldOption>,
    pub form: Draft,
    pub publish: Vec<PublishRow>,
    pub can_delete: bool,
}

#[derive(Debug, Serialize)]
pub struct SectionLink {
    pub key: &'static str,
    pub title: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SiteSections {
    pub key: String,
    pub name: String,
    pub sections: Vec<SectionLink>,
    pub lists: Vec<SectionLink>,
}

#[derive(Debug, Serialize)]
pub struct PagesPage {
    pub user_name: String,
    pub sites: Vec<SiteSections>,
}

#[derive(Debug, Serialize)]
pub struct InputView {
    pub name: String,
    pub value: String,
    /// Empty for a field that serves both languages.
    pub language: &'static str,
    pub dir: &'static str,
}

#[derive(Debug, Serialize)]
pub struct FieldView {
    pub label: &'static str,
    pub multiline: bool,
    pub is_image: bool,
    /// The pictures to choose from, for an image field.
    pub images: Vec<ImageOption>,
    pub inputs: Vec<InputView>,
}

#[derive(Debug, Serialize)]
pub struct SectionPage {
    pub user_name: String,
    pub key: &'static str,
    pub title: &'static str,
    pub site_key: String,
    pub site_name: String,
    pub saved: bool,
    pub error: Option<String>,
    pub fields: Vec<FieldView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageOption {
    pub filename: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
pub struct ImageRow {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub kilobytes: i64,
}

#[derive(Debug, Serialize)]
pub struct ImagesPage {
    pub user_name: String,
    pub images: Vec<ImageRow>,
    pub can_delete: bool,
    pub error: Option<&'static str>,
}
