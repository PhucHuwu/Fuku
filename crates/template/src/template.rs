//! A finished template and the content that goes into it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    compile::{Compiled, FieldInfo},
    model::Kind,
    tags::Delimiters,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    /// A normal .docx or .xlsx file with tags in it.
    pub file: Vec<u8>,
    pub manifest: Manifest,
}

/// Describes a template file: which fields it has and what goes into each of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub kind: Kind,
    pub delimiters: Delimiters,
    pub fields: Vec<FieldInfo>,
    pub repeats: Vec<RepeatSpec>,
    /// The sheets of an Excel file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<SheetSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetSpec {
    /// Its name in the template file.
    pub tab: String,
    /// Its name in new documents, which can contain tags.
    pub name: String,
    /// The innermost repeat that copies this sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepeatSpec {
    pub name: String,
    pub label: String,
    /// Enclosing repeats, outermost first.
    pub scope: Vec<String>,
    /// Numbered lists that belong to this repeat: each instance starts again from 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_lists: Vec<String>,
    /// Columns such as "B:B" in which neighbouring rows of an Excel file are merged when they have the same value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merged: Vec<String>,
    /// Running numbers in formulas of an Excel file start again in every instance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub restarts: bool,
}

impl Manifest {
    pub(crate) fn new(compiled: &Compiled, kind: Kind, delimiters: Delimiters) -> Self {
        let mut manifest = Self {
            version: 1,
            kind,
            delimiters,
            fields: compiled.fields.clone(),
            repeats: Vec::new(),
            sheets: Vec::new(),
        };
        for repeat in &compiled.repeats {
            // One list can fill several places.
            if manifest.repeat(&repeat.name).is_none() {
                manifest.repeats.push(RepeatSpec {
                    name: repeat.name.clone(),
                    label: repeat.label.clone(),
                    scope: repeat.scope.clone(),
                    own_lists: Vec::new(),
                    merged: Vec::new(),
                    restarts: false,
                });
            }
        }
        manifest
    }

    pub(crate) fn repeat(&mut self, name: &str) -> Option<&mut RepeatSpec> {
        self.repeats.iter_mut().find(|repeat| repeat.name == name)
    }
}

/// What to fill into a template: field → value, repeat → list.
pub type Data = BTreeMap<String, Value>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Text(String),
    Content(Vec<ContentBlock>),
    List(Vec<Data>),
}

/// A paragraph inside a free-form content area.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentBlock {
    pub kind: BlockKind,
    /// Indent level, 0 is outermost.
    #[serde(default)]
    pub level: usize,
    /// This numbered item opens a new list that starts again from 1.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub restart: bool,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    Text,
    Title,
    Bullet,
    Number,
}

impl ContentBlock {
    pub fn text(text: impl Into<String>) -> Self {
        Self::new(BlockKind::Text, 0, text)
    }

    pub fn new(kind: BlockKind, level: usize, text: impl Into<String>) -> Self {
        Self {
            kind,
            level,
            restart: false,
            text: text.into(),
        }
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl Value {
    /// The value as one string, for places inside a sentence or cell.
    pub fn to_text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Content(blocks) => blocks
                .iter()
                .map(|block| block.text.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            Self::List(_) => String::new(),
        }
    }

    /// The value as paragraphs.
    pub fn to_blocks(&self) -> Vec<ContentBlock> {
        match self {
            Self::Text(text) => text
                .lines()
                .filter(|line| !line.is_empty())
                .map(ContentBlock::text)
                .collect(),
            Self::Content(blocks) => blocks.clone(),
            Self::List(_) => Vec::new(),
        }
    }

    pub fn entries(&self) -> &[Data] {
        match self {
            Self::List(entries) => entries,
            _ => &[],
        }
    }
}

/// Finds a value in the innermost scope that has it.
pub(crate) fn lookup<'a>(name: &str, scopes: &[&'a Data]) -> Option<&'a Value> {
    scopes.iter().rev().find_map(|scope| scope.get(name))
}

/// Drops control characters that XML forbids; a single one makes Office report a corrupt file.
pub(crate) fn printable(text: &str) -> String {
    let allowed = |char: &char| matches!(char, '\t' | '\n' | '\u{20}'..='\u{fffd}' | '\u{10000}'..);
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(allowed)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_reads_naturally_as_json() {
        let json = r#"{"mo_ta":[{"kind":"bullet","text":"Một"}],"ten":"A","uc":[{"ma":"UC1"},{"ma":"UC2"}],"trong":[]}"#;
        let data: Data = serde_json::from_str(json).unwrap();
        assert_eq!(
            data["mo_ta"],
            Value::Content(vec![ContentBlock::new(BlockKind::Bullet, 0, "Một")])
        );
        assert_eq!(data["uc"].entries().len(), 2);
        assert!(data["trong"].to_blocks().is_empty() && data["trong"].entries().is_empty());
        assert_eq!(printable("a\u{0}\u{7}\r\nb\u{fffe}😀"), "a\nb😀");
    }
}
