//! Reads the Markdown of a document into blocks that can be written to Word or Excel.

use std::{borrow::Cow, collections::BTreeMap, sync::LazyLock};

use pulldown_cmark::{
    CodeBlockKind, Event, HeadingLevel, OffsetIter, Options, Parser, Tag, TagEnd,
};
use regex::Regex;

use crate::{Citation, Files, documents::CITATION, files::whereabouts};

/// The kind and the text of a diagram.
pub type Drawing = (&'static str, String);

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(usize, Vec<Span>),
    Paragraph(Vec<Span>),
    List {
        /// Number of the first item, for numbered lists.
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    /// The first row is mostly the header, see `grid`.
    Table(Vec<Vec<Vec<Span>>>),
    /// A numbered list right below a table with nothing but two names of columns. It is one table with a row for each
    /// step, as the cells of Markdown have no room for the paragraphs, lists and code that a step may need.
    Steps {
        head: Vec<Vec<Span>>,
        /// Number of the first step.
        start: u64,
        items: Vec<Vec<Block>>,
    },
    Code(String),
    Diagram(Drawing),
    /// A picture of the project, on a line of its own.
    Picture {
        path: String,
        /// What it shows, in words.
        text: String,
    },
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
    /// The first and the last line that it was read from, if somebody wants to know.
    pub lines: Option<Lines>,
}

/// The first and the last one, from 1.
pub type Lines = (usize, usize);

pub struct Parsed {
    pub blocks: Vec<Block>,
    /// Cited files. The first one is number 1 in the text.
    pub sources: Vec<String>,
    /// What stands in the text for each citation.
    pub labels: BTreeMap<String, Citation>,
    /// Where diagrams, pictures and code stand, in their order.
    pub places: Vec<Lines>,
}

pub fn parse(text: &str, files: &Files) -> Parsed {
    read(text, files, false)
}

/// The same, but every span knows its lines.
pub fn traced(text: &str, files: &Files) -> Parsed {
    read(text, files, true)
}

fn read(text: &str, files: &Files, traced: bool) -> Parsed {
    let mut sources: Vec<String> = Vec::new();
    let mut labels = BTreeMap::new();
    let text = CITATION.replace_all(text, |found: &regex::Captures| {
        let Citation { path, first, last } = Citation::from(found);
        let index = sources
            .iter()
            .position(|known| *known == path)
            .unwrap_or_else(|| {
                sources.push(path.clone());
                sources.len() - 1
            });
        let place = whereabouts(files.read(&path).ok().as_deref(), first, last);
        let number = index + 1;
        let citation = Citation { path, first, last };
        labels.insert(format!("[{number}, {place}]"), citation);
        // Escaped, or it could be taken for a link. The name of a sheet must not end a cell either.
        format!("\\[{number}, {}\\]", place.replace('|', "\\|"))
    });
    let text = linked(&text);
    let mut events = Events::of(&text, traced);
    Parsed {
        blocks: blocks(&mut events),
        sources,
        labels,
        places: events.places,
    }
}

/// A text without its citations. A column of a table that held nothing else goes with them.
pub fn without_sources(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let table = |line: &&str| line.trim_start().starts_with('|');
    let groups = lines.chunk_by(|before, after| table(before) == table(after));
    let written = groups.map(|lines| match lines.first() {
        Some(line) if table(line) => table_without_sources(lines),
        _ => CITATIONS.replace_all(&lines.join("\n"), "").into_owned(),
    });
    written.collect::<Vec<_>>().join("\n")
}

fn table_without_sources(lines: &[&str]) -> String {
    let rows: Vec<Vec<&str>> = lines.iter().map(|line| cells(line)).collect();
    let columns = rows.first().map_or(0, Vec::len);
    // The first line names the columns, and the second one only has dashes. Below the name of a table comes a line of
    // names in bold.
    let filled = |row: &&Vec<&str>| row.iter().filter(|cell| !cell.trim().is_empty()).count();
    let bold = |cell: &&str| cell.trim().is_empty() || cell.trim().starts_with("**");
    let named = rows.first().filter(|row| filled(row) == 1).is_some();
    let names = rows.get(2).filter(|row| filled(row) > 1);
    let named = named && names.is_some_and(|row| row.iter().all(bold));
    let head = if named { 3 } else { 2 };
    let kept: Vec<usize> = (0..columns)
        .filter(|&column| {
            let mut cells = rows.iter().skip(head).filter_map(|row| row.get(column));
            let cited = cells.clone().any(|cell| CITATION.is_match(cell));
            let words = |cell: &&str| {
                let rest = CITATIONS.replace_all(cell, "").replace("<br>", "");
                rest.chars().any(char::is_alphanumeric)
            };
            !cited || cells.any(words)
        })
        .collect();
    if kept.is_empty() {
        return CITATIONS.replace_all(&lines.join("\n"), "").into_owned();
    }
    let line = |(line, row): (&&str, Vec<&str>)| {
        let cells = kept.iter().map(|&column| {
            let cell = row.get(column).copied().unwrap_or_default();
            CITATIONS.replace_all(cell, "").trim().to_string()
        });
        // A table in a list stands further in.
        let indent = &line[..line.len() - line.trim_start().len()];
        format!("{indent}| {} |", cells.collect::<Vec<_>>().join(" | "))
    };
    let lines = lines.iter().zip(rows).map(line);
    lines.collect::<Vec<_>>().join("\n")
}

/// The cells of a line of a table. `\|` is a character of the text.
pub(crate) fn cells(line: &str) -> Vec<&str> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = Vec::new();
    let (mut start, mut escaped) = (0, false);
    for (index, char) in line.char_indices() {
        if char == '|' && !escaped {
            cells.push(&line[start..index]);
            start = index + 1;
        }
        escaped = char == '\\' && !escaped;
    }
    if !line[start..].trim().is_empty() {
        cells.push(&line[start..]);
    }
    cells
}

/// One line as its reader sees it, without the signs of the format and without sources. The cells of a row stand beside
/// each other.
pub(crate) fn seen(line: &str) -> String {
    let read = |text: &str| {
        let mut words = String::new();
        for event in Parser::new_ext(text.trim(), options()) {
            match event {
                Event::Text(text) | Event::Code(text) => words.push_str(&text),
                Event::InlineHtml(_) | Event::SoftBreak | Event::HardBreak => words.push(' '),
                _ => {}
            }
        }
        words.trim().to_string()
    };
    let line = CITATIONS.replace_all(line, "");
    if !line.trim_start().starts_with('|') {
        return read(&line);
    }
    let cells = cells(&line).into_iter().map(read);
    let cells: Vec<_> = cells.filter(|cell| !cell.is_empty()).collect();
    cells.join(" · ")
}

/// Citations that follow each other, with the space, the commas and the brackets around them.
static CITATIONS: LazyLock<Regex> = LazyLock::new(|| {
    let one = CITATION.as_str();
    let some = format!(r"{one}(?:[ \t]*[,;]?[ \t]*{one})*");
    Regex::new(&format!(
        r"[ \t]*\((?:(?i:nguồn|theo):?[ \t]*)?{some}\)|[ \t]*{some}"
    ))
    .unwrap()
});

pub(crate) fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH
}

/// File names may have spaces and brackets, which Markdown only allows between `<` and `>`.
static PICTURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)!\[([^\]\n]*)\]\(([^<>\n]+?\.(?:png|jpe?g|gif|webp|bmp))\)").unwrap()
});
const PICTURE_WRITTEN: &str = "![$1](<$2>)";

/// A text whose pictures can all be read.
pub(crate) fn linked(text: &str) -> Cow<'_, str> {
    PICTURE.replace_all(text, PICTURE_WRITTEN)
}

/// What Fuku has to draw or insert.
#[derive(Default)]
pub struct Figures {
    pub diagrams: Vec<Drawing>,
    /// Paths in the project.
    pub pictures: Vec<String>,
}

pub fn figures(text: &str) -> Figures {
    fn collect(blocks: Vec<Block>, found: &mut Figures) {
        for block in blocks {
            match block {
                Block::Diagram(drawing) => found.diagrams.push(drawing),
                Block::Picture { path, .. } => found.pictures.push(path),
                Block::Quote(blocks) => collect(blocks, found),
                Block::List { items, .. } | Block::Steps { items, .. } => {
                    items.into_iter().for_each(|item| collect(item, found));
                }
                _ => {}
            }
        }
    }
    let text = linked(text);
    let mut found = Figures::default();
    collect(blocks(&mut Events::of(&text, false)), &mut found);
    found
}

/// Markdown bit by bit, and where it stands.
struct Events<'a> {
    parser: OffsetIter<'a>,
    /// Where the lines begin. Empty when nobody wants to know.
    starts: Vec<usize>,
    /// Of what came last.
    lines: Option<Lines>,
    places: Vec<Lines>,
}

impl<'a> Events<'a> {
    fn of(text: &'a str, traced: bool) -> Self {
        let mut starts = Vec::new();
        if traced {
            starts.push(0);
            starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        }
        Self {
            parser: Parser::new_ext(text, options()).into_offset_iter(),
            starts,
            lines: None,
            places: Vec::new(),
        }
    }

    /// Remembers where a drawing or something like it stands.
    fn mark(&mut self) {
        self.places.extend(self.lines);
    }
}

impl<'a> Iterator for Events<'a> {
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Event<'a>> {
        let (event, place) = self.parser.next()?;
        if !self.starts.is_empty() {
            let first = self.starts.partition_point(|start| *start <= place.start);
            let last = self.starts.partition_point(|start| *start < place.end);
            self.lines = Some((first, last.max(first)));
        }
        Some(event)
    }
}

/// Reads until the end of the element that surrounds the blocks.
fn blocks(events: &mut Events) -> Vec<Block> {
    let mut found = Vec::new();
    // Text of short list items comes without a paragraph around it.
    let mut loose = Writer::default();
    while let Some(event) = events.next() {
        let block = match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => paragraph(events),
                Tag::Image { dest_url, .. } => vec![picture(events, &dest_url)],
                Tag::Heading { level, .. } => vec![Block::Heading(depth(level), spans(events))],
                Tag::List(start) => vec![list(events, start)],
                Tag::Table(_) => vec![table(events)],
                Tag::CodeBlock(kind) => vec![code(events, &kind)],
                Tag::BlockQuote(_) => vec![Block::Quote(blocks(events))],
                Tag::HtmlBlock => {
                    blocks(events);
                    Vec::new()
                }
                inline => {
                    loose.start(&inline);
                    continue;
                }
            },
            Event::Rule => vec![Block::PageBreak],
            Event::End(
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link,
            ) => {
                loose.end(&event);
                continue;
            }
            Event::End(_) => break,
            event => {
                loose.write(event, events.lines);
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
    with_steps(found)
}

fn with_steps(blocks: Vec<Block>) -> Vec<Block> {
    let mut found: Vec<Block> = Vec::with_capacity(blocks.len());
    for block in blocks {
        let names = match (found.last_mut(), &block) {
            (Some(Block::Table(rows)), Block::List { start: Some(_), .. })
                if rows.len() == 1 && rows[0].len() == 2 =>
            {
                rows.pop()
            }
            _ => None,
        };
        match (names, block) {
            (Some(head), Block::List { start, items }) => {
                found.pop();
                let start = start.unwrap_or(1);
                found.push(Block::Steps { head, start, items });
            }
            (_, block) => found.push(block),
        }
    }
    found
}

/// Text and pictures in the order they come in.
fn paragraph(events: &mut Events) -> Vec<Block> {
    let mut found = Vec::new();
    let mut writer = Writer::default();
    let text = |writer: &mut Writer| {
        let mut spans = std::mem::take(&mut writer.spans);
        // The space after a picture. Without it, a caption is all in italics.
        while spans
            .first()
            .is_some_and(|span| span.text.trim().is_empty())
        {
            spans.remove(0);
        }
        if plain(&spans).trim().eq_ignore_ascii_case("[toc]") {
            Some(Block::Contents)
        } else {
            (!spans.is_empty()).then_some(Block::Paragraph(spans))
        }
    };
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Image { dest_url, .. }) => {
                found.extend(text(&mut writer));
                found.push(picture(events, &dest_url));
            }
            Event::Start(tag) => writer.start(&tag),
            Event::End(TagEnd::Paragraph) => break,
            Event::End(_) => writer.end(&event),
            event => writer.write(event, events.lines),
        }
    }
    found.extend(text(&mut writer));
    found
}

fn picture(events: &mut Events, path: &str) -> Block {
    events.mark();
    let text = plain(&spans(events));
    let path = path.into();
    Block::Picture { path, text }
}

fn depth(level: HeadingLevel) -> usize {
    level as usize
}

fn list(events: &mut Events, start: Option<u64>) -> Block {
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

fn table(events: &mut Events) -> Block {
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

fn code(events: &mut Events, kind: &CodeBlockKind) -> Block {
    events.mark();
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
        CodeBlockKind::Fenced(language) => {
            match fuku_diagram::KINDS
                .iter()
                .find(|kind| ***kind == **language)
            {
                Some(kind) => Block::Diagram((kind, text)),
                None => Block::Code(text),
            }
        }
        CodeBlockKind::Indented => Block::Code(text),
    }
}

fn spans(events: &mut Events) -> Vec<Span> {
    let mut writer = Writer::default();
    // Pictures between words are only their description.
    let mut inside = 0;
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Image { .. }) => inside += 1,
            Event::Start(tag) => writer.start(&tag),
            Event::End(
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link,
            ) => writer.end(&event),
            Event::End(TagEnd::Image) if inside > 0 => inside -= 1,
            Event::End(_) => break,
            event => writer.write(event, events.lines),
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

    fn write(&mut self, event: Event, lines: Option<Lines>) {
        self.style.lines = lines;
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
                    lines: style.lines,
                    ..last.clone()
                } == style =>
            {
                last.text.push_str(text);
                last.lines = around([last.lines, style.lines]);
            }
            _ => self.spans.push(Span {
                text: text.into(),
                ..style
            }),
        }
    }
}

/// From the first of these lines to the last one.
pub(crate) fn around(all: impl IntoIterator<Item = Option<Lines>>) -> Option<Lines> {
    let all = all.into_iter().flatten();
    all.reduce(|one, other| (one.0.min(other.0), one.1.max(other.1)))
}

pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|span| &span.text[..]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_can_be_left_out() {
        let text = "Mỗi ca 20 phút [[a.txt:3]] [[b c.docx:1-2]], tối đa 3 ca (nguồn: [[a.txt:4]]; [[a.txt:5]]).\n\n| Mã | Quy tắc \\| ý | Nguồn |\n|---|:-:|---|\n| 1 | Hủy [[a.txt:1]] | [[a.txt:1]]<br>[[a.txt:2]] |\n| 2 | | |\n\nHết";
        assert_eq!(
            without_sources(text),
            "Mỗi ca 20 phút, tối đa 3 ca.\n\n| Mã | Quy tắc \\| ý |\n| --- | :-: |\n| 1 | Hủy |\n| 2 |  |\n\nHết"
        );
        // The app finds what the user points at by its line.
        let lines = |text: &str| text.split('\n').count();
        assert_eq!(lines(&without_sources(text)), lines(text));
        // Columns that are empty for another reason stay, and so do those with other words.
        let table = "| A | Ghi chú | Nguồn |\n|---|---|---|\n| 1 | | Họp [[a.txt:1]] |";
        assert_eq!(
            without_sources(table),
            "| A | Ghi chú | Nguồn |\n| --- | --- | --- |\n| 1 |  | Họp |"
        );
        let latex = "\\section{A}\nMột & Hai [[a.txt:1]] \\\\\\hline\n";
        assert_eq!(
            without_sources(latex),
            "\\section{A}\nMột & Hai \\\\\\hline\n"
        );
        // In a step it stays there, and the names below the name of a table do not keep a column.
        let steps = "2. Trả lỗi:\n\n   | Lỗi | | |\n   |---|---|---|\n   | **Mã** | **Câu báo** | **Nguồn** |\n   | # Trùng |\n   | 409 | Đã có người đặt [[a.txt:2]] | [[a.txt:3]] |\n3. Lưu.";
        assert_eq!(
            without_sources(steps),
            "2. Trả lỗi:\n\n   | Lỗi |  |\n   | --- | --- |\n   | **Mã** | **Câu báo** |\n   | # Trùng |  |\n   | 409 | Đã có người đặt |\n3. Lưu."
        );
    }

    #[test]
    fn everything_the_agent_may_write_is_understood() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.ts"), "x\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "# Tên\n\n[TOC]\n\nMột **đậm** và `mã` [[a.ts:1]] [[b.docx:2-3]] [[a.ts:1]].\n\n1. Bước\n   - con\n2. Hai\n\n| A | B |\n|---|---|\n| 1<br>2 | *x* |\n\n---\n\n```\ncode\n```\n";
        let Parsed {
            blocks, sources, ..
        } = parse(text, &files);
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
        let drawn = |text: &str| ("usecase", text.to_string());
        assert_eq!(
            figures(text).diagrams,
            [drawn("A -> UC01"), drawn("B -> UC02")]
        );
        assert_eq!(
            figures("```flowchart\n1 -> 2\n```\n\n```mermaid\nA\n```").diagrams,
            [("flowchart", "1 -> 2".into())]
        );
    }

    #[test]
    fn a_list_below_two_names_of_columns_is_a_table_of_steps() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let names = "| STT | Xử lý |\n|---|---|\n";
        let text = format!(
            "{names}\n2. Tìm lịch:\n\n   ```sql\n   SELECT 1\n   ```\n\n   - Không có: báo lỗi\n3. Lưu\n\nHết"
        );
        let blocks = parse(&text, &files).blocks;
        let [Block::Steps { head, start, items }, Block::Paragraph(_)] = &blocks[..] else {
            panic!("{blocks:?}")
        };
        assert_eq!((plain(&head[1]), *start), ("Xử lý".into(), 2));
        assert!(matches!(
            &items[0][..],
            [Block::Paragraph(_), Block::Code(code), Block::List { start: None, .. }] if code == "SELECT 1"
        ));
        assert_eq!(items.len(), 2);
        // Anything else stays what it is.
        for text in [
            format!("{names}| 1 | Tìm |\n\n1. Ghi chú"),
            format!("{names}\n- Tìm"),
            format!("{names}\nCác bước:\n\n1. Tìm"),
            "| STT | Xử lý | Lỗi |\n|---|---|---|\n\n1. Tìm".into(),
        ] {
            let blocks = parse(&text, &files).blocks;
            assert!(matches!(blocks[0], Block::Table(_)), "{blocks:?}");
        }
    }

    #[test]
    fn pictures_stand_on_their_own() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "Trước ![Màn hình *chính*](Ảnh chụp (3).PNG) sau\n\n1. Bấm nút\n   ![B](<b c.jpg>)\n2. ![C](c%20d.png)\n\n   *Hình 1*\n\n| A |\n|---|\n| ![ô](d.png) x |\n";
        let blocks = parse(text, &files).blocks;
        let picture = |path: &str, text: &str| Block::Picture {
            path: path.into(),
            text: text.into(),
        };
        let words = |block: &Block| match block {
            Block::Paragraph(spans) => plain(spans),
            block => panic!("{block:?}"),
        };
        assert_eq!(words(&blocks[0]).trim(), "Trước");
        assert_eq!(blocks[1], picture("Ảnh chụp (3).PNG", "Màn hình chính"));
        assert_eq!(words(&blocks[2]).trim(), "sau");
        let Block::List { items, .. } = &blocks[3] else {
            panic!("{blocks:?}")
        };
        assert_eq!(words(&items[0][0]).trim(), "Bấm nút");
        assert_eq!(items[0][1], picture("b c.jpg", "B"));
        assert_eq!(items[1][0], picture("c%20d.png", "C"));
        let caption = &parse("![A](a.png)\n*Hình 1*", &files).blocks[1];
        assert!(
            matches!(caption, Block::Paragraph(spans) if spans[..].len() == 1 && spans[0].italic)
        );
        let Block::Table(rows) = &blocks[4] else {
            panic!("{blocks:?}")
        };
        assert_eq!(plain(&rows[1][0]), "ô x");
        let found = figures(text).pictures;
        assert_eq!(found, ["Ảnh chụp (3).PNG", "b c.jpg", "c%20d.png"]);
    }
}
