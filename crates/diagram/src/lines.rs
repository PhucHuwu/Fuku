//! What all diagrams have in common in the way they are written.

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization as _;

use crate::{
    Result,
    canvas::{Canvas, INK, Point},
    text::Font,
};

pub const NAME: Font = Font::new(13.0, true);
pub const TEXT: Font = Font::new(13.0, false);
pub const SMALL: Font = Font::new(12.0, false);
/// Between two lines of text.
pub const STEP: f32 = 15.5;

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// How names are compared.
pub fn same(name: &str) -> String {
    SPACES
        .replace_all(name.trim(), " ")
        .nfc()
        .collect::<String>()
        .to_lowercase()
}

/// Hands on every line that says something, without the mark of a list. Mistakes are told with their line.
pub fn each(text: &str, mut read: impl FnMut(&str) -> Result<()>) -> Result<()> {
    for (index, line) in text.nfc().collect::<String>().lines().enumerate() {
        let line = line.trim();
        let line = line
            .strip_prefix(['-', '*', '•'])
            .filter(|rest| rest.starts_with(' '))
            .unwrap_or(line)
            .trim();
        if line.is_empty() {
            continue;
        }
        if line.contains("[[") {
            return Err(format!(
                "Dòng {}: không ghi nguồn trong sơ đồ. Hãy ghi nguồn ở bảng hoặc đoạn văn bên dưới.",
                index + 1
            ));
        }
        read(line).map_err(|problem| format!("Dòng {}: {problem}", index + 1))?;
    }
    Ok(())
}

/// A name in the first line, and what belongs under it: how deep each part is, from 1, and its text. Numbers before the
/// text tell the depth, or else how far a line is moved in. `check` is asked with a line, its depth, and the one before.
pub fn outline(
    text: &str,
    numbers: &Regex,
    mut check: impl FnMut(&str, usize, usize) -> Result<()>,
) -> Result<(String, Vec<(usize, String)>)> {
    let text: String = text.nfc().collect();
    let indents = text.lines().filter(|line| !line.trim().is_empty());
    let indents: Vec<usize> = indents
        .map(|line| {
            let space = line.chars().take_while(|char| char.is_whitespace());
            space.map(|char| if char == '\t' { 4 } else { 1 }).sum()
        })
        .collect();
    let mut name = String::new();
    let mut parts: Vec<(usize, String)> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut at = 0;
    each(&text, |line| {
        let indent = indents.get(at).copied().unwrap_or_default();
        at += 1;
        if name.is_empty() {
            name = line.trim_end_matches(':').into();
            return Ok(());
        }
        while open.last().is_some_and(|last| *last >= indent) {
            open.pop();
        }
        open.push(indent);
        let number = numbers.find(line).map_or("", |found| found.as_str());
        let count = number
            .split('.')
            .filter(|part| !part.trim().is_empty())
            .count();
        let depth = if count > 0 { count } else { open.len() };
        check(line, depth, parts.last().map_or(0, |last| last.0))?;
        parts.push((depth, line.into()));
        Ok(())
    })?;
    Ok((name, parts))
}

/// Text in several lines, and the room it takes.
#[derive(Clone, Debug, Default)]
pub struct Label {
    pub lines: Vec<String>,
    pub size: (f32, f32),
}

impl Label {
    pub fn new(font: Font, text: &str, widest: f32) -> Self {
        let lines = font.wrap(text, widest);
        let width = lines.iter().map(|line| font.width(line));
        let size = (width.fold(0.0, f32::max), lines.len() as f32 * STEP);
        Self { lines, size }
    }

    /// The label of a line, with a little air around it.
    pub fn on_line(text: &str) -> Self {
        let mut label = Self::new(SMALL, text, 120.0);
        if !label.lines.is_empty() {
            label.size.0 += 6.0;
            label.size.1 += 3.0;
        }
        label
    }

    pub fn draw(&self, canvas: &mut Canvas, font: Font, (x, y): Point) {
        let top = y - (self.lines.len() as f32 - 1.0) * STEP / 2.0;
        for (index, line) in self.lines.iter().enumerate() {
            canvas.text(font, line, (x, top + index as f32 * STEP), INK);
        }
    }

    /// Hides the line it belongs to.
    pub fn draw_on_line(&self, canvas: &mut Canvas, middle: Point) {
        if !self.lines.is_empty() {
            canvas.blank(middle, self.size.0, self.size.1);
            self.draw(canvas, SMALL, middle);
        }
    }
}
