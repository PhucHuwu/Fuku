//! Tag syntax inside templates. People see and edit these tags when they open a template in Word or Excel:
//!
//! - `«ten_du_an»`: a single value
//! - `«ten_du_an:hoa»`: the same value in ALL CAPS
//! - `«mo_ta»` `«mo_ta:gach»`: sample paragraphs of a content area: plain, bulleted, numbered...
//! - `«#use_case»` `«/use_case»`: start and end of a repeat

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{
    model::{ListKind, Result, TemplateError},
    template::BlockKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    Open,
    Close,
    Field,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub kind: TagKind,
    pub name: String,
    pub variant: String,
    /// Position in the string.
    pub start: usize,
    pub end: usize,
}

/// The pair of characters around a tag.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delimiters(pub String, pub String);

const CHOICES: [(&str, &str); 3] = [("«", "»"), ("⟦", "⟧"), ("{{", "}}")];

/// Reads and writes tags with one pair of delimiters.
pub struct Tags {
    pub delimiters: Delimiters,
    pattern: Regex,
}

impl Tags {
    pub fn new(delimiters: Delimiters) -> Self {
        let Delimiters(start, end) = &delimiters;
        let pattern = format!(
            r"{}\s*([#/]?)\s*([a-z][a-z0-9_]*)(?::([a-z0-9]+))?\s*{}",
            regex::escape(start),
            regex::escape(end)
        );
        Self {
            pattern: Regex::new(&pattern).expect("escaped delimiters are a valid expression"),
            delimiters,
        }
    }

    /// Picks a pair of delimiters that the text of the sample does not use.
    pub fn for_sample(text: &str) -> Result<Self> {
        let unused = |(start, end): &(&str, &str)| !text.contains(start) && !text.contains(end);
        let (start, end) = CHOICES.into_iter().find(unused).ok_or_else(|| {
            TemplateError::new(
                "File mẫu đã dùng hết các ký hiệu «», ⟦⟧ và {{}} nên không đánh dấu chỗ điền được.",
            )
        })?;
        Ok(Self::new(Delimiters(start.into(), end.into())))
    }

    pub fn write(&self, kind: TagKind, name: &str, variant: &str) -> String {
        let Delimiters(start, end) = &self.delimiters;
        let mark = match kind {
            TagKind::Open => "#",
            TagKind::Close => "/",
            TagKind::Field => "",
        };
        let separator = if variant.is_empty() { "" } else { ":" };
        format!("{start}{mark}{name}{separator}{variant}{end}")
    }

    pub fn read(&self, text: &str) -> Vec<Tag> {
        let tags = self.pattern.captures_iter(text).map(|found| Tag {
            kind: match &found[1] {
                "#" => TagKind::Open,
                "/" => TagKind::Close,
                _ => TagKind::Field,
            },
            name: found[2].into(),
            variant: found
                .get(3)
                .map_or(String::new(), |variant| variant.as_str().into()),
            start: found.get_match().start(),
            end: found.get_match().end(),
        });
        tags.collect()
    }

    /// The tag when the whole string is exactly one tag.
    pub fn only(&self, text: &str) -> Option<Tag> {
        let mut tags = self.read(text);
        let tag = tags.pop()?;
        (tags.is_empty()
            && text[..tag.start].trim().is_empty()
            && text[tag.end..].trim().is_empty())
        .then_some(tag)
    }
}

pub const UPPER: &str = "hoa";

/// The look of a paragraph in a content area: "" is plain, then "dam", "gach", "gach2", "so", "so2"...
pub fn variant_of(kind: BlockKind, level: usize) -> String {
    let family = match kind {
        BlockKind::Text => return String::new(),
        BlockKind::Title => return "dam".into(),
        BlockKind::Bullet => "gach",
        BlockKind::Number => "so",
    };
    if level == 0 {
        family.into()
    } else {
        format!("{family}{}", level + 1)
    }
}

/// The closest look the template offers when new content uses one the sample does not have.
pub fn nearest_variant<'a>(kind: BlockKind, level: usize, available: &[&'a str]) -> &'a str {
    let split = |variant: &str| {
        let family = variant
            .trim_end_matches(|char: char| char.is_ascii_digit())
            .to_string();
        let level = variant[family.len()..].parse::<usize>().unwrap_or(1);
        (family, level)
    };
    let (family, level) = split(&variant_of(kind, level));
    let same = available
        .iter()
        .filter(|variant| split(variant).0 == family)
        .min_by_key(|variant| split(variant).1.abs_diff(level));
    same.or_else(|| available.iter().find(|variant| variant.is_empty()))
        .unwrap_or(&available[0])
}

/// The variant shows bullets or numbers by itself.
pub fn list_of(variant: &str) -> Option<ListKind> {
    match variant.trim_end_matches(|char: char| char.is_ascii_digit()) {
        "gach" => Some(ListKind::Bullet),
        "so" => Some(ListKind::Number),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_it_reads() {
        for delimiters in ["", "«", "« ⟧"] {
            let tags = Tags::for_sample(delimiters).unwrap();
            let text = format!(
                "a {} b {}",
                tags.write(TagKind::Open, "use_case", ""),
                tags.write(TagKind::Field, "ten", UPPER)
            );
            let found: Vec<_> = tags
                .read(&text)
                .into_iter()
                .map(|tag| (tag.kind, tag.name, tag.variant))
                .collect();
            assert_eq!(
                found,
                [
                    (TagKind::Open, "use_case".into(), String::new()),
                    (TagKind::Field, "ten".into(), UPPER.into())
                ]
            );
            assert!(tags.only(&text).is_none());
            assert_eq!(
                tags.only(&format!(" {} ", tags.write(TagKind::Close, "x", "")))
                    .unwrap()
                    .kind,
                TagKind::Close
            );
        }
        assert!(Tags::for_sample("« ⟦ {{").is_err());
    }

    #[test]
    fn picks_the_closest_look() {
        assert_eq!(
            nearest_variant(BlockKind::Bullet, 2, &["", "gach", "gach2", "so"]),
            "gach2"
        );
        assert_eq!(nearest_variant(BlockKind::Number, 0, &["gach", ""]), "");
        assert_eq!(
            nearest_variant(BlockKind::Number, 0, &["gach", "dam"]),
            "gach"
        );
        assert_eq!(nearest_variant(BlockKind::Text, 0, &["dam", ""]), "");
    }
}
