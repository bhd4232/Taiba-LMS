//! The institute's pages and their repeating lists. The developer decides what
//! each page holds; staff only fill the fields, so a page's layout cannot be
//! changed from the admin panel.

use super::page_fields::{shared, translated, Kind, Section};

/// Where a page's link appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The "institute" group of the header.
    Institute,
    /// Its own header link.
    Header,
    /// The policies column of the footer.
    Policy,
}

/// How a list is drawn on its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Cards,
    Questions,
    Numbers,
    Quotes,
}

/// A repeating list: each entry fills the same fields.
#[derive(Debug)]
pub struct Collection {
    /// Fields of one entry; `section.key` names the list.
    pub section: Section,
    pub layout: Layout,
}

/// A long text of a page: field key and the headings above it.
#[derive(Debug)]
pub struct Part {
    pub key: &'static str,
    /// Empty when the text needs no heading of its own.
    pub ar: &'static str,
    pub en: &'static str,
}

#[derive(Debug)]
pub struct SitePage {
    /// Address of the page (`/about`) and key of its texts.
    pub section: Section,
    pub ar: &'static str,
    pub en: &'static str,
    pub menu: Menu,
    pub parts: &'static [Part],
    pub collection: Option<&'static Collection>,
}

const fn part(key: &'static str, ar: &'static str, en: &'static str) -> Part {
    Part { key, ar, en }
}

const PHOTO: super::page_fields::Field = shared(Kind::Image, "image", "صورة الصفحة");
const INTRO: super::page_fields::Field =
    translated(Kind::Paragraph, "intro", "مقدمة قصيرة تحت العنوان");
const BODY: super::page_fields::Field = translated(Kind::Paragraph, "body", "نص الصفحة");

pub const FAQ: Collection = Collection {
    section: Section {
        key: "faq",
        title: "الأسئلة الشائعة",
        fields: &[
            translated(Kind::Line, "title", "السؤال"),
            translated(Kind::Paragraph, "text", "الجواب"),
        ],
    },
    layout: Layout::Questions,
};

pub const BRANCHES: Collection = Collection {
    section: Section {
        key: "branches",
        title: "الفروع",
        fields: &[
            translated(Kind::Line, "title", "اسم الفرع"),
            translated(Kind::Line, "subtitle", "المدينة"),
            translated(Kind::Paragraph, "text", "العنوان وأوقات العمل"),
            shared(Kind::Phone, "phone", "رقم الهاتف"),
            shared(Kind::Url, "link", "رابط الموقع على الخريطة"),
            shared(Kind::Image, "image", "صورة الفرع"),
        ],
    },
    layout: Layout::Cards,
};

pub const LICENSES: Collection = Collection {
    section: Section {
        key: "licenses",
        title: "التراخيص والاعتمادات",
        fields: &[
            translated(Kind::Line, "title", "اسم الترخيص أو الاعتماد"),
            translated(Kind::Line, "subtitle", "الجهة المانحة"),
            shared(Kind::Line, "number", "رقم الترخيص"),
            translated(Kind::Paragraph, "text", "وصف"),
            shared(Kind::Image, "image", "صورة الوثيقة"),
        ],
    },
    layout: Layout::Cards,
};

pub const NEWS: Collection = Collection {
    section: Section {
        key: "news",
        title: "المركز الإعلامي",
        fields: &[
            translated(Kind::Line, "title", "العنوان"),
            translated(Kind::Line, "subtitle", "التاريخ"),
            translated(Kind::Paragraph, "text", "الخبر"),
            shared(Kind::Url, "link", "رابط فيديو أو خبر خارجي"),
            shared(Kind::Image, "image", "صورة"),
        ],
    },
    layout: Layout::Cards,
};

pub const GUIDES: Collection = Collection {
    section: Section {
        key: "guides",
        title: "أدلة المستخدم",
        fields: &[
            translated(Kind::Line, "title", "عنوان الدليل"),
            translated(Kind::Paragraph, "text", "الشرح"),
            shared(Kind::Url, "link", "رابط الدليل"),
        ],
    },
    layout: Layout::Questions,
};

/// Shown on the home page, and only once staff have entered real figures.
pub const NUMBERS: Collection = Collection {
    section: Section {
        key: "numbers",
        title: "أرقام المعهد (الصفحة الرئيسية)",
        fields: &[
            shared(Kind::Line, "number", "الرقم"),
            translated(Kind::Line, "title", "ماذا يمثل"),
        ],
    },
    layout: Layout::Numbers,
};

pub const TESTIMONIALS: Collection = Collection {
    section: Section {
        key: "testimonials",
        title: "آراء المتدربين (الصفحة الرئيسية)",
        fields: &[
            translated(Kind::Line, "title", "اسم المتدرب"),
            translated(Kind::Line, "subtitle", "البرنامج"),
            translated(Kind::Paragraph, "text", "الرأي"),
        ],
    },
    layout: Layout::Quotes,
};

pub const COLLECTIONS: &[&Collection] = &[
    &BRANCHES,
    &LICENSES,
    &FAQ,
    &NEWS,
    &GUIDES,
    &NUMBERS,
    &TESTIMONIALS,
];

macro_rules! policy {
    ($key:literal, $ar:literal, $en:literal) => {
        SitePage {
            section: Section {
                key: $key,
                title: $ar,
                fields: &[BODY],
            },
            ar: $ar,
            en: $en,
            menu: Menu::Policy,
            parts: &[part("body", "", "")],
            collection: None,
        }
    };
}

pub const PAGES: &[SitePage] = &[
    SitePage {
        section: Section {
            key: "about",
            title: "من نحن",
            fields: &[INTRO, BODY, PHOTO],
        },
        ar: "من نحن",
        en: "About us",
        menu: Menu::Institute,
        parts: &[part("body", "", "")],
        collection: None,
    },
    SitePage {
        section: Section {
            key: "vision",
            title: "الرؤية والرسالة",
            fields: &[
                INTRO,
                translated(Kind::Paragraph, "vision", "الرؤية"),
                translated(Kind::Paragraph, "mission", "الرسالة"),
                translated(Kind::Paragraph, "values", "القيم"),
                translated(Kind::Paragraph, "goals", "الأهداف"),
                PHOTO,
            ],
        },
        ar: "الرؤية والرسالة",
        en: "Vision & mission",
        menu: Menu::Institute,
        parts: &[
            part("vision", "الرؤية", "Vision"),
            part("mission", "الرسالة", "Mission"),
            part("values", "القيم", "Values"),
            part("goals", "الأهداف", "Goals"),
        ],
        collection: None,
    },
    SitePage {
        section: Section {
            key: "ceo-message",
            title: "كلمة الرئيس التنفيذي",
            fields: &[
                translated(Kind::Line, "intro", "اسم الرئيس التنفيذي ومنصبه"),
                BODY,
                shared(Kind::Image, "image", "صورة الرئيس التنفيذي"),
            ],
        },
        ar: "كلمة الرئيس التنفيذي",
        en: "CEO message",
        menu: Menu::Institute,
        parts: &[part("body", "", "")],
        collection: None,
    },
    SitePage {
        section: Section {
            key: "licensing",
            title: "التراخيص والاعتمادات",
            fields: &[INTRO, BODY],
        },
        ar: "التراخيص والاعتمادات",
        en: "Licensing & accreditation",
        menu: Menu::Institute,
        parts: &[part("body", "", "")],
        collection: Some(&LICENSES),
    },
    SitePage {
        section: Section {
            key: "admission",
            title: "القبول والتسجيل",
            fields: &[
                INTRO,
                translated(Kind::Paragraph, "requirements", "شروط القبول"),
                translated(Kind::Paragraph, "documents", "المستندات المطلوبة"),
                translated(Kind::Paragraph, "steps", "خطوات التسجيل"),
                translated(Kind::Paragraph, "fees", "الرسوم وطرق الدفع"),
                PHOTO,
            ],
        },
        ar: "القبول والتسجيل",
        en: "Admission",
        menu: Menu::Header,
        parts: &[
            part("requirements", "شروط القبول", "Admission requirements"),
            part("documents", "المستندات المطلوبة", "Required documents"),
            part("steps", "خطوات التسجيل", "How to register"),
            part("fees", "الرسوم وطرق الدفع", "Fees and payment"),
        ],
        collection: None,
    },
    SitePage {
        section: Section {
            key: "branches",
            title: "الفروع",
            fields: &[INTRO],
        },
        ar: "الفروع",
        en: "Branches",
        menu: Menu::Institute,
        parts: &[],
        collection: Some(&BRANCHES),
    },
    SitePage {
        section: Section {
            key: "media",
            title: "المركز الإعلامي",
            fields: &[INTRO],
        },
        ar: "المركز الإعلامي",
        en: "Media center",
        menu: Menu::Institute,
        parts: &[],
        collection: Some(&NEWS),
    },
    SitePage {
        section: Section {
            key: "guides",
            title: "أدلة المستخدم",
            fields: &[INTRO],
        },
        ar: "أدلة المستخدم",
        en: "User guides",
        menu: Menu::Institute,
        parts: &[],
        collection: Some(&GUIDES),
    },
    SitePage {
        section: Section {
            key: "faq",
            title: "الأسئلة الشائعة",
            fields: &[INTRO],
        },
        ar: "الأسئلة الشائعة",
        en: "FAQ",
        menu: Menu::Institute,
        parts: &[],
        collection: Some(&FAQ),
    },
    SitePage {
        section: Section {
            key: "contact",
            title: "تواصل معنا",
            fields: &[INTRO],
        },
        ar: "تواصل معنا",
        en: "Contact us",
        menu: Menu::Header,
        parts: &[],
        collection: None,
    },
    policy!("privacy", "سياسة الخصوصية", "Privacy policy"),
    policy!("terms", "الشروط والأحكام", "Terms and conditions"),
    policy!("refund", "سياسة الاسترداد", "Refund policy"),
    policy!("rules", "اللوائح والأنظمة", "Rules and regulations"),
    policy!("cookies", "سياسة ملفات الارتباط", "Cookie policy"),
    policy!("accessibility", "إمكانية الوصول", "Accessibility"),
    policy!("disclaimer", "إخلاء المسؤولية", "Disclaimer"),
    policy!("conduct", "قواعد السلوك", "Code of conduct"),
];

/// The home page's own texts.
pub const HOME: Section = Section {
    key: "home",
    title: "الصفحة الرئيسية",
    fields: &[
        translated(Kind::Line, "hero_kicker", "سطر صغير فوق العنوان"),
        translated(Kind::Line, "hero_title", "العنوان الرئيسي"),
        translated(Kind::Paragraph, "hero_text", "النص تحت العنوان"),
        shared(Kind::Image, "image", "صورة البانر"),
    ],
};

#[must_use]
pub fn page(key: &str) -> Option<&'static SitePage> {
    PAGES.iter().find(|page| page.section.key == key)
}

#[must_use]
pub fn collection(key: &str) -> Option<&'static Collection> {
    COLLECTIONS
        .iter()
        .copied()
        .find(|collection| collection.section.key == key)
}
