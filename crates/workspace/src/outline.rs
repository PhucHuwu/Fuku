//! The outline of a document that is not written yet. The user changes and approves it first.

use std::{fmt::Write as _, sync::LazyLock};

use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Result, documents::KINDS};

/// Nobody reads through more of them.
const MOST: usize = 150;
/// Deeper headings have no numbers.
const DEEPEST: u8 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Outline {
    /// Tên file của tài liệu sẽ viết, ví dụ SRS.docx
    pub document: String,
    /// Mọi mục, đúng thứ tự trong tài liệu
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Section {
    /// Tên mục, không kèm số thứ tự
    pub title: String,
    /// 1 là chương, 2 là mục con của chương đứng trên, 3 là mục con của mục cấp 2. Excel: mỗi sheet một mục cấp 1. PowerPoint: mỗi slide một mục cấp 1
    #[serde(default = "chapter")]
    pub level: u8,
    /// Mục này viết gì, lấy từ đâu, trong một câu ngắn
    #[serde(default)]
    pub note: String,
}

const fn chapter() -> u8 {
    1
}

impl Outline {
    /// What the user gets to see: without numbers, as Fuku gives them, and with no part below nothing.
    pub(crate) fn checked(self) -> Result<Self> {
        static NUMBER: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(?:#+\s*)?(?:\d+(?:(?:\.\d+)+\.?|[.)])\s+)?").unwrap());
        let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let document = line(&self.document);
        let name = document.to_lowercase();
        if !KINDS.iter().any(|kind| name.ends_with(kind)) {
            return Err(format!(
                "Tên tài liệu phải kết thúc bằng một trong các đuôi {}.",
                KINDS.join(", ")
            ));
        }
        let mut sections: Vec<Section> = Vec::new();
        for Section { title, level, note } in self.sections {
            let title = NUMBER.replace(&line(&title), "").into_owned();
            if title.is_empty() {
                continue;
            }
            let above = sections.last().map_or(0, |last| last.level);
            sections.push(Section {
                title,
                level: level.clamp(1, DEEPEST.min(above + 1)),
                note: line(&note),
            });
        }
        if sections.is_empty() || sections.len() > MOST {
            return Err(format!("Dàn ý cần từ 1 đến {MOST} mục."));
        }
        Ok(Self { document, sections })
    }

    /// As the agent reads it later.
    pub(crate) fn text(&self) -> String {
        self.list(str::to_string)
    }

    /// A list in Markdown. `written` makes the words safe for it.
    pub(crate) fn list(&self, written: impl Fn(&str) -> String) -> String {
        let mut text = String::new();
        for Section { title, level, note } in &self.sections {
            let indent = "  ".repeat(usize::from(*level) - 1);
            let _ = write!(text, "{indent}- {}", written(title));
            if !note.is_empty() {
                let _ = write!(text, ": {}", written(note));
            }
            text.push('\n');
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(document: &str, sections: &[(&str, u8, &str)]) -> Outline {
        let sections = sections.iter().map(|&(title, level, note)| Section {
            title: title.into(),
            level,
            note: note.into(),
        });
        Outline {
            document: document.into(),
            sections: sections.collect(),
        }
    }

    #[test]
    fn an_outline_has_no_numbers_and_no_gaps() {
        let given = outline(
            " SRS.docx ",
            &[
                ("1.1 Mục đích", 2, " vì sao\nlàm "),
                ("2. Phạm vi", 1, ""),
                ("  ", 1, "trống"),
                ("2.1.1. Trong\nphạm vi", 3, ""),
                ("## 3) Quy tắc", 9, ""),
                ("3 lớp bảo mật", 0, ""),
                ("Điều 4. Hiệu lực", 1, ""),
            ],
        );
        let expected = outline(
            "SRS.docx",
            &[
                ("Mục đích", 1, "vì sao làm"),
                ("Phạm vi", 1, ""),
                ("Trong phạm vi", 2, ""),
                ("Quy tắc", 3, ""),
                ("3 lớp bảo mật", 1, ""),
                ("Điều 4. Hiệu lực", 1, ""),
            ],
        );
        let checked = given.checked().unwrap();
        assert_eq!(checked, expected);
        assert!(checked.text().starts_with(
            "- Mục đích: vì sao làm\n- Phạm vi\n  - Trong phạm vi\n    - Quy tắc\n- 3 lớp"
        ));
    }

    #[test]
    fn an_outline_needs_a_document_and_sections() {
        assert!(outline("SRS", &[("Mục đích", 1, "")]).checked().is_err());
        assert!(outline("SRS.docx", &[(" ", 1, "")]).checked().is_err());
        assert!(
            outline("SRS.docx", &[("Mục", 1, ""); MOST + 1])
                .checked()
                .is_err()
        );
        assert!(outline("Slide.PPTX", &[("Mục", 1, "")]).checked().is_ok());
    }
}
