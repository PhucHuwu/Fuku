//! What the parts of a document are for, whatever kind of file it becomes.

use std::sync::LazyLock;

use regex::Regex;

use crate::markdown::{Block, Span, plain};

/// Longer paragraphs above the title are text, not a motto. In characters.
const LONGEST_ABOVE: usize = 120;

/// Headings that bring their number, such as "II. Nội dung", "Điều 3" or "2.1 Phạm vi".
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?i:phần|chương|mục|điều|bài) (?:\d+|[IVXLC]+)\b|(?:\d+|[IVXLC]+|[A-Z])[.)] |\d+(?:\.\d+)+\.? )",
    )
    .unwrap()
});

/// How a document begins, and how deep its chapters are.
pub(crate) struct Frame {
    /// How many paragraphs stand above the title.
    pub above: usize,
    /// 1 when the first heading is the title. The chapters are one level below it then.
    pub shift: usize,
    /// Whether the chapters still need numbers.
    pub numbered: bool,
}

impl Frame {
    pub(crate) fn of(blocks: &[Block]) -> Self {
        // A single heading at the top is the title.
        let top = |block: &&Block| matches!(block, Block::Heading(1, _));
        let tops = blocks.iter().filter(top).count();
        // Official papers have the motto of the country or the name of the office above it.
        let above = |block: &&Block| matches!(block, Block::Paragraph(spans) if plain(spans).chars().count() < LONGEST_ABOVE);
        let above = blocks.iter().take_while(above).count();
        let titled = tops == 1 && blocks.get(above).as_ref().is_some_and(top);
        let shift = usize::from(titled);
        // A template of the user may number its chapters in its own way, such as "II." or "Điều 3".
        let chapters = blocks.iter().filter_map(|block| match block {
            Block::Heading(level, spans) if *level == shift + 1 => Some(plain(spans)),
            _ => None,
        });
        let (own, all) = chapters.fold((0, 0), |(own, all), text| {
            (own + usize::from(NUMBERED.is_match(&text)), all + 1)
        });
        Self {
            above: if titled { above } else { 0 },
            shift,
            numbered: own * 2 <= all,
        }
    }
}

/// A line in italics right below a picture.
pub(crate) fn is_caption(block: &Block) -> bool {
    matches!(block, Block::Paragraph(spans) if !spans.is_empty() && spans.iter().all(|span| span.italic))
}

/// Such as "(Ký, ghi rõ họ tên)".
pub(crate) fn is_signature(text: &str) -> bool {
    text.to_lowercase().starts_with("(ký")
}

/// Whether a table is the end of a paper that people sign.
pub(crate) fn signed(rows: &[Vec<Vec<Span>>]) -> bool {
    let signs = |row: &Vec<Vec<Span>>| row.iter().all(|cell| is_signature(plain(cell).trim()));
    rows.iter().skip(1).any(|row| !row.is_empty() && signs(row))
}
