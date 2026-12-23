//! Paragraphs as fixed text with fields in between, e.g. "Dự án: {{ten_du_an}}".

use std::sync::{LazyLock, OnceLock};

use regex::{Regex, RegexBuilder};
use unicode_normalization::UnicodeNormalization;

use crate::model::{clean, clean_with_origins, is_trailing};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Text(String),
    Field {
        name: String,
        /// This occurrence is written in ALL CAPS, e.g. the project name on the cover page.
        upper: bool,
    },
}

impl Segment {
    pub fn field(name: impl Into<String>) -> Self {
        Self::Field {
            name: name.into(),
            upper: false,
        }
    }

    pub fn is_field(&self) -> bool {
        matches!(self, Self::Field { .. })
    }
}

/// The value of a field in a paragraph.
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    /// Index of the field in the list of segments.
    pub segment: usize,
    pub value: String,
    /// Position in the original paragraph, before clean-up.
    pub start: usize,
    pub end: usize,
}

/// The text pattern of a paragraph.
#[derive(Clone, Debug, Default)]
pub struct Segments {
    pub list: Vec<Segment>,
    pattern: OnceLock<Regex>,
}

impl Segments {
    pub fn new(list: Vec<Segment>) -> Self {
        Self {
            list,
            pattern: OnceLock::new(),
        }
    }

    /// Splits "Dự án: {{ten_du_an}}" into text and fields.
    pub fn parse(text: &str) -> Self {
        static TAG: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\{\{\s*([a-z][a-z0-9_]*)\s*\}\}").unwrap());
        let mut list = Vec::new();
        let mut last = 0;
        for tag in TAG.captures_iter(text) {
            let whole = tag.get_match();
            if whole.start() > last {
                list.push(Segment::Text(text[last..whole.start()].into()));
            }
            list.push(Segment::field(&tag[1]));
            last = whole.end();
        }
        if last < text.len() {
            list.push(Segment::Text(text[last..].into()));
        }
        // Leading and trailing whitespace carries no meaning.
        let blank = |segment: Option<&Segment>| matches!(segment, Some(Segment::Text(text)) if text.trim().is_empty());
        if blank(list.last()) {
            list.pop();
        }
        if blank(list.first()) {
            list.remove(0);
        }
        Self::new(list)
    }

    pub fn has_field(&self) -> bool {
        self.list.iter().any(Segment::is_field)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.list.iter().filter_map(|segment| match segment {
            Segment::Field { name, .. } => Some(name.as_str()),
            Segment::Text(_) => None,
        })
    }

    /// The name of the field when the paragraph consists of exactly one field.
    pub fn only_field(&self) -> Option<&str> {
        match self.list.as_slice() {
            [Segment::Field { name, .. }] => Some(name),
            _ => None,
        }
    }

    pub fn show(&self) -> String {
        let text: String = self
            .list
            .iter()
            .map(|segment| match segment {
                Segment::Text(text) => text.clone(),
                Segment::Field { name, .. } => format!("{{{{{name}}}}}"),
            })
            .collect();
        clean(&text)
    }

    /// Letters of the fixed text. A pattern with hardly any cannot identify a paragraph by itself.
    pub fn letters(&self) -> usize {
        self.list
            .iter()
            .map(|segment| match segment {
                Segment::Text(text) => text.chars().filter(|char| char.is_alphabetic()).count(),
                Segment::Field { .. } => 0,
            })
            .sum()
    }

    /// Matches a paragraph and extracts its field values. Ignores case and trailing punctuation.
    pub fn read(&self, raw: &str) -> Option<Vec<Found>> {
        let target = clean_with_origins(raw);
        let text = target.text.as_str();
        // Large workbooks consist mostly of fixed text, and building an expression takes long.
        if !self.has_field() && self.show() == text {
            return Some(Vec::new());
        }
        let captures = self
            .pattern
            .get_or_init(|| self.to_regex())
            .captures(text)?;
        let fields: Vec<usize> = (0..self.list.len())
            .filter(|&i| self.list[i].is_field())
            .collect();
        let found = fields.iter().enumerate().map(|(i, &segment)| {
            let group = captures.get(i + 1).expect("every field is a group");
            // A field at the end keeps its punctuation, which the expression would otherwise drop.
            let end = if segment + 1 == self.list.len() {
                text.len()
            } else {
                group.end()
            };
            let value = &text[group.start()..end];
            let start = group.start() + (value.len() - value.trim_start().len());
            let value = value.trim();
            let (from, to) = target.original(start, start + value.len());
            Found {
                segment,
                value: value.into(),
                start: from,
                end: to,
            }
        });
        Some(found.collect())
    }

    fn to_regex(&self) -> Regex {
        let mut source = String::from("^");
        let last = self.list.len().saturating_sub(1);
        for (i, segment) in self.list.iter().enumerate() {
            match segment {
                Segment::Field { .. } => source.push_str("(.*?)"),
                Segment::Text(text) => {
                    if i > 0 {
                        source.push_str(r"\s*");
                    }
                    let text = clean(text);
                    source.push_str(&words(if i == last {
                        text.trim_end_matches(is_trailing)
                    } else {
                        &text
                    }));
                    if i < last {
                        source.push_str(r"\s*");
                    }
                }
            }
        }
        source.push_str(r"[\s:.;,]*$");
        RegexBuilder::new(&source)
            .case_insensitive(true)
            .dot_matches_new_line(true)
            .size_limit(1 << 30)
            .build()
            .expect("escaped text is a valid expression")
    }
}

/// An expression for text with any whitespace between its words.
fn words(text: &str) -> String {
    text.split_whitespace()
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(r"\s+")
}

/// All upper case, with at least two letters.
pub fn is_upper(text: &str) -> bool {
    text.chars().filter(|char| char.is_alphabetic()).count() > 1
        && text == text.to_uppercase()
        && text != text.to_lowercase()
}

pub fn same_ignoring_case(a: &str, b: &str) -> bool {
    clean(a).to_lowercase() == clean(b).to_lowercase()
}

/// Strings of the old project that become a field wherever they occur.
#[derive(Default)]
pub struct Everywhere {
    /// Longest first, so that "Bệnh viện An Tâm" is not cut by "An Tâm".
    fields: Vec<(String, bool, Regex)>,
}

impl Everywhere {
    pub fn new<'a>(fields: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let mut fields: Vec<_> = fields
            .map(|(name, text)| (name.to_string(), clean(text)))
            .collect();
        fields.sort_by_key(|(_, text)| std::cmp::Reverse(text.len()));
        let expression = |text: &str| {
            RegexBuilder::new(&words(text))
                .case_insensitive(true)
                .build()
                .expect("escaped text is a valid expression")
        };
        Self {
            fields: fields
                .into_iter()
                .filter(|(_, text)| !text.is_empty())
                .map(|(name, text)| (name, is_upper(&text), expression(&text)))
                .collect(),
        }
    }

    /// Splits fixed text at the strings of the old project.
    pub fn split(&self, text: &str) -> Vec<Segment> {
        let mut parts = vec![Segment::Text(text.nfc().collect())];
        for (name, always_upper, pattern) in &self.fields {
            parts = parts
                .into_iter()
                .flat_map(|part| match part {
                    Segment::Text(text) => cut(&text, pattern, |found| Segment::Field {
                        name: name.clone(),
                        upper: is_upper(found) && !always_upper,
                    }),
                    field => vec![field],
                })
                .collect();
        }
        parts
    }
}

fn cut(text: &str, pattern: &Regex, field: impl Fn(&str) -> Segment) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut last = 0;
    let mut at = 0;
    while let Some(found) = pattern.find_at(text, at) {
        if !stands_alone(text, found.start(), found.end()) {
            at = found.start()
                + text[found.start()..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
            continue;
        }
        if found.start() > last {
            out.push(Segment::Text(text[last..found.start()].into()));
        }
        out.push(field(found.as_str()));
        (last, at) = (found.end(), found.end());
    }
    if last < text.len() {
        out.push(Segment::Text(text[last..].into()));
    }
    out
}

/// Not a part of a longer word: the code "HT" must not match "HTTP".
pub fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    let joined = |char: Option<char>| char.is_some_and(char::is_alphanumeric);
    !joined(text[..start].chars().next_back()) && !joined(text[end..].chars().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pattern: &str, text: &str) -> Option<Vec<String>> {
        Some(
            Segments::parse(pattern)
                .read(text)?
                .into_iter()
                .map(|found| found.value)
                .collect(),
        )
    }

    #[test]
    fn reads_values_between_fixed_text() {
        assert_eq!(
            values(
                "Người viết: {{a}} – Ngày: {{b}}",
                "NGƯỜI VIẾT:  Lan –  Ngày: 1/2/2026."
            ),
            Some(vec!["Lan".into(), "1/2/2026.".into()])
        );
        assert_eq!(
            values("{{ma}} – {{ten}}", "UC-01 – Đăng nhập – đăng xuất"),
            Some(vec!["UC-01".into(), "Đăng nhập – đăng xuất".into()])
        );
        assert_eq!(values("Mã: {{a}}", "Tên: x"), None);
        assert_eq!(values("Mã: {{a}}", "Mã:"), Some(vec![String::new()]));
        // Trailing punctuation does not matter on either side.
        assert_eq!(
            values("{{a}} (nếu có):", "Ghi chú (nếu có)"),
            Some(vec!["Ghi chú".into()])
        );
        assert_eq!(values("Tiền điều kiện:", "tiền điều kiện"), Some(vec![]));
    }

    #[test]
    fn positions_refer_to_the_original_text() {
        let raw = "Tên:  Hệ thô\u{301}ng A ";
        let found = Segments::parse("Tên: {{a}}").read(raw).unwrap();
        assert_eq!(&raw[found[0].start..found[0].end], "Hệ thô\u{301}ng A");
        assert_eq!(found[0].value, "Hệ thống A");
    }

    #[test]
    fn replaces_project_names_but_not_parts_of_words() {
        let everywhere = Everywhere::new(
            [
                ("ma", "HT"),
                ("don_vi", "Bệnh viện An Tâm"),
                ("ten", "An Tâm"),
            ]
            .into_iter(),
        );
        let show = |text: &str| Segments::new(everywhere.split(text)).show();
        assert_eq!(
            show("HTTP của BỆNH VIỆN AN TÂM, mã HT-01, An  Tâm"),
            "HTTP của {{don_vi}}, mã {{ma}}-01, {{ten}}"
        );
        assert!(matches!(
            &everywhere.split("BỆNH VIỆN AN TÂM")[..],
            [Segment::Field { upper: true, .. }]
        ));
        assert!(matches!(
            &everywhere.split("HT")[..],
            [Segment::Field { upper: false, .. }]
        ));
    }
}
