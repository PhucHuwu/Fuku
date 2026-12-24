//! Writes a document as a Word file.

use std::{
    fmt::Write as _,
    io::{Cursor, Write as _},
    sync::LazyLock,
};

use fuku_diagram::Diagram;
use regex::Regex;
use serde::{Deserialize, Serialize};
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{
    Files, Result,
    columns::{Column, share},
    markdown::{Block, Parsed, Span, parse, plain},
    pictures,
};

/// Width of an A4 page, in twentieths of a point.
const PAPER: usize = 11906;
/// Letters are about this much wider than those of Times New Roman, which the widths of columns are made for.
const WIDER: [(&str, f64); 2] = [("Arial", 1.12), ("Calibri", 1.02)];
/// Fonts that every Word has and that can write Vietnamese.
const FONTS: [&str; 3] = ["Times New Roman", "Arial", "Calibri"];
/// List 1 has bullets and list 2 numbers the headings.
const FIRST_LIST: usize = 3;
const NARROWEST: f64 = 700.0;
/// Between the text of a cell and its lines, on both sides together.
const MARGIN: f64 = 240.0;
/// Longer ones, such as paths of files, may break. In characters.
const LONGEST_WORD: usize = 20;
/// Tallest picture in points, so that its heading and caption fit on the same page.
const TALLEST: f32 = 600.0;
/// The same for a picture that is higher than wide, such as a screenshot of a phone.
const TALLEST_PICTURE: f32 = 380.0;
/// Pixels for every unit of a drawing, enough for sharp prints.
const SHARPNESS: f32 = 3.0;
/// Longer paragraphs above the title are text, not a motto. In characters.
const LONGEST_ABOVE: usize = 120;
/// Empty lines to sign on.
const SIGNATURE_LINES: usize = 3;
/// Headings that bring their number, such as "II. Nội dung", "Điều 3" or "2.1 Phạm vi".
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?i:phần|chương|mục|điều|bài) (?:\d+|[IVXLC]+)\b|(?:\d+|[IVXLC]+|[A-Z])[.)] |\d+(?:\.\d+)+\.? )",
    )
    .unwrap()
});

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/></Types>"#;
const RELATIONS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
const PARTS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/><Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>"#;
const FOOTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t xml:space="preserve">Trang </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:ftr>"#;

/// How the user wants Word files to look.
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
        }
    }
}

impl Look {
    /// Only what Word can show, whatever a file with settings says.
    fn checked(&self) -> Self {
        let font = FONTS.iter().find(|font| **font == self.font);
        Self {
            font: (*font.unwrap_or(&FONTS[0])).into(),
            size: self.size.clamp(10, 16),
            spacing: self.spacing.clamp(100, 200),
            header: self.header.trim().into(),
            ..self.clone()
        }
    }

    /// Top and bottom, left, right.
    fn sides(&self) -> (usize, usize, usize) {
        match self.margins {
            Margins::Usual => (1276, 1418, 1134),
            Margins::Official => (1134, 1701, 1134),
            Margins::Narrow => (1021, 1021, 1021),
        }
    }

    /// Width of the text, in twentieths of a point.
    fn width(&self) -> usize {
        let (_, left, right) = self.sides();
        PAPER - left - right
    }

    /// How much wider the text of tables is than at 12 points.
    fn scale(&self) -> f64 {
        let wider = WIDER.iter().find(|(font, _)| *font == self.font);
        wider.map_or(1.0, |(_, wider)| *wider) * (self.size - 1) as f64 / 12.0
    }
}

pub fn write(text: &str, files: &Files, look: &Look) -> Result<Vec<u8>> {
    let look = look.checked();
    let Parsed {
        mut blocks,
        sources,
    } = parse(text, files);
    // A single heading at the top is the title, and the chapters below it are the first level.
    let tops = blocks
        .iter()
        .filter(|block| matches!(block, Block::Heading(1, _)))
        .count();
    // Official papers have the motto of the country or the name of the office above it.
    let above = |block: &&Block| matches!(block, Block::Paragraph(spans) if plain(spans).chars().count() < LONGEST_ABOVE);
    let above = blocks.iter().take_while(above).count();
    let titled = tops == 1 && matches!(blocks.get(above), Some(Block::Heading(1, _)));
    let above = if titled { above } else { 0 };
    if !sources.is_empty() {
        let line = |(index, path): (usize, &String)| {
            Block::Paragraph(vec![Span {
                text: format!("[{}] {path}", index + 1),
                ..Span::default()
            }])
        };
        blocks.push(Block::Heading(
            1 + usize::from(titled),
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
        shift: usize::from(titled),
        numbered: true,
        pictures: Vec::new(),
        files,
        page: look.width(),
        scale: look.scale(),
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
    // A template of the user may number its chapters in its own way, such as "II." or "Điều 3".
    let chapters = writer.headings.iter().filter(|(level, _)| *level == 1);
    let (own, all) = chapters.fold((0, 0), |(own, all), (_, text)| {
        (own + usize::from(NUMBERED.is_match(text)), all + 1)
    });
    writer.numbered = own * 2 <= all;
    for block in &blocks[..above] {
        if let Block::Paragraph(spans) = block {
            writer.paragraph(r#"<w:jc w:val="center"/>"#, spans);
        }
    }
    writer.blocks(&blocks[above..], 0);
    let (top, left, right) = look.sides();
    let mut edges = String::new();
    if !look.header.is_empty() {
        edges.push_str(r#"<w:headerReference w:type="default" r:id="rId4"/>"#);
    }
    if look.numbers {
        edges.push_str(r#"<w:footerReference w:type="default" r:id="rId3"/>"#);
    }
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><w:body>{}<w:sectPr>{edges}<w:pgSz w:w="{PAPER}" w:h="16838"/><w:pgMar w:top="{top}" w:right="{right}" w:bottom="{top}" w:left="{left}" w:header="709" w:footer="567" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        writer.xml
    );
    let mut parts = String::from(PARTS);
    for (index, (kind, _)) in writer.pictures.iter().enumerate() {
        let number = index + 1;
        let _ = write!(
            parts,
            r#"<Relationship Id="picture{number}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image{number}.{kind}"/>"#
        );
    }
    parts.push_str("</Relationships>");
    let (styles, numbering) = (styles(&look), numbering(&writer.lists));
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p>{}</w:p></w:hdr>"#,
        runs(&[Span {
            text: look.header.clone(),
            ..Span::default()
        }])
    );
    let mut content = vec![
        ("[Content_Types].xml".to_string(), TYPES.as_bytes()),
        ("_rels/.rels".into(), RELATIONS.as_bytes()),
        ("word/_rels/document.xml.rels".into(), parts.as_bytes()),
        ("word/document.xml".into(), document.as_bytes()),
        ("word/styles.xml".into(), styles.as_bytes()),
        ("word/numbering.xml".into(), numbering.as_bytes()),
        ("word/footer1.xml".into(), FOOTER.as_bytes()),
        ("word/header1.xml".into(), header.as_bytes()),
    ];
    for (index, (kind, data)) in writer.pictures.iter().enumerate() {
        content.push((format!("word/media/image{}.{kind}", index + 1), data));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in content {
        zip.start_file(name, SimpleFileOptions::default())
            .map_err(|error| error.to_string())?;
        zip.write_all(content).map_err(|error| error.to_string())?;
    }
    Ok(zip
        .finish()
        .map_err(|error| error.to_string())?
        .into_inner())
}

/// Such as "(Ký, ghi rõ họ tên)".
fn is_signature(text: &str) -> bool {
    text.to_lowercase().starts_with("(ký")
}

/// Whether a table is the end of a paper that people sign.
fn signed(rows: &[Vec<Vec<Span>>]) -> bool {
    let signs = |row: &Vec<Vec<Span>>| row.iter().all(|cell| is_signature(plain(cell).trim()));
    rows.iter().skip(1).any(|row| !row.is_empty() && signs(row))
}

struct Writer<'a> {
    /// Level and text, for the table of contents.
    headings: Vec<(usize, String)>,
    next_heading: usize,
    /// First number of every numbered list.
    lists: Vec<u64>,
    /// 1 when the first heading is the title.
    shift: usize,
    /// Whether Word numbers the headings.
    numbered: bool,
    /// End of the file name, and the content.
    pictures: Vec<(&'static str, Vec<u8>)>,
    files: &'a Files,
    /// Width of the text, in twentieths of a point.
    page: usize,
    /// Of the text in tables, compared to 12 points.
    scale: f64,
    xml: String,
}

impl Writer<'_> {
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
                    self.paragraph(r#"<w:jc w:val="center"/>"#, spans);
                }
                // Signatures do not stand on a page of their own.
                (_, Block::Paragraph(spans)) if signs => {
                    self.paragraph(&format!("<w:keepNext/>{}", left(indent)), spans);
                }
                _ => self.block(block, indent),
            }
        }
    }

    /// A drawing in the size of a page at most. Text that cannot be drawn stays text.
    fn diagram(&mut self, kind: &str, text: &str, caption: bool) {
        let drawn = Diagram::parse(kind, text).and_then(|diagram| {
            let picture = diagram.draw();
            Ok((picture.png(SHARPNESS)?, picture, diagram.describe()))
        });
        let Ok((data, picture, words)) = drawn else {
            return self.block(&Block::Code(text.into()), 0);
        };
        let size = (picture.width, picture.height);
        self.insert("png", data, size, TALLEST, &words, caption);
    }

    /// A picture of the project. One that is missing leaves its description.
    fn picture(&mut self, path: &str, words: &str, caption: bool) {
        let found = self.files.picture(path).ok();
        let found = found.and_then(|(kind, data)| Some((pictures::size(&data)?, kind, data)));
        let Some(((width, height), kind, data)) = found else {
            let text = format!("[Thiếu ảnh {path}]");
            let span = Span {
                text,
                ..Span::default()
            };
            return self.paragraph(r#"<w:jc w:val="center"/>"#, &[span]);
        };
        let size = (width as f32, height as f32);
        self.insert(kind, data, size, TALLEST_PICTURE, words, caption);
    }

    /// `size` has 96 units to the inch, and `tallest` is in points.
    fn insert(
        &mut self,
        kind: &'static str,
        data: Vec<u8>,
        size: (f32, f32),
        tallest: f32,
        words: &str,
        caption: bool,
    ) {
        self.pictures.push((kind, data));
        let number = self.pictures.len();
        let (width, height) = (size.0 * 0.75, size.1 * 0.75);
        // Word counts 12700 to the point.
        let scale = (self.page as f32 / 20.0 / width)
            .min(tallest / height)
            .min(1.0)
            * 12700.0;
        let (width, height) = ((width * scale) as usize, (height * scale) as usize);
        let next = if caption { "<w:keepNext/>" } else { "" };
        let _ = write!(
            self.xml,
            r#"<w:p><w:pPr>{next}<w:jc w:val="center"/></w:pPr><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{width}" cy="{height}"/><wp:docPr id="{number}" name="Picture {number}" descr="{}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{number}" name="image{number}.{kind}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="picture{number}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
            escape(words)
        );
    }

    fn block(&mut self, block: &Block, indent: usize) {
        match block {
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
                    r#"<w:p><w:pPr><w:pStyle w:val="Heading{level}"/>{number}</w:pPr><w:bookmarkStart w:id="{mark}" w:name="_Toc{mark}"/>{}<w:bookmarkEnd w:id="{mark}"/></w:p>"#,
                    runs(spans)
                );
            }
            Block::Paragraph(spans) => {
                // A line in bold introduces what follows it.
                let label = !spans.is_empty() && spans.iter().all(|span| span.bold);
                let next = if label { "<w:keepNext/>" } else { "" };
                self.paragraph(&format!("{next}{}", left(indent)), spans);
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
            Block::Code(text) => {
                let span = Span {
                    text: text.clone(),
                    ..Span::default()
                };
                self.paragraph(r#"<w:pStyle w:val="Code"/>"#, &[span]);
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

    fn item(&mut self, blocks: &[Block], list: usize, indent: usize) {
        let level = indent.min(8);
        let mark = format!(
            r#"<w:pStyle w:val="ListParagraph"/><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{list}"/></w:numPr>"#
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
            "<w:p><w:pPr>{properties}</w:pPr>{}</w:p>",
            runs(spans)
        );
    }

    /// Who signs, side by side and without lines, with room for the signatures.
    fn signatures(&mut self, rows: &[Vec<Vec<Span>>]) {
        let count = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let page = self.page;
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

    fn table(&mut self, rows: &[Vec<Vec<Span>>]) {
        let page = self.page;
        let widths = widths(rows, page, self.scale);
        self.xml
            .push_str(r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/>"#);
        let _ = write!(
            self.xml,
            r#"<w:tblW w:w="{page}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>"#
        );
        for width in &widths {
            let _ = write!(self.xml, r#"<w:gridCol w:w="{width}"/>"#);
        }
        self.xml.push_str("</w:tblGrid>");
        for (index, row) in rows.iter().enumerate() {
            let head = index == 0;
            self.xml.push_str(if head {
                "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>"
            } else {
                "<w:tr><w:trPr><w:cantSplit/></w:trPr>"
            });
            // The start of a table stays on one page, together with the heading above it.
            let style = if index < 2 && index + 1 < rows.len() {
                r#"<w:pStyle w:val="TableText"/><w:keepNext/>"#
            } else {
                r#"<w:pStyle w:val="TableText"/>"#
            };
            for (width, cell) in widths.iter().zip(row) {
                let _ = write!(
                    self.xml,
                    r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>"#
                );
                if head {
                    self.xml
                        .push_str(r#"<w:shd w:val="clear" w:color="auto" w:fill="EEF0F3"/>"#);
                }
                self.xml.push_str("</w:tcPr>");
                let cell: Vec<Span> = cell
                    .iter()
                    .map(|span| Span {
                        bold: span.bold || head,
                        ..span.clone()
                    })
                    .collect();
                self.paragraph(style, &cell);
                self.xml.push_str("</w:tc>");
            }
            self.xml.push_str("</w:tr>");
        }
        // Word joins tables that follow each other directly.
        self.xml
            .push_str(r#"</w:tbl><w:p><w:pPr><w:pStyle w:val="TableText"/></w:pPr></w:p>"#);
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
                r#"<w:hyperlink w:anchor="_Toc{mark}" w:history="1"><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:hyperlink>"#,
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

/// A line in italics right below a picture.
fn is_caption(block: &Block) -> bool {
    matches!(block, Block::Paragraph(spans) if !spans.is_empty() && spans.iter().all(|span| span.italic))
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

fn escape(text: &str) -> String {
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
fn widths(rows: &[Vec<Vec<Span>>], page: usize, scale: f64) -> Vec<usize> {
    let count = rows.first().map_or(0, Vec::len).max(1);
    let column = |column: usize| {
        let texts = rows.iter().filter_map(|row| row.get(column));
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
    let mut columns: Vec<Column> = (0..count).map(column).collect();
    let whole = page as f64;
    let page = whole / scale;
    let needed: f64 = columns.iter().map(|column| column.width).sum();
    if needed < page {
        share(&mut columns, page - needed, 100.0, MARGIN);
    }
    // The table is as wide as the page, whether the words need less or more than that.
    let total: f64 = columns.iter().map(|column| column.width).sum();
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

fn styles(look: &Look) -> String {
    let page = look.width();
    let font = &look.font;
    // Word counts in half points, and in 240ths of a line.
    let (text, line) = (look.size * 2, look.spacing * 240 / 100);
    let (title, cell) = (text + 14, text - 2);
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:eastAsia="{font}" w:cs="{font}"/><w:sz w:val="{text}"/><w:szCs w:val="{text}"/><w:lang w:val="vi-VN"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:before="240" w:after="360"/><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:sz w:val="{title}"/><w:szCs w:val="{title}"/></w:rPr></w:style>"#,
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
    xml.push_str(&r#"<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style><w:style w:type="paragraph" w:customStyle="1" w:styleId="TableText"><w:name w:val="Table Text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="40" w:after="40" w:line="252" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="CELL"/><w:szCs w:val="CELL"/></w:rPr></w:style><w:style w:type="paragraph" w:customStyle="1" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F3F4EE"/><w:spacing w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr></w:style><w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:tblPr><w:tblBorders>"#.replace("CELL", &cell.to_string()));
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
fn numbering(lists: &[u64]) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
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
        let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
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
            let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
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
            let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
            ["document", "styles", "header1"].map(|name| {
                let mut part = String::new();
                let mut file = zip.by_name(&format!("word/{name}.xml")).unwrap();
                file.read_to_string(&mut part).unwrap();
                part
            })
        };
        let [document, styles, _] = parts(&Look::default());
        assert!(document.contains(r#"<w:tblW w:w="9354""#) && !document.contains("rId4"));
        assert!(styles.contains(r#"w:ascii="Times New Roman""#));
        assert!(styles.contains(r#"<w:sz w:val="26"/>"#) && styles.contains(r#"w:line="288""#));
        let look = Look {
            font: "Arial".into(),
            size: 12,
            spacing: 150,
            margins: Margins::Official,
            header: " Công ty A & B ".into(),
            numbers: false,
        };
        let [document, styles, header] = parts(&look);
        assert!(
            document.contains(r#"<w:tblW w:w="9071""#) && document.contains(r#"w:left="1701""#)
        );
        assert!(document.contains("rId4") && !document.contains("rId3"));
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
        let found = widths(&rows, 9354, 1.0);
        // What the id needs and hardly more, and the long texts share the rest.
        let needed = line_width("TC_DANGNHAP_001") as usize;
        assert!((needed..needed + 100).contains(&found[0]), "{found:?}");
        assert!(found[1..].iter().all(|width| *width > 2000), "{found:?}");
        // Too many words that do not fit share the page.
        let row = vec![cell("TC_DANGNHAP_001"); 12];
        let found = widths(&[row], 9354, 1.0);
        assert!(found.iter().sum::<usize>() <= 9354, "{found:?}");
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
