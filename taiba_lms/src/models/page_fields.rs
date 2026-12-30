//! Which texts each page has. The developer decides the fields here; the admin
//! panel only fills them in, so it cannot change how a page is laid out.

use std::collections::HashMap;

use super::site_pages;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Line,
    Paragraph,
    Url,
    Email,
    Phone,
    /// The file name of a picture in the image library.
    Image,
}

#[derive(Debug)]
pub struct Field {
    pub key: &'static str,
    /// Shown to staff in the admin panel.
    pub label: &'static str,
    pub kind: Kind,
    /// Written once per language; otherwise one value serves both.
    pub bilingual: bool,
}

#[derive(Debug)]
pub struct Section {
    pub key: &'static str,
    pub title: &'static str,
    pub fields: &'static [Field],
}

/// One submitted value, ready to store. `locale` is empty for shared fields.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: &'static str,
    pub locale: &'static str,
    pub value: String,
}

pub(super) const fn translated(kind: Kind, key: &'static str, label: &'static str) -> Field {
    Field {
        key,
        label,
        kind,
        bilingual: true,
    }
}

pub(super) const fn shared(kind: Kind, key: &'static str, label: &'static str) -> Field {
    Field {
        key,
        label,
        kind,
        bilingual: false,
    }
}

pub const SETTINGS: Section = Section {
    key: "settings",
    title: "إعدادات الموقع",
    fields: &[
        translated(Kind::Line, "site_name", "اسم الموقع"),
        translated(Kind::Paragraph, "footer_about", "نبذة في أسفل الصفحة"),
        translated(Kind::Line, "address", "العنوان"),
        shared(Kind::Phone, "phone", "رقم الهاتف"),
        shared(Kind::Phone, "whatsapp", "رقم الواتساب (مع رمز الدولة)"),
        shared(Kind::Email, "email", "البريد الإلكتروني"),
        shared(Kind::Url, "x", "رابط X (تويتر)"),
        shared(Kind::Url, "instagram", "رابط إنستغرام"),
        shared(Kind::Url, "facebook", "رابط فيسبوك"),
        shared(Kind::Url, "youtube", "رابط يوتيوب"),
        shared(Kind::Url, "linkedin", "رابط لينكد إن"),
        shared(Kind::Url, "tiktok", "رابط تيك توك"),
        shared(Kind::Url, "snapchat", "رابط سناب شات"),
    ],
};

/// Every section an admin fills in: the settings, the home page, then each page.
pub fn sections() -> impl Iterator<Item = &'static Section> {
    [&SETTINGS, &site_pages::HOME]
        .into_iter()
        .chain(site_pages::PAGES.iter().map(|page| &page.section))
}

#[must_use]
pub fn find(key: &str) -> Option<&'static Section> {
    sections().find(|section| section.key == key)
}

impl Kind {
    const fn max_chars(self) -> usize {
        match self {
            Self::Paragraph => 20_000,
            Self::Url => 500,
            Self::Line | Self::Email | Self::Phone | Self::Image => 250,
        }
    }

    /// Why this text cannot be stored in a field of this kind.
    fn refuse(self, value: &str) -> Option<&'static str> {
        if value.chars().count() > self.max_chars() {
            return Some("النص أطول من المسموح");
        }
        let ok = match self {
            Self::Line | Self::Paragraph => true,
            Self::Image => value.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'),
            Self::Url => value.starts_with("https://") || value.starts_with("http://"),
            Self::Email => value.contains('@') && !value.contains(char::is_whitespace),
            Self::Phone => {
                value.chars().any(|c| c.is_ascii_digit())
                    && value
                        .chars()
                        .all(|c| c.is_ascii_digit() || " +-()".contains(c))
            }
        };
        (!ok).then_some(match self {
            Self::Url => "الرابط يجب أن يبدأ بـ https://",
            Self::Email => "البريد الإلكتروني غير صحيح",
            _ => "رقم الهاتف يحتوي على أرقام ورموز + - ( ) فقط",
        })
    }
}

impl Field {
    #[must_use]
    pub const fn locales(&self) -> &'static [&'static str] {
        if self.bilingual {
            &["ar", "en"]
        } else {
            &[""]
        }
    }
}

/// The name of a field's input in the admin form.
#[must_use]
pub fn input_name(key: &str, locale: &str) -> String {
    format!("f.{key}.{locale}")
}

impl Section {
    /// Turns a submitted form into values to store. Empty fields are left out,
    /// and anything not declared in this section is ignored.
    ///
    /// # Errors
    ///
    /// A message for the person filling in the form.
    pub fn check(&self, input: &HashMap<String, String>) -> Result<Vec<Entry>, String> {
        let mut entries = Vec::new();
        for field in self.fields {
            for &locale in field.locales() {
                let value = input
                    .get(&input_name(field.key, locale))
                    .map(|value| value.replace("\r\n", "\n").trim().to_string())
                    .unwrap_or_default();
                if value.is_empty() {
                    continue;
                }
                if let Some(reason) = field.kind.refuse(&value) {
                    return Err(format!("{}: {reason}", field.label));
                }
                entries.push(Entry {
                    key: field.key,
                    locale,
                    value,
                });
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{input_name, SETTINGS};

    fn input(pairs: &[(&str, &str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, locale, value)| (input_name(key, locale), (*value).to_string()))
            .collect()
    }

    #[test]
    fn only_declared_and_filled_fields_are_kept() {
        let entries = SETTINGS
            .check(&input(&[
                ("phone", "", " +966 12 000 0000 "),
                ("address", "ar", ""),
                ("theme", "", "red"),
            ]))
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "+966 12 000 0000");
    }

    #[test]
    fn links_must_be_web_addresses() {
        assert!(SETTINGS
            .check(&input(&[("x", "", "javascript:alert(1)")]))
            .is_err());
        assert!(SETTINGS.check(&input(&[("email", "", "no")])).is_err());
        assert!(SETTINGS.check(&input(&[("phone", "", "call me")])).is_err());
    }
}
