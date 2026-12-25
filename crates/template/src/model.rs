//! Shared model for Word and Excel. Labelling, matching and self-checks only work on this model,
//! so they do not need to know the original file type.

use std::{fmt, sync::Arc};

use serde::{Deserialize, Serialize};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::xlsx::number::Format;

/// The sample cannot be used. The message can be shown to the user as is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateError(String);

impl TemplateError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TemplateError {}

pub type Result<T> = std::result::Result<T, TemplateError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Docx,
    Xlsx,
}

/// A paragraph in Word, or the content of a cell in Excel.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Paragraph {
    pub id: String,
    pub text: String,
    /// Short description of the look: style name, list type, bold. Tells headings from content.
    pub look: String,
    /// Heading level, 1 is the top level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<List>,
    /// What Word counts in front of it, such as "2.1." or "a)". It is no part of the text.
    #[serde(skip)]
    pub number: Option<String>,
    pub bold: bool,
    /// Content that is not text, such as a picture or an Excel formula.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed: Option<Fixed>,
    /// The formula of an Excel cell. `text` is its last result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// No program has computed the formula yet, so that the file does not say what comes out.
    #[serde(skip)]
    pub pending: bool,
    /// How an Excel cell shows the number or date it holds.
    #[serde(skip)]
    pub(crate) format: Option<Arc<Format>>,
    /// For footnotes: the paragraph the note is attached to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct List {
    pub kind: ListKind,
    /// 0 is outermost.
    pub level: usize,
    /// Items with the same id are numbered consecutively.
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ListKind {
    Bullet,
    Number,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fixed {
    Image,
    TextBox,
    Contents,
    Formula,
    Other,
}

impl Fixed {
    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "hình",
            Self::TextBox => "khung chữ",
            Self::Contents => "mục lục",
            Self::Formula => "công thức",
            Self::Other => "đối tượng nhúng",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub id: String,
    pub items: Vec<Item>,
    /// How many columns and rows a merged Excel cell covers.
    pub columns: u32,
    pub rows: u32,
    /// How many columns a Word cell takes. Those that it covers do not exist.
    #[serde(skip)]
    pub span: u32,
    /// It is hidden by a merged cell that begins above it.
    #[serde(skip)]
    pub covered: bool,
}

impl Cell {
    pub fn new(id: String, items: Vec<Item>) -> Self {
        Self {
            id,
            items,
            columns: 1,
            rows: 1,
            span: 1,
            covered: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    pub cells: Vec<Cell>,
    /// How deep it lies in groups of rows that Excel can fold. 0 is outermost.
    #[serde(skip)]
    pub level: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Table {
    pub id: String,
    /// Always `Item::Row`, so that a range of rows is handled like any other range of items.
    pub rows: Vec<Item>,
    /// Whether Excel hides this sheet.
    #[serde(skip)]
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Item {
    Paragraph(Paragraph),
    Table(Table),
    Row(Row),
}

impl Item {
    pub fn id(&self) -> &str {
        match self {
            Self::Paragraph(paragraph) => &paragraph.id,
            Self::Table(table) => &table.id,
            Self::Row(row) => &row.id,
        }
    }

    pub fn paragraph(&self) -> Option<&Paragraph> {
        match self {
            Self::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        }
    }

    pub fn is_blank(&self) -> bool {
        match self {
            Self::Paragraph(paragraph) => paragraph.is_blank(),
            Self::Table(_) => false,
            Self::Row(row) => row.cells.iter().all(Cell::is_blank),
        }
    }

    /// The text in one line, for messages.
    pub fn plain(&self) -> String {
        match self {
            Self::Paragraph(paragraph) => paragraph.plain(),
            Self::Table(table) => join(table.rows.iter().map(Item::plain), " // "),
            Self::Row(row) => join(row.cells.iter().map(Cell::plain), " | "),
        }
    }
}

impl Paragraph {
    pub fn is_blank(&self) -> bool {
        self.fixed.is_none() && clean(&self.text).is_empty()
    }

    pub fn plain(&self) -> String {
        match self.fixed {
            Some(fixed) => format!("({})", fixed.label()),
            None => clean(&self.text),
        }
    }
}

impl Cell {
    pub fn is_blank(&self) -> bool {
        self.items.iter().all(Item::is_blank)
    }

    pub fn plain(&self) -> String {
        join(
            self.items
                .iter()
                .map(Item::plain)
                .filter(|text| !text.is_empty()),
            " ⏎ ",
        )
    }
}

fn join(texts: impl Iterator<Item = String>, separator: &str) -> String {
    texts.collect::<Vec<_>>().join(separator)
}

/// All paragraphs in document order, including those inside tables.
pub fn paragraphs(items: &[Item]) -> Vec<&Paragraph> {
    fn collect<'a>(items: &'a [Item], out: &mut Vec<&'a Paragraph>) {
        for item in items {
            match item {
                Item::Paragraph(paragraph) => out.push(paragraph),
                Item::Table(table) => collect(&table.rows, out),
                Item::Row(row) => row.cells.iter().for_each(|cell| collect(&cell.items, out)),
            }
        }
    }
    let mut out = Vec::new();
    collect(items, &mut out);
    out
}

/// A continuous flow of content: body, header, footer, text box, or a sheet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub id: String,
    pub title: String,
    pub items: Vec<Item>,
    /// Notes for people and agents, e.g. that the sheet has a chart.
    pub notes: Vec<String>,
}

/// A sample split into items with ids.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outline {
    pub kind: Kind,
    pub parts: Vec<Part>,
    /// Things about the sample the user should know.
    pub warnings: Vec<String>,
}

/// Text normalised for comparison, with the way back to the original.
#[derive(Default)]
pub struct CleanText {
    pub text: String,
    /// For every byte of `text`: where the original character starts and ends.
    origins: Vec<(usize, usize)>,
}

impl CleanText {
    /// The part of the original that a range of `text` came from.
    pub fn original(&self, start: usize, end: usize) -> (usize, usize) {
        if start < end {
            return (self.origins[start].0, self.origins[end - 1].1);
        }
        let at = if start > 0 {
            self.origins[start - 1].1
        } else {
            0
        };
        (at, at)
    }

    fn push(&mut self, char: char, origin: (usize, usize)) {
        self.text.push(char);
        self.origins.resize(self.text.len(), origin);
    }
}

/// Normalises text for comparison: composed Unicode, collapsed whitespace, no invisible characters.
/// Keeps the original positions so that edits hit the right place in the file.
pub fn clean_with_origins(raw: &str) -> CleanText {
    let mut out = CleanText::default();
    // Whitespace is held back until something follows it. Line breaks win over other whitespace.
    let mut gap: Option<(usize, usize, usize)> = None;
    let mut chars = raw.char_indices().peekable();
    while let Some((start, char)) = chars.next() {
        let mut end = start + char.len_utf8();
        while let Some(&(at, mark)) = chars.peek()
            && is_combining_mark(mark)
        {
            end = at + mark.len_utf8();
            chars.next();
        }
        let single = end == start + char.len_utf8();
        if single && matches!(char, '\u{200b}' | '\u{ad}' | '\u{feff}' | '\u{2060}') {
            continue;
        }
        if single && char.is_whitespace() {
            let (from, _, lines) = gap.unwrap_or((start, end, 0));
            gap = Some((from, end, lines + usize::from(char == '\n')));
            continue;
        }
        if let Some((from, to, lines)) = gap.take()
            && !out.text.is_empty()
        {
            for _ in 0..lines.max(1) {
                out.push(if lines > 0 { '\n' } else { ' ' }, (from, to));
            }
        }
        for composed in raw[start..end].nfc() {
            out.push(composed, (start, end));
        }
    }
    out
}

pub fn clean(raw: &str) -> String {
    clean_with_origins(raw).text
}

/// Looser comparison: real samples are inconsistent about case and trailing punctuation.
pub fn loose(text: &str) -> String {
    let words = clean(text).to_lowercase();
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    line.trim_end_matches(is_trailing).to_string()
}

pub fn is_trailing(char: char) -> bool {
    char.is_whitespace() || matches!(char, ':' | '.' | ';' | ',')
}

pub fn shorten(text: &str, max: usize) -> String {
    let line = text
        .split('\n')
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ⏎ ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_text_and_remembers_positions() {
        // "ầ" typed as three characters, a zero-width space, a non-breaking space and line breaks.
        let raw = "  Ca\u{302}\u{300}n\u{200b} \u{a0}thơ \n x ";
        let clean = clean_with_origins(raw);
        assert_eq!(clean.text, "Cần thơ\nx");
        let at = clean.text.find("ần").unwrap();
        let (start, end) = clean.original(at, at + "ần".len());
        assert_eq!(&raw[start..end], "a\u{302}\u{300}n");
        assert_eq!(clean.original(0, 0), (0, 0));
    }

    #[test]
    fn compares_loosely() {
        assert_eq!(loose("Tác  nhân :"), loose("TÁC NHÂN"));
        assert_ne!(loose("Tác nhân"), loose("Tác nhân A"));
        assert_eq!(shorten("một hai ba", 7), "một ha…");
    }
}
