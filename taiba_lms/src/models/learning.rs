//! The rules of the student area that need no database: quiz text, video
//! addresses, money and the enrolment states.

use sea_orm::DatabaseConnection;

use super::{courses, diplomas};

/// Enrolment status keys and what people see.
pub const STATUSES: &[(&str, &str)] = &[
    ("pending", "بانتظار التفعيل"),
    ("active", "مفعّل"),
    ("completed", "مكتمل"),
    ("cancelled", "ملغى"),
];

#[must_use]
pub fn status_label(key: &str) -> &'static str {
    STATUSES
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, label)| label)
}

/// Whether the lessons are open to the student.
#[must_use]
pub fn is_open(status: &str) -> bool {
    matches!(status, "active" | "completed")
}

#[must_use]
pub fn is_kind(kind: &str) -> bool {
    matches!(kind, "course" | "diploma")
}

/// The name of a course or diploma, in `locale` or else in Arabic.
///
/// # Errors
/// `EntityNotFound` when there is no such course or diploma.
pub async fn item_title(
    db: &DatabaseConnection,
    kind: &str,
    id: i64,
    locale: &str,
) -> loco_rs::model::ModelResult<String> {
    if kind == "course" {
        let course = courses::Model::find(db, id).await?;
        let title = match course.translation(db, locale).await? {
            Some(text) => Some(text.title),
            None => course.translation(db, "ar").await?.map(|t| t.title),
        };
        Ok(title.unwrap_or_default())
    } else {
        let diploma = diplomas::Model::find(db, id).await?;
        let title = match diploma.translation(db, locale).await? {
            Some(text) => Some(text.title),
            None => diploma.translation(db, "ar").await?.map(|t| t.title),
        };
        Ok(title.unwrap_or_default())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub options: Vec<String>,
    /// Index into `options`.
    pub right: usize,
}

/// Reads the quiz as staff type it: a question line, then one line per answer,
/// `*` before the right one and `-` before the others. A blank line between
/// questions.
///
/// # Errors
/// What to tell the staff member.
pub fn parse_quiz(body: &str) -> Result<Vec<Question>, String> {
    let body = body.replace("\r\n", "\n");
    let mut questions = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    for line in body.lines().chain(std::iter::once("")) {
        let line = line.trim();
        if !line.is_empty() {
            block.push(line);
            continue;
        }
        if block.is_empty() {
            continue;
        }
        let number = questions.len() + 1;
        let text = block[0].to_string();
        let mut options = Vec::new();
        let mut right = Vec::new();
        for answer in &block[1..] {
            let (correct, rest) = match (answer.strip_prefix('*'), answer.strip_prefix('-')) {
                (Some(rest), _) => (true, rest),
                (None, Some(rest)) => (false, rest),
                (None, None) => {
                    return Err(format!("السؤال {number}: ابدأ كل إجابة بـ - أو *"));
                }
            };
            if correct {
                right.push(options.len());
            }
            options.push(rest.trim().to_string());
        }
        if options.len() < 2 || right.len() != 1 {
            return Err(format!(
                "السؤال {number}: يحتاج إجابتين على الأقل وإجابة صحيحة واحدة"
            ));
        }
        questions.push(Question {
            text,
            options,
            right: right[0],
        });
        block.clear();
    }
    if questions.is_empty() {
        return Err("أضف سؤالاً واحداً على الأقل".to_string());
    }
    Ok(questions)
}

/// The score out of 100. `chosen[i]` is the answer picked for question `i`.
#[must_use]
pub fn grade(questions: &[Question], chosen: &[Option<usize>]) -> i64 {
    if questions.is_empty() {
        return 0;
    }
    let right = questions
        .iter()
        .zip(chosen)
        .filter(|(question, choice)| **choice == Some(question.right))
        .count();
    i64::try_from(right * 100 / questions.len()).unwrap_or(0)
}

/// The address a player frame may load, for the two video hosts we accept.
/// Anything else is never framed.
#[must_use]
pub fn embed_url(address: &str) -> Option<String> {
    let address = address.trim();
    let id = |value: &str| -> Option<String> {
        let id = value.split(['&', '?', '#', '/']).next().unwrap_or_default();
        (!id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then(|| id.to_string())
    };
    if let Some(rest) = address
        .strip_prefix("https://www.youtube.com/watch?v=")
        .or_else(|| address.strip_prefix("https://youtu.be/"))
    {
        return id(rest).map(|id| format!("https://www.youtube-nocookie.com/embed/{id}"));
    }
    if let Some(rest) = address.strip_prefix("https://vimeo.com/") {
        return id(rest)
            .filter(|id| id.chars().all(|c| c.is_ascii_digit()))
            .map(|id| format!("https://player.vimeo.com/video/{id}"));
    }
    None
}

/// `"1500"` or `"1500.50"` riyals as halalas.
#[must_use]
pub fn parse_amount(text: &str) -> Option<i64> {
    let text = text.trim();
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() || whole.len() > 9 || part.len() > 2 || !digits(whole) || !digits(part) {
        return None;
    }
    let halalas: i64 = format!("{part:0<2}").parse().ok()?;
    Some(whole.parse::<i64>().ok()? * 100 + halalas)
}

#[must_use]
pub fn riyals(halalas: i64) -> String {
    format!("{}.{:02}", halalas / 100, halalas % 100)
}

/// The VAT inside a price that does not include it yet.
#[must_use]
pub fn vat(halalas: i64, percent: i64) -> i64 {
    (halalas * percent + 50) / 100
}

/// Days present out of days recorded, as a percentage.
#[must_use]
pub fn attendance_percent(present: usize, recorded: usize) -> Option<usize> {
    (recorded > 0).then(|| present * 100 / recorded)
}

#[cfg(test)]
mod tests {
    use super::{embed_url, grade, parse_amount, parse_quiz, riyals, vat};

    #[test]
    fn a_quiz_is_read_and_graded() {
        let quiz = parse_quiz("س1\n- أ\n* ب\n\nس2\r\n* ج\r\n- د\r\n").unwrap();
        assert_eq!(quiz.len(), 2);
        assert_eq!(quiz[0].right, 1);
        assert_eq!(grade(&quiz, &[Some(1), Some(1)]), 50);
        assert_eq!(grade(&quiz, &[Some(1), Some(0)]), 100);
        for bad in ["", "سؤال\n- أ\n- ب", "سؤال\n* أ", "سؤال\nأ\n* ب"] {
            assert!(parse_quiz(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_known_video_hosts_are_framed() {
        assert_eq!(
            embed_url("https://youtu.be/abc_12-3?t=5").as_deref(),
            Some("https://www.youtube-nocookie.com/embed/abc_12-3")
        );
        assert_eq!(
            embed_url("https://vimeo.com/123456").as_deref(),
            Some("https://player.vimeo.com/video/123456")
        );
        for bad in [
            "javascript:alert(1)",
            "https://evil.example/watch?v=1",
            "https://youtu.be/\"><script>",
        ] {
            assert_eq!(embed_url(bad), None, "{bad}");
        }
    }

    #[test]
    fn money_is_exact() {
        assert_eq!(parse_amount("1500"), Some(150_000));
        assert_eq!(parse_amount("0.5"), Some(50));
        assert_eq!(parse_amount("12.345"), None);
        assert_eq!(parse_amount("-1"), None);
        assert_eq!(riyals(150_005), "1500.05");
        assert_eq!(vat(10_001, 15), 1_500);
    }
}
