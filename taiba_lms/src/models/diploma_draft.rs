//! The diploma form as typed, and the checks it has to pass before saving.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::courses::slugify;

const TITLE_MAX: usize = 200;
const TEXT_MAX: usize = 20_000;

/// The long texts of a diploma, in page order: stored column and form label.
pub const PARTS: &[(&str, &str, &str)] = &[
    ("summary", "نبذة مختصرة (للبطاقة)", "Short summary (card)"),
    ("overview", "معلومات عن البرنامج", "Program overview"),
    ("audience", "الفئة المستهدفة", "Target audience"),
    (
        "importance",
        "أهمية التخصص",
        "Importance of the specialization",
    ),
    ("careers", "فرص العمل", "Career opportunities"),
    ("sectors", "القطاعات ذات الصلة", "Related sectors"),
    ("advantages", "مزايا البرنامج", "Advantages"),
    ("plan", "الخطة العلمية", "Academic plan"),
];

/// One semester card: its name and its subjects, one per line.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Semester {
    pub title: String,
    pub subjects: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct LocaleDraft {
    pub title: String,
    pub slug: String,
    pub parts: HashMap<String, String>,
    pub semesters: Vec<Semester>,
}

impl LocaleDraft {
    #[must_use]
    pub fn part(&self, key: &str) -> &str {
        self.parts.get(key).map_or("", String::as_str)
    }

    fn is_empty(&self) -> bool {
        self.title.is_empty()
            && self.parts.values().all(String::is_empty)
            && self.semesters.is_empty()
    }

    fn cleaned(&self) -> Result<Self, String> {
        let text = |value: &str| -> Result<String, String> {
            let value = value.replace("\r\n", "\n").trim().to_string();
            if value.chars().count() > TEXT_MAX {
                return Err("أحد النصوص أطول من المسموح".to_string());
            }
            Ok(value)
        };
        let title = text(&self.title)?;
        if title.chars().count() > TITLE_MAX {
            return Err("العنوان طويل جداً".to_string());
        }
        let mut parts = HashMap::new();
        for (key, _, _) in PARTS {
            parts.insert((*key).to_string(), text(self.part(key))?);
        }
        let mut semesters = Vec::new();
        for semester in &self.semesters {
            let semester = Semester {
                title: text(&semester.title)?,
                subjects: text(&semester.subjects)?,
            };
            if semester.title.is_empty() && semester.subjects.is_empty() {
                continue; // an untouched card
            }
            if semester.title.is_empty() {
                return Err("كل فصل دراسي يحتاج اسماً".to_string());
            }
            semesters.push(semester);
        }
        Ok(Self {
            title,
            slug: self.slug.trim().to_string(),
            parts,
            semesters,
        })
    }

    /// The slug to aim for; the model makes it unique.
    #[must_use]
    pub fn wanted_slug(&self) -> String {
        slugify(if self.slug.is_empty() {
            &self.title
        } else {
            &self.slug
        })
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct DiplomaDraft {
    pub accredited: bool,
    pub featured: bool,
    pub image: String,
    pub position: i64,
    pub ar: LocaleDraft,
    pub en: LocaleDraft,
}

/// A draft that passed validation. Only this can be saved.
#[derive(Debug)]
pub struct DiplomaInput {
    pub accredited: bool,
    pub featured: bool,
    pub image: Option<String>,
    pub position: i64,
    pub ar: LocaleDraft,
    pub en: Option<LocaleDraft>,
}

impl DiplomaDraft {
    /// Reads the form's `name=value` pairs, keeping repeated semester cards in
    /// page order.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let first = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        let every = |name: &str| -> Vec<String> {
            pairs
                .iter()
                .filter(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .collect()
        };
        let locale = |code: &str| {
            let titles = every(&format!("semester_title_{code}"));
            let subjects = every(&format!("semester_subjects_{code}"));
            let count = titles.len().max(subjects.len());
            LocaleDraft {
                title: first(&format!("title_{code}")),
                slug: first(&format!("slug_{code}")),
                parts: PARTS
                    .iter()
                    .map(|(key, _, _)| ((*key).to_string(), first(&format!("{key}_{code}"))))
                    .collect(),
                semesters: (0..count)
                    .map(|i| Semester {
                        title: titles.get(i).cloned().unwrap_or_default(),
                        subjects: subjects.get(i).cloned().unwrap_or_default(),
                    })
                    .collect(),
            }
        };
        Self {
            accredited: !first("accredited").is_empty(),
            featured: !first("featured").is_empty(),
            image: first("image"),
            position: first("position").trim().parse().unwrap_or_default(),
            ar: locale("ar"),
            en: locale("en"),
        }
    }

    /// # Errors
    /// The message to show above the form.
    pub fn validate(&self) -> Result<DiplomaInput, String> {
        let ar = self.ar.cleaned()?;
        if ar.title.is_empty() {
            return Err("اسم الدبلوم بالعربية مطلوب".to_string());
        }
        let en = self.en.cleaned()?;
        if en.title.is_empty() && !en.is_empty() {
            return Err("أضف الاسم الإنجليزي أو احذف النص الإنجليزي".to_string());
        }
        Ok(DiplomaInput {
            accredited: self.accredited,
            featured: self.featured,
            image: (!self.image.is_empty()).then(|| self.image.clone()),
            position: self.position.clamp(0, 10_000),
            ar,
            en: (!en.is_empty()).then_some(en),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::DiplomaDraft;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn semester_cards_keep_their_order_and_empty_ones_are_dropped() {
        let draft = DiplomaDraft::from_pairs(&pairs(&[
            ("title_ar", "دبلوم"),
            ("semester_title_ar", "الأول"),
            ("semester_subjects_ar", "أ\nب"),
            ("semester_title_ar", ""),
            ("semester_subjects_ar", ""),
            ("semester_title_ar", "الثاني"),
            ("semester_subjects_ar", "ج"),
        ]));
        let input = draft.validate().unwrap();
        let titles: Vec<_> = input
            .ar
            .semesters
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(titles, ["الأول", "الثاني"]);
        assert!(input.en.is_none());
    }

    #[test]
    fn an_arabic_name_is_required() {
        assert!(DiplomaDraft::from_pairs(&pairs(&[("title_en", "x")]))
            .validate()
            .is_err());
    }
}
