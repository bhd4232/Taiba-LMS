//! What the public templates receive. Every label lives here: the templates
//! hold layout only, and nothing here is editable from the admin panel.

use serde::Serialize;

/// What every page shows around its content: header, menu and footer.
#[derive(Debug, Serialize)]
pub struct SiteView {
    pub name: String,
    pub theme: String,
    pub logo: Option<&'static str>,
    pub footer_logo: Option<&'static str>,
    pub nav: Vec<NavLink>,
    pub footer: FooterView,
}

#[derive(Debug, Serialize)]
pub struct NavLink {
    pub label: String,
    pub url: String,
    pub active: bool,
    /// The links under a header group; empty for a plain link.
    pub children: Vec<NavLink>,
}

/// A line in the footer. An empty `url` is shown as plain text.
#[derive(Debug, Serialize)]
pub struct FooterLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Serialize)]
pub struct FooterView {
    pub about: String,
    pub links: Vec<FooterLink>,
    pub policies: Vec<FooterLink>,
    pub contacts: Vec<FooterLink>,
    pub social: Vec<FooterLink>,
    pub year: i32,
}

#[derive(Debug, Serialize)]
pub struct PageView {
    pub locale: &'static str,
    pub dir: &'static str,
    pub home_url: &'static str,
    pub courses_label: &'static str,
    pub hero_kicker: &'static str,
    pub hero_text: &'static str,
    pub hero_cta: &'static str,
    pub course_count_label: &'static str,
    pub field_count_label: &'static str,
    pub details_label: &'static str,
    pub objectives_label: &'static str,
    pub modules_label: &'static str,
    pub module_count_label: &'static str,
    pub register_label: &'static str,
    pub empty_label: &'static str,
    pub menu_label: &'static str,
    pub links_label: &'static str,
    pub contact_label: &'static str,
    pub follow_label: &'static str,
    pub policies_label: &'static str,
    pub other_url: Option<String>,
    pub other_label: &'static str,
}

impl PageView {
    #[must_use]
    pub fn new(locale: &str, other_url: Option<String>) -> Self {
        if locale == "en" {
            Self {
                locale: "en",
                dir: "ltr",
                home_url: "/en",
                courses_label: "Courses",
                hero_kicker: "Training courses",
                hero_text: "Browse courses by field and see the objectives and content of each \
                            one before you register.",
                hero_cta: "Browse courses",
                course_count_label: "Available courses",
                field_count_label: "Training fields",
                details_label: "Details",
                objectives_label: "Course objectives",
                modules_label: "Course content",
                module_count_label: "Modules",
                register_label: "Register now",
                empty_label: "No courses published yet.",
                menu_label: "Menu",
                links_label: "Quick links",
                contact_label: "Contact us",
                follow_label: "Follow us",
                policies_label: "Policies",
                other_url,
                other_label: "العربية",
            }
        } else {
            Self {
                locale: "ar",
                dir: "rtl",
                home_url: "/",
                courses_label: "الدورات",
                hero_kicker: "دورات تدريبية",
                hero_text: "تصفّح الدورات حسب المجال، واطّلع على أهداف كل دورة ومحاورها قبل \
                            التسجيل.",
                hero_cta: "استعرض الدورات",
                course_count_label: "الدورات المتاحة",
                field_count_label: "مجالات التدريب",
                details_label: "التفاصيل",
                objectives_label: "أهداف الدورة",
                modules_label: "محاور الدورة",
                module_count_label: "عدد المحاور",
                register_label: "سجّل الآن",
                empty_label: "لا توجد دورات منشورة بعد.",
                menu_label: "القائمة",
                links_label: "روابط سريعة",
                contact_label: "تواصل معنا",
                follow_label: "تابعنا",
                policies_label: "السياسات",
                other_url,
                other_label: "English",
            }
        }
    }
}

/// A course card on the list page. `tone` picks one of the header colours.
#[derive(Debug, Serialize)]
pub struct Tile {
    pub title: String,
    pub url: String,
    pub field_name: String,
    pub tone: usize,
    pub modes: Vec<&'static str>,
    pub duration: String,
}

/// A training field filter above the course cards.
#[derive(Debug, Serialize)]
pub struct Tab {
    pub label: String,
    pub url: String,
    pub active: bool,
}

#[derive(Debug, Serialize)]
pub struct ListPage {
    pub site: SiteView,
    pub page: PageView,
    pub tabs: Vec<Tab>,
    pub courses: Vec<Tile>,
    /// Totals for the whole site, whatever the filter shows.
    pub course_count: usize,
    pub field_count: usize,
}

#[derive(Debug, Serialize)]
pub struct Fact {
    pub label: &'static str,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct ModuleView {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CourseView {
    pub title: String,
    pub field_name: String,
    pub tone: usize,
    pub intro: String,
    pub objectives: Vec<String>,
    pub modules: Vec<ModuleView>,
    pub facts: Vec<Fact>,
    pub register_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CoursePage {
    pub site: SiteView,
    pub page: PageView,
    pub course: CourseView,
}
