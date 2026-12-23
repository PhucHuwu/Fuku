//! Reads the Markdown of a document into blocks that can be written to Word or Excel.

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::{Citation, Files, documents::CITATION, files::unit};

/// Language of the code blocks that are shown as a diagram.
const USE_CASES: &str = "usecase";

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(usize, Vec<Span>),
    Paragraph(Vec<Span>),
    List {
        /// Number of the first item, for numbered lists.
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    /// The first row is the header.
    Table(Vec<Vec<Vec<Span>>>),
    Code(String),
    /// Text that a use case diagram is drawn from.
    Diagram(String),
    Quote(Vec<Block>),
    Contents,
    PageBreak,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    /// May contain line breaks.
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

pub struct Parsed {
    pub blocks: Vec<Block>,
    /// Cited files. The first one is number 1 in the text.
    pub sources: Vec<String>,
}

pub fn parse(text: &str, files: &Files) -> Parsed {
    let mut sources: Vec<String> = Vec::new();
    let text = CITATION.replace_all(text, |found: &regex::Captures| {
        let Citation { path, first, last } = Citation::from(found);
        let index = sources
            .iter()
            .position(|known| *known == path)
            .unwrap_or_else(|| {
                sources.push(path.clone());
                sources.len() - 1
            });
        let unit = files.read(&path).map_or("đoạn", |reading| unit(&reading));
        let range = if last > first {
            format!("{first}–{last}")
        } else {
            first.to_string()
        };
        // Escaped, or it could be taken for a link.
        format!("\\[{}, {unit} {range}\\]", index + 1)
    });
    let mut events = Parser::new_ext(&text, options());
    Parsed {
        blocks: blocks(&mut events),
        sources,
    }
}

fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH
}

/// The use case diagrams of a document.
pub fn diagrams(text: &str) -> Vec<String> {
    fn collect(blocks: Vec<Block>, found: &mut Vec<String>) {
        for block in blocks {
            match block {
                Block::Diagram(text) => found.push(text),
                Block::Quote(blocks) => collect(blocks, found),
                Block::List { items, .. } => {
                    items.into_iter().for_each(|item| collect(item, found));
                }
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    collect(blocks(&mut Parser::new_ext(text, options())), &mut found);
    found
}

/// Reads until the end of the element that surrounds the blocks.
fn blocks(events: &mut Parser) -> Vec<Block> {
    let mut found = Vec::new();
    // Text of short list items comes without a paragraph around it.
    let mut loose = Writer::default();
    while let Some(event) = events.next() {
        let block = match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    let spans = spans(events);
                    if plain(&spans).trim().eq_ignore_ascii_case("[toc]") {
                        Some(Block::Contents)
                    } else {
                        Some(Block::Paragraph(spans))
                    }
                }
                Tag::Heading { level, .. } => Some(Block::Heading(depth(level), spans(events))),
                Tag::List(start) => Some(list(events, start)),
                Tag::Table(_) => Some(table(events)),
                Tag::CodeBlock(kind) => Some(code(events, &kind)),
                Tag::BlockQuote(_) => Some(Block::Quote(blocks(events))),
                Tag::HtmlBlock => {
                    blocks(events);
                    None
                }
                inline => {
                    loose.start(&inline);
                    continue;
                }
            },
            Event::Rule => Some(Block::PageBreak),
            Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            ) => {
                loose.end(&event);
                continue;
            }
            Event::End(_) => break,
            event => {
                loose.write(event);
                continue;
            }
        };
        if !loose.spans.is_empty() {
            found.push(Block::Paragraph(std::mem::take(&mut loose.spans)));
        }
        found.extend(block);
    }
    if !loose.spans.is_empty() {
        found.push(Block::Paragraph(loose.spans));
    }
    found
}

fn depth(level: HeadingLevel) -> usize {
    level as usize
}

fn list(events: &mut Parser, start: Option<u64>) -> Block {
    let mut items = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Item) => items.push(blocks(events)),
            Event::End(TagEnd::List(_)) => break,
            _ => {}
        }
    }
    Block::List { start, items }
}

fn table(events: &mut Parser) -> Block {
    let mut rows = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::TableHead | Tag::TableRow) => rows.push(Vec::new()),
            Event::Start(Tag::TableCell) => {
                let cell = spans(events);
                if let Some(row) = rows.last_mut() {
                    row.push(cell);
                }
            }
            Event::End(TagEnd::Table) => break,
            _ => {}
        }
    }
    Block::Table(rows)
}

fn code(events: &mut Parser, kind: &CodeBlockKind) -> Block {
    let mut text = String::new();
    for event in events {
        match event {
            Event::Text(part) => text.push_str(&part),
            Event::End(TagEnd::CodeBlock) => break,
            _ => {}
        }
    }
    let text = text.trim_end().to_string();
    match kind {
        CodeBlockKind::Fenced(language) if &**language == USE_CASES => Block::Diagram(text),
        _ => Block::Code(text),
    }
}

fn spans(events: &mut Parser) -> Vec<Span> {
    let mut writer = Writer::default();
    for event in events {
        match event {
            Event::Start(tag) => writer.start(&tag),
            Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            ) => writer.end(&event),
            Event::End(_) => break,
            event => writer.write(event),
        }
    }
    writer.spans
}

#[derive(Default)]
struct Writer {
    spans: Vec<Span>,
    style: Span,
}

impl Writer {
    fn start(&mut self, tag: &Tag) {
        self.switch(tag.to_end(), true);
    }

    fn end(&mut self, event: &Event) {
        if let Event::End(tag) = event {
            self.switch(*tag, false);
        }
    }

    fn switch(&mut self, tag: TagEnd, on: bool) {
        match tag {
            TagEnd::Strong => self.style.bold = on,
            TagEnd::Emphasis => self.style.italic = on,
            TagEnd::Strikethrough => self.style.strike = on,
            _ => {}
        }
    }

    fn write(&mut self, event: Event) {
        match event {
            Event::Text(text) => self.push(&text, false),
            Event::Code(text) => self.push(&text, true),
            Event::SoftBreak => self.push(" ", false),
            Event::HardBreak => self.push("\n", false),
            Event::InlineHtml(tag) if tag.to_lowercase().starts_with("<br") => {
                self.push("\n", false)
            }
            _ => {}
        }
    }

    fn push(&mut self, text: &str, code: bool) {
        let style = Span {
            code,
            ..self.style.clone()
        };
        match self.spans.last_mut() {
            Some(last)
                if Span {
                    text: String::new(),
                    ..last.clone()
                } == style =>
            {
                last.text.push_str(text)
            }
            _ => self.spans.push(Span {
                text: text.into(),
                ..style
            }),
        }
    }
}

pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|span| &span.text[..]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_the_agent_may_write_is_understood() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.ts"), "x\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "# Tên\n\n[TOC]\n\nMột **đậm** và `mã` [[a.ts:1]] [[b.docx:2-3]] [[a.ts:1]].\n\n1. Bước\n   - con\n2. Hai\n\n| A | B |\n|---|---|\n| 1<br>2 | *x* |\n\n---\n\n```\ncode\n```\n";
        let Parsed { blocks, sources } = parse(text, &files);
        assert_eq!(sources, ["a.ts", "b.docx"]);
        let span = |text: &str| Span {
            text: text.into(),
            ..Span::default()
        };
        assert_eq!(blocks[0], Block::Heading(1, vec![span("Tên")]));
        assert_eq!(blocks[1], Block::Contents);
        let Block::Paragraph(spans) = &blocks[2] else {
            panic!("{blocks:?}")
        };
        assert!(spans[1].bold && spans[3].code);
        assert_eq!(
            plain(spans),
            "Một đậm và mã [1, dòng 1] [2, đoạn 2–3] [1, dòng 1]."
        );
        let Block::List {
            start: Some(1),
            items,
        } = &blocks[3]
        else {
            panic!("{blocks:?}")
        };
        assert_eq!(items[0][0], Block::Paragraph(vec![span("Bước")]));
        assert!(matches!(&items[0][1], Block::List { start: None, .. }));
        let Block::Table(rows) = &blocks[4] else {
            panic!("{blocks:?}")
        };
        assert_eq!(
            (plain(&rows[0][1]), plain(&rows[1][0])),
            ("B".into(), "1\n2".into())
        );
        assert_eq!(blocks[5..], [Block::PageBreak, Block::Code("code".into())]);
        let text = "```usecase\nA -> UC01\n```\n\n1. x\n   ```usecase\n   B -> UC02\n   ```\n";
        assert_eq!(diagrams(text), ["A -> UC01", "B -> UC02"]);
    }
}
