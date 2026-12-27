//! Writes a document as a Word file.

use std::{collections::BTreeMap, fmt::Write as _};

use fuku_diagram::Diagram;
use fuku_template::house::Room;
use serde::{Deserialize, Serialize};

use crate::{
    Citation, Files, Result,
    columns::{Column, share},
    grid::{Cell, Grid, Row},
    layout::{Frame, is_caption, is_numbered_caption, is_signature, signed},
    markdown::{self, Block, Lines, Parsed, Span, parse, plain},
    packed::packed,
    pictures,
};

/// Width of an A4 page, in twentieths of a point.
pub(crate) const PAPER: usize = 11906;
/// Letters are about this much wider than those of Times New Roman, which the widths of columns are made for.
const WIDER: [(&str, f64); 6] = [
    ("Arial", 1.12),
    ("Calibri", 1.02),
    ("Cambria", 1.08),
    ("Segoe UI", 1.13),
    ("Tahoma", 1.14),
    ("Verdana", 1.3),
];
/// Fonts that every Word has and that can write Vietnamese.
const FONTS: [&str; 3] = ["Times New Roman", "Arial", "Calibri"];
/// List 1 has bullets and list 2 numbers the headings.
const FIRST_LIST: usize = 3;
const NARROWEST: f64 = 700.0;
/// Between the text of a cell and its lines, on both sides together.
const MARGIN: f64 = 240.0;
/// Longer ones, such as paths of files, may break. In characters.
const LONGEST_WORD: usize = 20;
/// Room for `TC_LOGIN_001`, but not for `SMS_WELCOME_TEMPLATE` where there is little of it.
const WIDEST_NAME: f64 = 2400.0;
/// Tallest picture in points, so that its heading and caption fit on the same page.
const TALLEST: f32 = 600.0;
/// The same as a part of the room for text on a page.
const TALLEST_PART: f32 = 0.84;
/// The same for a picture that is higher than wide, such as a screenshot of a phone.
const TALLEST_PICTURE: f32 = 380.0;
/// Pixels for every unit of a drawing, enough for sharp prints.
const SHARPNESS: f32 = 3.0;
/// How much further in than the group around it the name of a group stands.
const DEEPER: usize = 170;
/// Empty lines to sign on.
const SIGNATURE_LINES: usize = 3;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const WORDS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// Without this, Word opens the file as one of an older version.
const SETTINGS: &str = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;

/// How the user wants Word and PowerPoint files to look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub font: String,
    /// Of the text, in points. Everything else follows.
    pub size: usize,
    /// Between lines, in percent.
    pub spacing: usize,
    pub margins: Margins,
    /// Stands at the top of every page, such as the name of the company.
    pub header: String,
    /// Whether the pages have numbers.
    pub numbers: bool,
    /// Of slides. Empty for the font of the other documents.
    pub slide_font: String,
    /// Of the cover and the titles of slides, as `#1f3a5f`.
    pub slide_color: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Margins {
    #[default]
    Usual,
    /// Of official papers in Vietnam, decree 30/2020: 3 cm on the left, 2 cm elsewhere.
    Official,
    Narrow,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            font: FONTS[0].into(),
            size: 13,
            spacing: 120,
            margins: Margins::Usual,
            header: String::new(),
            numbers: true,
            slide_font: String::new(),
            slide_color: "#1f3a5f".into(),
        }
    }
}

impl Look {
    /// Only what Word can show, whatever a file with settings says.
    pub(crate) fn checked(&self) -> Self {
        let known = |name: &str| FONTS.iter().find(|font| **font == name);
        let font = known(&self.font).unwrap_or(&FONTS[0]);
        Self {
            font: (*font).into(),
            slide_font: (*known(&self.slide_font).unwrap_or(font)).into(),
            size: self.size.clamp(10, 16),
            spacing: self.spacing.clamp(100, 200),
            header: self.header.trim().into(),
            ..self.clone()
        }
    }

    /// Top and bottom, left, right.
    pub(crate) fn sides(&self) -> (usize, usize, usize) {
        match self.margins {
            Margins::Usual => (1276, 1418, 1134),
            Margins::Official => (1134, 1701, 1134),
            Margins::Narrow => (1021, 1021, 1021),
        }
    }

    /// Width of the text, in twentieths of a point.
    pub(crate) fn width(&self) -> usize {
        let (_, left, right) = self.sides();
        PAPER - left - right
    }

    /// What stands above and below the text of every page.
    pub(crate) fn stories(&self) -> Vec<(&'static str, String)> {
        let header = Span {
            text: self.header.clone(),
            ..Span::default()
        };
        let number = r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t xml:space="preserve">Trang </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>"#;
        let footer = if self.numbers { number } else { "<w:p/>" };
        vec![
            ("header1", format!("<w:p>{}</w:p>", runs(&[header]))),
            ("footer1", footer.into()),
        ]
    }

    fn space(&self) -> Space {
        Space {
            width: self.width(),
            scale: scale(&self.font, (self.size - 1) as f64),
            tallest: TALLEST,
            most: usize::MAX,
        }
    }
}

/// How much wider the text of tables is than that of Times New Roman at 12 points.
fn scale(font: &str, size: f64) -> f64 {
    let wider = WIDER.iter().find(|(name, _)| *name == font);
    wider.map_or(1.0, |(_, wider)| *wider) * size / 12.0
}

/// The room for the text of a document.
#[derive(Clone, Copy)]
struct Space {
    /// In twentieths of a point.
    width: usize,
    /// Of the text in tables, compared to 12 points.
    scale: f64,
    /// Of pictures, in points.
    tallest: f32,
    /// How many paragraphs, tables and so on are written.
    most: usize,
}

pub fn write(text: &str, files: &Files, look: &Look) -> Result<Vec<u8>> {
    let look = look.checked();
    compose(text, files, &look, look.space(), None)
}

/// Lets the reader of a Word file find the text that it was made from. Such a file is only shown, and nobody gets it.
#[derive(Default)]
pub(crate) struct Trace {
    /// For each line of the text, which one it is in the document, from 1.
    pub lines: Vec<Option<usize>>,
    /// What stands in the file for each citation.
    pub labels: BTreeMap<String, Citation>,
}

/// The same for the pages of another file. Only the first ones are needed to show how it looks.
pub(crate) fn content(
    text: &str,
    files: &Files,
    look: &Look,
    room: Option<&Room>,
    most: usize,
    trace: Option<&mut Trace>,
) -> Result<Vec<u8>> {
    let look = look.checked();
    let space = match room {
        Some(room) => Space {
            width: room.width,
            scale: scale(&room.font, room.size.into()),
            tallest: (room.height as f32 / 20.0 * TALLEST_PART).min(TALLEST),
            most,
        },
        None => Space {
            most,
            ..look.space()
        },
    };
    compose(text, files, &look, space, trace)
}

fn compose(
    text: &str,
    files: &Files,
    look: &Look,
    space: Space,
    trace: Option<&mut Trace>,
) -> Result<Vec<u8>> {
    let Parsed {
        mut blocks,
        sources,
        labels,
        places,
    } = if trace.is_some() {
        markdown::traced(text, files)
    } else {
        parse(text, files)
    };
    let mut lines = Vec::new();
    if let Some(trace) = trace {
        trace.labels = labels;
        lines.clone_from(&trace.lines);
    }
    let Frame {
        above,
        shift,
        numbered,
        ..
    } = Frame::of(&blocks);
    if !sources.is_empty() {
        let line = |(index, path): (usize, &String)| {
            Block::Paragraph(vec![Span {
                text: format!("[{}] {path}", index + 1),
                ..Span::default()
            }])
        };
        blocks.push(Block::Heading(
            1 + shift,
            vec![Span {
                text: "Nguồn trích dẫn".into(),
                ..Span::default()
            }],
        ));
        blocks.extend(sources.iter().enumerate().map(line));
    }
    let mut writer = Writer {
        headings: Vec::new(),
        next_heading: 0,
        lists: Vec::new(),
        shift,
        numbered,
        pictures: Vec::new(),
        files,
        space,
        cell: false,
        lines,
        places: places.into_iter(),
        xml: String::new(),
    };
    writer.headings = blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading(level, spans) if *level > writer.shift => {
                Some((level - writer.shift, plain(spans)))
            }
            _ => None,
        })
        .collect();
    for block in &blocks[..above] {
        if let Block::Paragraph(spans) = block {
            writer.paragraph(r#"<w:jc w:val="center"/>"#, spans);
        }
    }
    let end = blocks.len().min(space.most.saturating_add(above));
    writer.blocks(&blocks[above..end], 0);
    let (top, left, right) = look.sides();
    let mut edges = String::new();
    if !look.header.is_empty() {
        edges.push_str(r#"<w:headerReference w:type="default" r:id="header1"/>"#);
    }
    if look.numbers {
        edges.push_str(r#"<w:footerReference w:type="default" r:id="footer1"/>"#);
    }
    let body = format!(
        r#"{}<w:sectPr>{edges}<w:pgSz w:w="{PAPER}" w:h="16838"/><w:pgMar w:top="{top}" w:right="{right}" w:bottom="{top}" w:left="{left}" w:header="709" w:footer="567" w:gutter="0"/></w:sectPr>"#,
        writer.xml
    );
    File {
        body: &body,
        styles: &styles(look, space.width),
        numbering: &numbering(&writer.lists),
        stories: &look.stories(),
        pictures: &writer.pictures,
    }
    .packed()
}

/// The parts of a Word file. Sections call the stories by their names, and pictures are "picture1" and so on.
pub(crate) struct File<'a> {
    pub body: &'a str,
    pub styles: &'a str,
    pub numbering: &'a str,
    /// Headers and footers with what they say.
    pub stories: &'a [(&'a str, String)],
    /// End of the file name, and the content.
    pub pictures: &'a [(&'static str, Vec<u8>)],
}

impl File<'_> {
    pub fn packed(&self) -> Result<Vec<u8>> {
        let mut types = format!(
            r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/>"#
        );
        let links = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
        let relation = |id: &str, kind: &str, target: &str| {
            format!(r#"<Relationship Id="{id}" Type="{OFFICE}/{kind}" Target="{target}"/>"#)
        };
        let mut parts = format!("{HEAD}{links}");
        let mut content = vec![(
            "_rels/.rels".to_string(),
            format!(
                "{HEAD}{links}{}</Relationships>",
                relation("rId1", "officeDocument", "word/document.xml")
            ),
        )];
        let settings = format!(r#"<w:settings xmlns:w="{WORDS}">{SETTINGS}</w:settings>"#);
        let document = format!(
            r#"<w:document xmlns:w="{WORDS}" xmlns:r="{OFFICE}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><w:body>{}</w:body></w:document>"#,
            self.body
        );
        let mut texts = vec![
            ("document", "document.main", document),
            ("styles", "styles", self.styles.to_string()),
            ("numbering", "numbering", self.numbering.to_string()),
            ("settings", "settings", settings),
        ];
        for (name, text) in self.stories {
            let (kind, tag) = if name.starts_with("header") {
                ("header", "hdr")
            } else {
                ("footer", "ftr")
            };
            let story = format!(r#"<w:{tag} xmlns:w="{WORDS}">{text}</w:{tag}>"#);
            texts.push((name, kind, story));
        }
        for (name, kind, text) in texts {
            let _ = write!(
                types,
                r#"<Override PartName="/word/{name}.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#
            );
            if name != "document" {
                parts.push_str(&relation(name, kind, &format!("{name}.xml")));
            }
            content.push((format!("word/{name}.xml"), format!("{HEAD}{text}")));
        }
        for (index, (kind, _)) in self.pictures.iter().enumerate() {
            let number = index + 1;
            let target = format!("media/image{number}.{kind}");
            parts.push_str(&relation(&format!("picture{number}"), "image", &target));
        }
        types.push_str("</Types>");
        parts.push_str("</Relationships>");
        content.insert(0, ("[Content_Types].xml".into(), types));
        content.push(("word/_rels/document.xml.rels".into(), parts));
        let mut files: Vec<(String, &[u8])> = content
            .iter()
            .map(|(name, text)| (name.clone(), text.as_bytes()))
            .collect();
        for (index, (kind, data)) in self.pictures.iter().enumerate() {
            files.push((format!("word/media/image{}.{kind}", index + 1), data));
        }
        packed(&files).map_err(|error| format!("Không tạo được file Word: {error}"))
    }
}

struct Writer<'a> {
    /// Level and text, for the table of contents.
    headings: Vec<(usize, String)>,
    next_heading: usize,
    /// First number of every numbered list.
    lists: Vec<u64>,
    /// How many levels stand above the chapters. Only the title can be one of them.
    shift: usize,
    /// Whether Word numbers the headings.
    numbered: bool,
    /// End of the file name, and the content.
    pictures: Vec<(&'static str, Vec<u8>)>,
    files: &'a Files,
    space: Space,
    /// Whether this is the text of a cell, which is smaller than that of a page.
    cell: bool,
    /// See `Trace`.
    lines: Vec<Option<usize>>,
    /// Where the next diagrams, pictures and pieces of code stand.
    places: std::vec::IntoIter<Lines>,
    xml: String,
}

/// How the text of cells looks.
const IN_CELL: &str = r#"<w:pStyle w:val="TableText"/>"#;

impl Writer<'_> {
    /// The attribute of an element that tells which lines of the document it was made from.
    fn trace(&self, lines: Option<Lines>) -> String {
        let own = |line: usize| self.lines.get(line - 1).copied().flatten();
        match lines.and_then(|(first, last)| Some((own(first)?, own(last)?))) {
            Some((first, last)) => format!(r#" fukuLines="{first}-{last}""#),
            None => String::new(),
        }
    }

    fn blocks(&mut self, blocks: &[Block], indent: usize) {
        for (index, block) in blocks.iter().enumerate() {
            let caption = blocks.get(index + 1).is_some_and(is_caption);
            let signs = matches!(blocks.get(index + 1), Some(Block::Table(rows)) if signed(rows));
            let after = index.checked_sub(1).map(|before| &blocks[before]);
            match (after, block) {
                (_, Block::Diagram((kind, text))) => self.diagram(kind, text, caption),
                (_, Block::Picture { path, text }) => self.picture(path, text, caption),
                (Some(Block::Diagram(_) | Block::Picture { .. }), Block::Paragraph(spans))
                    if is_caption(block) =>
                {
                    let below = r#"<w:pStyle w:val="Caption"/><w:jc w:val="center"/>"#;
                    self.paragraph(below, spans);
                }
                (_, Block::Paragraph(spans)) if is_numbered_caption(block) => {
                    let above = r#"<w:pStyle w:val="Caption"/><w:keepNext/>"#;
                    self.paragraph(&format!("{above}{}", left(indent)), spans);
                }
                // Signatures do not stand on a page of their own.
                (_, Block::Paragraph(spans)) if signs => {
                    self.paragraph(&self.text(true, indent), spans);
                }
                _ => self.block(block, indent),
            }
        }
    }

    /// What a paragraph of text is written with. `next` keeps it on the page of the one below.
    fn text(&self, next: bool, indent: usize) -> String {
        let style = if self.cell { IN_CELL } else { "" };
        let next = if next { "<w:keepNext/>" } else { "" };
        format!("{style}{next}{}", left(indent))
    }

    /// A drawing in the size of a page at most. Text that cannot be drawn stays text.
    fn diagram(&mut self, kind: &str, text: &str, caption: bool) {
        let lines = self.places.next();
        let drawn = Diagram::parse(kind, text).and_then(|diagram| {
            let picture = diagram.draw();
            Ok((picture.png(SHARPNESS)?, picture, diagram.describe()))
        });
        let Ok((data, picture, words)) = drawn else {
            return self.code(text, lines);
        };
        let size = (picture.width, picture.height);
        self.insert(
            ("png", data),
            size,
            self.space.tallest,
            &words,
            caption,
            lines,
        );
    }

    /// A picture of the project. One that is missing leaves its description.
    fn picture(&mut self, path: &str, words: &str, caption: bool) {
        let lines = self.places.next();
        let found = self.files.picture(path).ok();
        let found = found.and_then(|(kind, data)| Some((pictures::size(&data)?, kind, data)));
        let Some(((width, height), kind, data)) = found else {
            let text = format!("[Thiếu ảnh {path}]");
            let span = Span {
                text,
                lines,
                ..Span::default()
            };
            return self.paragraph(r#"<w:jc w:val="center"/>"#, &[span]);
        };
        let size = (width as f32, height as f32);
        let tallest = self.space.tallest.min(TALLEST_PICTURE);
        self.insert((kind, data), size, tallest, words, caption, lines);
    }

    /// `size` has 96 units to the inch, and `tallest` is in points.
    fn insert(
        &mut self,
        picture: (&'static str, Vec<u8>),
        size: (f32, f32),
        tallest: f32,
        words: &str,
        caption: bool,
        lines: Option<Lines>,
    ) {
        self.pictures.push(picture);
        let number = self.pictures.len();
        let (width, height) = (size.0 * 0.75, size.1 * 0.75);
        let scale = (self.space.width as f32 / 20.0 / width)
            .min(tallest / height)
            .min(1.0);
        let next = if caption { "<w:keepNext/>" } else { "" };
        let _ = write!(
            self.xml,
            r#"<w:p{}><w:pPr>{next}<w:jc w:val="center"/></w:pPr>{}</w:p>"#,
            self.trace(lines),
            drawing(number, (width * scale, height * scale), words)
        );
    }

    fn block(&mut self, block: &Block, indent: usize) {
        match block {
            // Neither chapters nor pages begin in a cell.
            Block::Heading(_, spans) if self.cell => {
                let bold = |span: &Span| Span {
                    bold: true,
                    ..span.clone()
                };
                let spans: Vec<Span> = spans.iter().map(bold).collect();
                self.paragraph(&self.text(true, indent), &spans);
            }
            Block::Contents | Block::PageBreak if self.cell => {}
            Block::Heading(level, spans) if *level <= self.shift => {
                self.paragraph(r#"<w:pStyle w:val="Title"/>"#, spans)
            }
            Block::Heading(level, spans) => {
                let level = (level - self.shift).min(6);
                let mark = self.next_heading;
                self.next_heading += 1;
                let number = if self.numbered {
                    ""
                } else {
                    r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="0"/></w:numPr>"#
                };
                let _ = write!(
                    self.xml,
                    r#"<w:p{}><w:pPr><w:pStyle w:val="Heading{level}"/>{number}</w:pPr><w:bookmarkStart w:id="{mark}" w:name="_Toc{mark}"/>{}<w:bookmarkEnd w:id="{mark}"/></w:p>"#,
                    self.trace(lines_of(spans)),
                    runs(spans)
                );
            }
            Block::Paragraph(spans) => {
                // A line in bold introduces what follows it.
                let label = !spans.is_empty() && spans.iter().all(|span| span.bold);
                self.paragraph(&self.text(label, indent), spans);
            }
            Block::List { start, items } => {
                let list = start.map_or(1, |start| {
                    self.lists.push(start);
                    self.lists.len() - 1 + FIRST_LIST
                });
                for item in items {
                    self.item(item, list, indent);
                }
            }
            Block::Table(rows) if signed(rows) => self.signatures(rows),
            Block::Table(rows) => self.table(rows),
            Block::Steps { head, start, items } => self.steps(head, *start, items),
            Block::Code(text) => {
                let lines = self.places.next();
                self.code(text, lines);
            }
            Block::Diagram((kind, text)) => self.diagram(kind, text, false),
            Block::Picture { path, text } => self.picture(path, text, false),
            Block::Quote(blocks) => self.blocks(blocks, indent + 1),
            Block::Contents => self.contents(),
            Block::PageBreak => self
                .xml
                .push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#),
        }
    }

    fn code(&mut self, text: &str, lines: Option<Lines>) {
        let span = Span {
            text: text.into(),
            lines,
            ..Span::default()
        };
        self.paragraph(r#"<w:pStyle w:val="Code"/>"#, &[span]);
    }

    fn item(&mut self, blocks: &[Block], list: usize, indent: usize) {
        let level = indent.min(8);
        let style = if self.cell {
            IN_CELL
        } else {
            r#"<w:pStyle w:val="ListParagraph"/>"#
        };
        let mark = format!(
            r#"{style}<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{list}"/></w:numPr>"#
        );
        let mut rest = blocks;
        if let Some((Block::Paragraph(spans), others)) = blocks.split_first() {
            self.paragraph(&mark, spans);
            rest = others;
        } else {
            self.paragraph(&mark, &[]);
        }
        self.blocks(rest, indent + 1);
    }

    fn paragraph(&mut self, properties: &str, spans: &[Span]) {
        let _ = write!(
            self.xml,
            "<w:p{}><w:pPr>{properties}</w:pPr>{}</w:p>",
            self.trace(lines_of(spans)),
            runs(spans)
        );
    }

    /// Who signs, side by side and without lines, with room for the signatures.
    fn signatures(&mut self, rows: &[Vec<Vec<Span>>]) {
        let count = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let page = self.space.width;
        let width = page / count;
        let _ = write!(
            self.xml,
            r#"<w:tbl><w:tblPr><w:tblW w:w="{page}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>{}</w:tblGrid>"#,
            format!(r#"<w:gridCol w:w="{width}"/>"#).repeat(count)
        );
        for (index, row) in rows.iter().enumerate() {
            self.xml.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
            let next = if index + 1 < rows.len() {
                "<w:keepNext/>"
            } else {
                ""
            };
            let style = format!(r#"<w:pStyle w:val="TableText"/>{next}<w:jc w:val="center"/>"#);
            for cell in row {
                let _ = write!(
                    self.xml,
                    r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr>"#
                );
                let mut cell = cell.clone();
                cell.iter_mut().for_each(|span| {
                    span.bold |= index == 0;
                    span.italic |= is_signature(span.text.trim());
                });
                self.paragraph(&style, &cell);
                if is_signature(plain(&cell).trim()) {
                    for _ in 0..SIGNATURE_LINES {
                        self.paragraph(&style, &[]);
                    }
                }
                self.xml.push_str("</w:tc>");
            }
            self.xml.push_str("</w:tr>");
        }
        self.xml
            .push_str(r#"</w:tbl><w:p><w:pPr><w:pStyle w:val="TableText"/></w:pPr></w:p>"#);
    }

    fn table(&mut self, rows: &[Vec<Cell>]) {
        let grid = Grid::of(rows);
        let widths = widths(&grid, self.space.width, self.space.scale);
        self.open_table(&widths);
        let tops = grid.rows.iter().take_while(|row| row.on_top()).count();
        for (index, row) in grid.rows.iter().enumerate() {
            // The start of a table stays on one page, together with the heading above it, and so does that of a group.
            let starts = index <= tops || matches!(row, Row::Group(..));
            self.row(row, &widths, starts && index + 1 < grid.rows.len());
        }
        self.close_table();
    }

    fn open_table(&mut self, widths: &[usize]) {
        let _ = write!(
            self.xml,
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>"#,
            self.space.width
        );
        for width in widths {
            let _ = write!(self.xml, r#"<w:gridCol w:w="{width}"/>"#);
        }
        self.xml.push_str("</w:tblGrid>");
    }

    /// Word joins tables that follow each other directly.
    fn close_table(&mut self) {
        let _ = write!(self.xml, "</w:tbl><w:p><w:pPr>{IN_CELL}</w:pPr></w:p>");
    }

    /// `next` keeps the row on the page of the one below.
    fn row(&mut self, row: &Row, widths: &[usize], next: bool) {
        let top = if row.on_top() { "<w:tblHeader/>" } else { "" };
        let lines = match row {
            Row::Title(name) | Row::Group(_, name) => lines_of(name),
            Row::Head(cells) | Row::Cells(cells) => {
                markdown::around(cells.iter().map(|cell| lines_of(cell)))
            }
        };
        let _ = write!(
            self.xml,
            "<w:tr{}><w:trPr><w:cantSplit/>{top}</w:trPr>",
            self.trace(lines)
        );
        let next = if next { "<w:keepNext/>" } else { "" };
        let shade = row.shade().map_or(String::new(), |color| {
            format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{color:06X}"/>"#)
        });
        let bold = !matches!(row, Row::Cells(_));
        let mut cell = |width: usize, span: &str, further: &str, words: &[Span]| {
            let _ = write!(
                self.xml,
                r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>{span}{shade}</w:tcPr>"#
            );
            let words = words.iter().map(|span| Span {
                bold: span.bold || bold,
                ..span.clone()
            });
            let words: Vec<Span> = words.collect();
            self.paragraph(&format!("{IN_CELL}{next}{further}"), &words);
            self.xml.push_str("</w:tc>");
        };
        let all = format!(r#"<w:gridSpan w:val="{}"/>"#, widths.len());
        match row {
            Row::Title(name) => cell(widths.iter().sum(), &all, "", name),
            Row::Group(level, name) => {
                let further = match level * DEEPER {
                    0 => String::new(),
                    left => format!(r#"<w:ind w:left="{left}"/>"#),
                };
                cell(widths.iter().sum(), &all, &further, name);
            }
            Row::Head(cells) | Row::Cells(cells) => {
                for (width, words) in widths.iter().zip(*cells) {
                    cell(*width, "", "", words);
                }
            }
        }
        self.xml.push_str("</w:tr>");
    }

    /// A row for every step. A long one goes on on the next page.
    fn steps(&mut self, head: &[Cell], start: u64, items: &[Vec<Block>]) {
        let page = self.space.width;
        let last = (start + items.len() as u64).to_string();
        let texts = [plain(&head[0]), last];
        let number = texts.iter().map(|text| line_width(text));
        let number = number.fold(NARROWEST, f64::max) * self.space.scale;
        let number = (number as usize).min(page / 4);
        let widths = [number, page - number];
        self.open_table(&widths);
        self.row(&Row::Head(head), &widths, true);
        let outside = (self.space, self.cell);
        for (item, step) in items.iter().zip(start..) {
            let [number, rest] = widths;
            let _ = write!(
                self.xml,
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{number}" w:type="dxa"/></w:tcPr>"#
            );
            let words = Span {
                text: step.to_string(),
                ..Span::default()
            };
            self.paragraph(&format!(r#"{IN_CELL}<w:jc w:val="center"/>"#), &[words]);
            let _ = write!(
                self.xml,
                r#"</w:tc><w:tc><w:tcPr><w:tcW w:w="{rest}" w:type="dxa"/></w:tcPr>"#
            );
            self.space.width = rest.saturating_sub(MARGIN as usize);
            self.cell = true;
            let before = self.xml.len();
            self.blocks(item, 0);
            // A cell without a paragraph is none for Word.
            if self.xml.len() == before {
                self.paragraph(IN_CELL, &[]);
            }
            (self.space, self.cell) = outside;
            self.xml.push_str("</w:tc></w:tr>");
        }
        self.close_table();
    }

    /// Word fills in the page numbers when it updates the field. Until then the entries are links.
    fn contents(&mut self) {
        let entries: Vec<_> = self
            .headings
            .iter()
            .enumerate()
            .filter(|(_, (level, _))| *level <= 3)
            .collect();
        let last = entries.len().saturating_sub(1);
        let mut xml = String::new();
        for (position, (mark, (level, text))) in entries.into_iter().enumerate() {
            let _ = write!(xml, r#"<w:p><w:pPr><w:pStyle w:val="TOC{level}"/></w:pPr>"#);
            if position == 0 {
                xml.push_str(r#"<w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#);
            }
            let _ = write!(
                xml,
                r#"<w:hyperlink w:anchor="_Toc{mark}" w:history="1"><w:r><w:t xml:space="preserve">{}</w:t></w:r><w:r><w:tab/></w:r><w:fldSimple w:instr=" PAGEREF _Toc{mark} \h "><w:r><w:t xml:space="preserve"> </w:t></w:r></w:fldSimple></w:hyperlink>"#,
                escape(text)
            );
            if position == last {
                xml.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#);
            }
            xml.push_str("</w:p>");
        }
        self.xml.push_str(&xml);
    }
}

fn lines_of(spans: &[Span]) -> Option<Lines> {
    markdown::around(spans.iter().map(|span| span.lines))
}

/// One of the pictures of a file in a line of text. Its size is in points.
pub(crate) fn drawing(number: usize, size: (f32, f32), words: &str) -> String {
    // Word counts 12700 to the point.
    let (width, height) = ((size.0 * 12700.0) as usize, (size.1 * 12700.0) as usize);
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{width}" cy="{height}"/><wp:docPr id="{number}" name="Picture {number}" descr="{}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{number}" name="Picture {number}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="picture{number}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
        escape(words)
    )
}

fn left(indent: usize) -> String {
    if indent == 0 {
        String::new()
    } else {
        format!(r#"<w:ind w:left="{}"/>"#, indent * 425)
    }
}

fn runs(spans: &[Span]) -> String {
    let mut xml = String::new();
    for span in spans {
        xml.push_str("<w:r><w:rPr>");
        if span.code {
            xml.push_str(r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/>"#);
        }
        for (on, tag) in [
            (span.bold, "<w:b/>"),
            (span.italic, "<w:i/>"),
            (span.strike, "<w:strike/>"),
        ] {
            if on {
                xml.push_str(tag);
            }
        }
        xml.push_str("</w:rPr>");
        for (index, line) in span.text.split('\n').enumerate() {
            if index > 0 {
                xml.push_str("<w:br/>");
            }
            let _ = write!(xml, r#"<w:t xml:space="preserve">{}</w:t>"#, escape(line));
        }
        xml.push_str("</w:r>");
    }
    xml
}

pub(crate) fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for char in text.chars() {
        match char {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\t' => safe.push(char),
            // XML cannot hold these, and Word would refuse the file.
            _ if char.is_control() || matches!(char, '\u{fffe}' | '\u{ffff}') => {}
            _ => safe.push(char),
        }
    }
    safe
}

/// Every column has room for its longest word, such as `TC_LOGIN_001`. What is left goes where it makes the table
/// lowest, so that a column of ids does not take half the page.
fn widths(grid: &Grid, page: usize, scale: f64) -> Vec<usize> {
    let column = |column: usize| {
        let texts = grid.cells().filter_map(|row| row.get(column));
        let texts: Vec<String> = texts.map(|cell| plain(cell)).collect();
        let words = texts.iter().flat_map(|text| text.split_whitespace());
        let words = words.filter(|word| word.chars().count() <= LONGEST_WORD);
        let cells = texts
            .iter()
            .map(|text| text.split('\n').map(line_width).collect());
        let cells: Vec<Vec<f64>> = cells.collect();
        Column {
            width: words.map(line_width).fold(NARROWEST, f64::max),
            most: cells.iter().flatten().copied().fold(0.0, f64::max),
            cells,
        }
    };
    let mut columns: Vec<Column> = (0..grid.width.max(1)).map(column).collect();
    let whole = page as f64;
    let page = whole / scale;
    let sum = |columns: &[Column]| columns.iter().map(|column| column.width).sum::<f64>();
    let mut needed = sum(&columns);
    // Rather break a long name than leave no room for the sentences beside it.
    if page - needed < page / 5.0 {
        for column in &mut columns {
            column.width = column.width.min(WIDEST_NAME);
        }
        needed = sum(&columns);
    }
    if needed < page {
        share(&mut columns, page - needed, 100.0, MARGIN);
    }
    // The table is as wide as the page, whether the words need less or more than that.
    let total = sum(&columns);
    let part = |column: &Column| (column.width / total * whole) as usize;
    columns.iter().map(part).collect()
}

/// About how much room text takes on one line in a table, in twentieths of a point and with the margins of the cell.
fn line_width(text: &str) -> f64 {
    let char = |char: char| match char {
        // Dots to write on.
        '…' => 240.0,
        _ if char.is_uppercase() => 175.0,
        _ => 125.0,
    };
    text.chars().map(char).sum::<f64>() + MARGIN
}

/// `page` is the width of the text.
pub(crate) fn styles(look: &Look, page: usize) -> String {
    let font = &look.font;
    // Word counts in half points, and in 240ths of a line.
    let (text, line) = (look.size * 2, look.spacing * 240 / 100);
    let (title, cell) = (text + 14, text - 2);
    let mut xml = format!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:eastAsia="{font}" w:cs="{font}"/><w:sz w:val="{text}"/><w:szCs w:val="{text}"/><w:lang w:val="vi-VN"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:before="240" w:after="360"/><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:sz w:val="{title}"/><w:szCs w:val="{title}"/></w:rPr></w:style>"#,
    );
    for (level, more) in [(1, 6), (2, 2), (3, 0), (4, 0), (5, 0), (6, 0)] {
        let size = text + more;
        let italic = if level > 3 { "<w:i/>" } else { "" };
        let _ = write!(
            xml,
            r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:numPr><w:ilvl w:val="{0}"/><w:numId w:val="2"/></w:numPr><w:spacing w:before="240" w:after="120"/><w:outlineLvl w:val="{0}"/></w:pPr><w:rPr><w:b/>{italic}<w:sz w:val="{size}"/><w:szCs w:val="{size}"/></w:rPr></w:style>"#,
            level - 1
        );
    }
    for level in 1..=3 {
        let _ = write!(
            xml,
            r#"<w:style w:type="paragraph" w:styleId="TOC{level}"><w:name w:val="toc {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="39"/><w:pPr><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="{page}"/></w:tabs><w:spacing w:after="60"/><w:ind w:left="{}"/></w:pPr></w:style>"#,
            (level - 1) * 260
        );
    }
    xml.push_str(&r#"<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/></w:style><w:style w:type="paragraph" w:customStyle="1" w:styleId="TableText"><w:name w:val="Table Text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="40" w:after="40" w:line="252" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="CELL"/><w:szCs w:val="CELL"/></w:rPr></w:style><w:style w:type="paragraph" w:customStyle="1" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F3F4EE"/><w:spacing w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr></w:style><w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:tblPr><w:tblBorders>"#.replace("CELL", &cell.to_string()));
    for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        let _ = write!(
            xml,
            r#"<w:{side} w:val="single" w:sz="4" w:space="0" w:color="8A948F"/>"#
        );
    }
    xml.push_str("</w:tblBorders></w:tblPr></w:style></w:styles>");
    xml
}

/// Definition 0 has bullets, 1 numbers, 2 the numbers of headings. Every numbered list starts again.
pub(crate) fn numbering(lists: &[u64]) -> String {
    let mut xml = String::from(
        r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    );
    for kind in 0..3 {
        let _ = write!(
            xml,
            r#"<w:abstractNum w:abstractNumId="{kind}"><w:multiLevelType w:val="multilevel"/>"#
        );
        for level in 0..9 {
            let left = (level + 1) * 425;
            let (format, text, indent) = match kind {
                0 => (
                    "bullet",
                    if level % 2 == 0 { "•" } else { "–" }.to_string(),
                    format!(r#"<w:ind w:left="{left}" w:hanging="283"/>"#),
                ),
                1 => (
                    "decimal",
                    format!("%{}.", level + 1),
                    format!(r#"<w:ind w:left="{left}" w:hanging="425"/>"#),
                ),
                _ => {
                    let numbers: Vec<String> =
                        (1..=level + 1).map(|level| format!("%{level}")).collect();
                    (
                        "decimal",
                        format!("{}.", numbers.join(".")),
                        r#"<w:ind w:left="0" w:firstLine="0"/>"#.into(),
                    )
                }
            };
            let style = if kind == 2 && level < 6 {
                format!(
                    r#"<w:pStyle w:val="Heading{}"/><w:suff w:val="space"/>"#,
                    level + 1
                )
            } else {
                String::new()
            };
            let _ = write!(
                xml,
                r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{format}"/>{style}<w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr>{indent}</w:pPr></w:lvl>"#
            );
        }
        xml.push_str("</w:abstractNum>");
    }
    xml.push_str(r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="2"/></w:num>"#);
    let mut numbers = String::new();
    for (index, start) in lists.iter().enumerate() {
        let id = index + FIRST_LIST;
        let _ = write!(
            numbers,
            r#"<w:num w:numId="{id}"><w:abstractNumId w:val="1"/>"#
        );
        for level in 0..9 {
            let _ = write!(
                numbers,
                r#"<w:lvlOverride w:ilvl="{level}"><w:startOverride w:val="{start}"/></w:lvlOverride>"#
            );
        }
        numbers.push_str("</w:num>");
    }
    xml.push_str(&numbers);
    xml.push_str(r#"</w:numbering>"#);
    xml
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn diagrams_become_pictures() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "# SRS\n\n```usecase\nBệnh nhân -> UC01\nUC01: Đặt \"lịch\"\n```\n\n*Hình 1. Sơ đồ*\n\n```usecase\nsai\n```\n\n```flowchart\nB1: Ký \"tên\"\nBắt đầu -> B1 -> Kết thúc\n```\n";
        let data = write(text, &files, &Look::default()).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let names: Vec<_> = zip
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        let pictures = names.iter().filter(|name| name.contains("media"));
        assert_eq!(
            pictures.collect::<Vec<_>>(),
            ["word/media/image1.png", "word/media/image2.png"]
        );
        let mut document = String::new();
        let mut part = zip.by_name("word/document.xml").unwrap();
        std::io::Read::read_to_string(&mut part, &mut document).unwrap();
        assert!(document.contains(r#"r:embed="picture1""#), "{document}");
        assert!(document.contains("UC01 Đặt &quot;lịch&quot;"), "{document}");
        assert!(
            document.contains("B1 Ký &quot;tên&quot; → Kết thúc"),
            "{document}"
        );
        assert!(document.contains(r#"<w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:i/>"#));
        // What cannot be drawn is not lost.
        assert!(document.contains(">sai</w:t>"), "{document}");
    }

    #[test]
    fn official_papers_keep_their_form() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let document = |text: &str| {
            let data = write(text, &files, &Look::default()).unwrap();
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
            let mut document = String::new();
            let mut part = zip.by_name("word/document.xml").unwrap();
            std::io::Read::read_to_string(&mut part, &mut document).unwrap();
            document
        };
        let paper = document(
            "**CỘNG HÒA**\n\nĐộc lập\n\n# BIÊN BẢN\n\n## I. Thành phần\n\nA\n\n## II. Kết luận\n\nLập 02 bản.\n\n| BÊN A | BÊN B |\n|---|---|\n| (Ký, ghi rõ họ tên) | (Ký, ghi rõ họ tên) |\n",
        );
        // The motto stands in the middle above the title, and the chapters keep their own numbers.
        let motto = paper.find(r#"<w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/>"#);
        assert!(motto < paper.find(r#"w:val="Title""#), "{paper}");
        assert_eq!(paper.matches(r#"<w:numId w:val="0"/>"#).count(), 2);
        assert!(!paper.contains("TableGrid"), "{paper}");
        let end = &paper[..paper.find("Lập 02 bản").unwrap()];
        assert!(end[end.rfind("<w:p>").unwrap()..].contains("keepNext"));
        let usual =
            document("# SRS\n\n## Phạm vi\n\n## 3 vai trò\n\n| A | B |\n|---|---|\n| (Ký) | 1 |\n");
        assert!(!usual.contains(r#"<w:numId w:val="0"/>"#), "{usual}");
        assert!(usual.contains("TableGrid"), "{usual}");
    }

    #[test]
    fn files_look_the_way_the_user_wants() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let parts = |look: &Look| {
            let text = "# SRS\n\n## Một\n\n| Mã | Tên |\n|---|---|\n| 1 | hai |\n";
            let data = write(text, &files, look).unwrap();
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
            ["document", "styles", "header1"].map(|name| {
                let mut part = String::new();
                let mut file = zip.by_name(&format!("word/{name}.xml")).unwrap();
                file.read_to_string(&mut part).unwrap();
                part
            })
        };
        let [document, styles, _] = parts(&Look::default());
        assert!(document.contains(r#"<w:tblW w:w="9354""#) && !document.contains("header1"));
        assert!(styles.contains(r#"w:ascii="Times New Roman""#));
        assert!(styles.contains(r#"<w:sz w:val="26"/>"#) && styles.contains(r#"w:line="288""#));
        let look = Look {
            font: "Arial".into(),
            size: 12,
            spacing: 150,
            margins: Margins::Official,
            header: " Công ty A & B ".into(),
            numbers: false,
            ..Look::default()
        };
        let [document, styles, header] = parts(&look);
        assert!(
            document.contains(r#"<w:tblW w:w="9071""#) && document.contains(r#"w:left="1701""#)
        );
        assert!(document.contains("header1") && !document.contains("footer1"));
        assert!(header.contains("Công ty A &amp; B"), "{header}");
        assert!(styles.contains(r#"w:ascii="Arial""#) && styles.contains(r#"w:line="360""#));
        assert!(!styles.contains("CELL") && styles.contains(r#"<w:sz w:val="22"/>"#));
        // A file with settings can say anything.
        let odd = Look {
            font: "\"><x".into(),
            size: 900,
            ..Look::default()
        };
        let [_, styles, _] = parts(&odd);
        assert!(
            styles.contains(r#"w:ascii="Times New Roman""#) && styles.contains(r#"w:val="32""#)
        );
    }

    #[test]
    fn columns_have_room_for_their_ids() {
        let cell = |text: &str| {
            vec![Span {
                text: text.into(),
                ..Span::default()
            }]
        };
        let long = "Hệ thống báo lỗi khi trùng giờ. ".repeat(5);
        let rows = [
            vec![cell("Mã"), cell("Bước"), cell("Kết quả"), cell("Nguồn")],
            vec![
                cell("TC_DANGNHAP_001"),
                cell(&long),
                cell(&long),
                cell(&long),
            ],
        ];
        let found = widths(&Grid::of(&rows), 9354, 1.0);
        // What the id needs and hardly more, and the long texts share the rest.
        let needed = line_width("TC_DANGNHAP_001") as usize;
        assert!((needed..needed + 100).contains(&found[0]), "{found:?}");
        assert!(found[1..].iter().all(|width| *width > 2000), "{found:?}");
        // Too many words that do not fit share the page.
        let row = vec![cell("TC_DANGNHAP_001"); 12];
        let found = widths(&Grid::of(&[row]), 9354, 1.0);
        assert!(found.iter().sum::<usize>() <= 9354, "{found:?}");
        // A long name leaves room for the sentences beside it.
        let head = [
            "STT",
            "Nội dung",
            "Đề xuất",
            "Ảnh hưởng tới",
            "Người trả lời",
        ];
        let ask = "Số điện thoại trùng hồ sơ cũ chưa có tài khoản thì xử lý thế nào?";
        let row = [
            "1",
            ask,
            "Có, cột terms_accepted_at",
            "SMS_WELCOME_TEMPLATE",
            "Phòng khám",
        ];
        let rows = [head.map(cell).to_vec(), row.map(cell).to_vec()];
        let found = widths(&Grid::of(&rows), 9354, 1.0);
        assert!(found[1] > 2000, "{found:?}");
    }

    fn document_of(text: &str) -> String {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let data = write(text, &files, &Look::default()).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let mut document = String::new();
        let mut part = zip.by_name("word/document.xml").unwrap();
        part.read_to_string(&mut document).unwrap();
        document
    }

    #[test]
    fn names_of_groups_and_tables_take_a_whole_row() {
        let document = document_of(
            "| Request body | | |\n|---|---|---|\n| **STT** | **Trường** | **Kiểu** |\n| ## Người dùng |\n| ### Email |\n| 1 | email | String |\n",
        );
        let rows: Vec<&str> = document.split("<w:tr>").skip(1).collect();
        let [title, head, group, deeper, cells] = rows[..] else {
            panic!("{document}")
        };
        for row in [title, group, deeper] {
            assert!(row.contains(r#"<w:gridSpan w:val="3"/>"#), "{row}");
            assert_eq!(row.matches("<w:tc>").count(), 1, "{row}");
        }
        for row in [title, head] {
            assert!(row.contains("<w:tblHeader/>"), "{row}");
        }
        assert!(
            !group.contains("<w:tblHeader/>") && !group.contains('#'),
            "{group}"
        );
        assert!(deeper.contains(r#"<w:ind w:left="170"/>"#), "{deeper}");
        assert!(group.contains("<w:keepNext/>") && deeper.contains("<w:keepNext/>"));
        assert_eq!(cells.matches("<w:tc>").count(), 3);
        assert!(
            !cells.contains("w:shd") && !cells.contains("<w:b/>"),
            "{cells}"
        );
    }

    #[test]
    fn a_step_can_hold_everything_that_a_page_can() {
        let document = document_of(
            "| STT | Xử lý |\n|---|---|\n\n1. **Tìm lịch**\n\n   ```sql\n   SELECT 1\n   ```\n\n   - Không có: báo lỗi\n\n   | Trường | Kiểu |\n   |---|---|\n   | id | Số |\n2. ## Lưu\n",
        );
        let body = document.split_once("<w:tbl>").unwrap().1;
        // The table inside of the first step is written before the second one begins.
        assert_eq!(body.matches("<w:tbl>").count(), 1, "{body}");
        let (first, second) = body.split_once(">2</w:t>").unwrap();
        assert!(first.contains("SELECT 1") && first.contains("Không có: báo lỗi"));
        assert!(first.contains(r#"<w:numId w:val="1"/>"#), "{first}");
        assert_eq!(first.matches("</w:tbl>").count(), 1);
        // A heading in a cell is no chapter.
        assert!(!second.contains("Heading"), "{second}");
        // The room for the inner table is that of its cell.
        let widths: Vec<usize> = body
            .split(r#"<w:tblW w:w=""#)
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap().parse().unwrap())
            .collect();
        assert!(widths[1] < widths[0], "{widths:?}");
        // Cells end with a paragraph.
        assert!(!document.contains("</w:tbl></w:tc>"));
    }

    #[test]
    fn word_files_can_be_read_back() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.txt"), "x").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "# SRS <An & Tâm>\n\n[TOC]\n\n## Giới thiệu\n\nMỗi ca 20 phút [[a.txt:1]]\u{1}\n\n1. Một\n2. Hai\n\n| Mã | Tên |\n|---|---|\n| UC01 | Đặt lịch<br>Hủy lịch |\n";
        let data = write(text, &files, &Look::default()).unwrap();
        let reading = crate::reading::read("a.docx", &data).unwrap();
        let texts: Vec<_> = reading
            .passages
            .iter()
            .map(|passage| &passage.text[..])
            .collect();
        for expected in [
            "SRS <An & Tâm>",
            "Giới thiệu",
            "Mỗi ca 20 phút [1, dòng 1]",
            "Nguồn trích dẫn",
            "[1] a.txt",
        ] {
            assert!(texts.contains(&expected), "{expected}: {texts:?}");
        }
        assert!(
            texts.iter().any(|text| text.starts_with("UC01 | Đặt lịch")),
            "{texts:?}"
        );
    }
}
