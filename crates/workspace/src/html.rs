//! Writes a document as HTML: a page that opens in every browser, or a text for a field of another program.

use std::fmt::Write as _;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use fuku_diagram::Diagram;

use crate::{
    Files,
    grid::{Cell, Grid, Row},
    layout::{Frame, is_caption, signed},
    markdown::{Block, Parsed, Span, parse, plain},
    word::escape,
};

const STYLE: &str = include_str!("page.css");
/// Deeper headings are left out of the contents.
const DEEPEST: usize = 3;
/// A table with so many columns is wider than a page.
const MANY: usize = 7;

struct Writer<'a> {
    /// Where pictures come from. A field of another program only gets their names.
    files: Option<&'a Files>,
    /// How many levels of the document stand above its chapters.
    shift: usize,
    /// The number of the chapter, of the section in it, and so on. Empty when nothing is numbered.
    numbers: Vec<usize>,
    /// Level and text of the headings, for the contents.
    headings: Vec<(usize, String)>,
    html: String,
}

/// The whole document in one file, without scripts and without anything from the internet. `name` is used when it
/// has no title. Sheets of an Excel file get no numbers.
pub(crate) fn page(name: &str, text: &str, files: &Files, sheets: bool, font: &str) -> String {
    let Parsed {
        blocks, sources, ..
    } = parse(text, files);
    let frame = Frame::of(&blocks);
    let named = match blocks.get(frame.above) {
        Some(Block::Heading(_, spans)) if frame.titled => plain(spans),
        _ => String::new(),
    };
    let mut writer = Writer {
        files: Some(files),
        shift: frame.shift,
        numbers: Vec::new(),
        headings: Vec::new(),
        html: String::new(),
    };
    if frame.numbered && !sheets {
        writer.numbers = vec![0; 6];
    }
    for block in &blocks[..frame.above] {
        if let Block::Paragraph(spans) = block {
            writer.add(&format!("<p class=\"middle\">{}</p>\n", inline(spans)));
        }
    }
    let title = if named.is_empty() { name } else { &named };
    writer.add(&format!("<h1 class=\"title\">{}</h1>\n", escape(title)));
    writer.blocks(&blocks[frame.above + usize::from(frame.titled)..]);
    if !sources.is_empty() {
        let list = sources.iter().map(|path| vec![paragraph(path)]);
        let name = Span {
            text: "Nguồn trích dẫn".into(),
            ..Span::default()
        };
        writer.block(&Block::Heading(1 + frame.shift, vec![name]));
        writer.block(&Block::List {
            start: Some(1),
            items: list.collect(),
        });
    }
    let mut contents = String::new();
    for (at, (level, text)) in writer.headings.iter().enumerate() {
        let deep = level.saturating_sub(2);
        let open = r#"<div class="deep">"#.repeat(deep);
        let close = "</div>".repeat(deep);
        let text = escape(text);
        let _ = writeln!(
            contents,
            r##"<li>{open}<a href="#muc-{at}">{text}</a>{close}</li>"##
        );
    }
    if !contents.is_empty() {
        contents = format!(
            "<nav><details open><summary>Mục lục</summary><ul>\n{contents}</ul></details></nav>\n"
        );
    }
    let (title, body) = (escape(title), writer.html);
    let class = if sheets { r#" class="wide""# } else { "" };
    format!(
        "<!doctype html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n<style>\n:root {{ --font: \"{font}\"; }}\n{STYLE}</style>\n</head>\n<body>\n{contents}<main{class}>\n{body}</main>\n</body>\n</html>\n"
    )
}

/// A part of a document for a field that takes HTML. It should hold no drawings.
pub(crate) fn fragment(blocks: &[Block]) -> String {
    let mut writer = Writer {
        files: None,
        shift: 1,
        numbers: Vec::new(),
        headings: Vec::new(),
        html: String::new(),
    };
    writer.blocks(blocks);
    writer.html
}

fn paragraph(text: &str) -> Block {
    Block::Paragraph(vec![Span {
        text: text.into(),
        ..Span::default()
    }])
}

fn inline(spans: &[Span]) -> String {
    let mut html = String::new();
    for span in spans {
        let tags = [
            (span.bold, "strong"),
            (span.italic, "em"),
            (span.strike, "s"),
            (span.code, "code"),
        ];
        let tags: Vec<&str> = tags
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, tag)| *tag)
            .collect();
        for tag in &tags {
            let _ = write!(html, "<{tag}>");
        }
        let lines = span.text.split('\n').map(escape);
        html.push_str(&lines.collect::<Vec<_>>().join("<br>"));
        for tag in tags.iter().rev() {
            let _ = write!(html, "</{tag}>");
        }
    }
    html
}

impl Writer<'_> {
    fn add(&mut self, html: &str) {
        self.html.push_str(html);
    }

    fn blocks(&mut self, blocks: &[Block]) {
        let mut rest = blocks.iter().peekable();
        while let Some(block) = rest.next() {
            if let Some(html) = self.figure(block) {
                let caption = rest.next_if(|next| self.files.is_some() && is_caption(next));
                self.add(&html);
                if let Some(Block::Paragraph(spans)) = caption {
                    let words = escape(plain(spans).trim());
                    self.add(&format!("<figcaption>{words}</figcaption>"));
                }
                self.add("</figure>\n");
            } else {
                self.block(block);
            }
        }
    }

    /// The start of a figure with a drawing or a picture, when it can be shown here.
    fn figure(&self, block: &Block) -> Option<String> {
        let files = self.files?;
        let (kind, data, width, words) = match block {
            Block::Diagram((kind, text)) => {
                let diagram = Diagram::parse(kind, text).ok()?;
                let picture = diagram.draw();
                let data = picture.svg.into_bytes();
                ("svg+xml", data, picture.width.ceil(), diagram.describe())
            }
            Block::Picture { path, text } => {
                let (kind, data) = files.picture(path).ok()?;
                let (width, _) = crate::pictures::size(&data)?;
                let kind = if kind == "jpg" { "jpeg" } else { kind };
                (kind, data, width as f32, text.clone())
            }
            _ => return None,
        };
        let (data, words) = (STANDARD.encode(data), escape(&words));
        Some(format!(
            r#"<figure><img src="data:image/{kind};base64,{data}" width="{width}" alt="{words}">"#
        ))
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Heading(level, spans) => self.heading(*level, spans),
            Block::Paragraph(spans) => self.add(&format!("<p>{}</p>\n", inline(spans))),
            Block::List { start, items } => {
                let (open, close) = match start {
                    Some(1) => ("<ol>".into(), "</ol>"),
                    Some(start) => (format!(r#"<ol start="{start}">"#), "</ol>"),
                    None => ("<ul>".into(), "</ul>"),
                };
                self.add(&open);
                for item in items {
                    self.add("<li>");
                    self.item(item);
                    self.add("</li>");
                }
                self.add(close);
                self.add("\n");
            }
            Block::Table(rows) => self.table(rows),
            Block::Steps { head, start, items } => self.steps(head, *start, items),
            Block::Code(text) => self.add(&format!("<pre>{}</pre>\n", code(text))),
            Block::Quote(blocks) => {
                self.add("<blockquote>");
                self.blocks(blocks);
                self.add("</blockquote>\n");
            }
            Block::Diagram((_, text)) => {
                self.add(&format!("<pre>{}</pre>\n", code(text)));
            }
            Block::Picture { path, .. } => {
                let path = escape(path);
                self.add(&format!("<p class=\"middle\">[Thiếu ảnh {path}]</p>\n"));
            }
            // A page has its own beside the text.
            Block::Contents => {}
            Block::PageBreak => self.add("<hr>\n"),
        }
    }

    /// What stands in a list or in a cell. A single paragraph needs no element of its own there.
    fn item(&mut self, blocks: &[Block]) {
        match blocks {
            [Block::Paragraph(spans), rest @ ..] => {
                self.add(&inline(spans));
                self.blocks(rest);
            }
            blocks => self.blocks(blocks),
        }
    }

    fn heading(&mut self, level: usize, spans: &[Span]) {
        if self.files.is_none() {
            return self.add(&format!(
                "<p><strong>{}</strong></p>\n",
                escape(&plain(spans))
            ));
        }
        // The title is the only heading of the first level.
        let level = (level + 1).saturating_sub(self.shift).clamp(2, 6);
        let mut text = inline(spans);
        let mut name = plain(spans);
        if !self.numbers.is_empty() {
            let at = level - 2;
            self.numbers[at] += 1;
            self.numbers[at + 1..].fill(0);
            let numbers = self.numbers[..=at].iter().map(ToString::to_string);
            let number = numbers.collect::<Vec<_>>().join(".");
            text = format!("{number}. {text}");
            name = format!("{number}. {name}");
        }
        let id = self.headings.len();
        if level < 2 + DEEPEST {
            self.headings.push((level, name));
            self.add(&format!("<h{level} id=\"muc-{id}\">{text}</h{level}>\n"));
        } else {
            self.add(&format!("<h{level}>{text}</h{level}>\n"));
        }
    }

    fn table(&mut self, rows: &[Vec<Cell>]) {
        let grid = Grid::of(rows);
        let class = match grid.width {
            _ if signed(rows) => "table signatures",
            MANY.. => "table many",
            _ => "table",
        };
        let tops = grid.rows.iter().take_while(|row| row.on_top()).count();
        let (top, rest) = grid.rows.split_at(tops);
        let html =
            |rows: &[Row]| -> String { rows.iter().map(|one| row(one, grid.width)).collect() };
        self.open_table(class);
        if tops > 0 {
            self.add(&format!("<thead>{}</thead>", html(top)));
        }
        self.add(&format!("<tbody>\n{}", html(rest)));
        self.close_table();
    }

    fn open_table(&mut self, class: &str) {
        // Other programs drop the style, and a table without lines is hard to read.
        let table = if self.files.is_some() {
            "<table>"
        } else {
            r#"<table border="1">"#
        };
        self.add(&format!("<div class=\"{class}\">{table}"));
    }

    fn close_table(&mut self) {
        self.add("</tbody></table></div>\n");
    }

    fn steps(&mut self, head: &[Cell], start: u64, items: &[Vec<Block>]) {
        self.open_table("table numbered");
        let head = row(&Row::Head(head), head.len());
        self.add(&format!("<thead>{head}</thead><tbody>\n"));
        for (item, step) in items.iter().zip(start..) {
            self.add(&format!("<tr><td>{step}</td><td>"));
            self.item(item);
            self.add("</td></tr>\n");
        }
        self.close_table();
    }
}

/// `width` is the number of columns that the name of a table or of a group goes over.
fn row(row: &Row, width: usize) -> String {
    let shade = row.shade().unwrap_or(0xFF_FF_FF);
    let cells = match row {
        Row::Title(name) => format!(
            r#"<th colspan="{width}" style="background:#{shade:06x}">{}</th>"#,
            inline(name)
        ),
        Row::Group(level, name) => format!(
            r#"<td colspan="{width}" style="background:#{shade:06x};padding-left:{:.1}em"><strong>{}</strong></td>"#,
            0.6 + *level as f32 * 0.9,
            inline(name)
        ),
        Row::Head(cells) => cells
            .iter()
            .map(|cell| format!("<th>{}</th>", inline(cell)))
            .collect(),
        Row::Cells(cells) => cells
            .iter()
            .map(|cell| format!("<td>{}</td>", inline(cell)))
            .collect(),
    };
    format!("<tr>{cells}</tr>\n")
}

fn code(text: &str) -> String {
    text.lines().map(escape).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str, sheets: bool) -> String {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        page("Tài liệu", text, &files, sheets, "Times New Roman")
    }

    #[test]
    fn a_document_becomes_one_page_with_contents_and_drawings() {
        let html = written(
            "# SRS <Đặt lịch>\n\n[TOC]\n\n## Phạm vi\n\nCó **đậm** & `mã`.\n\n### Trong phạm vi\n\n\
             ```states\n[*] -> Mới\n```\n\n*Hình 1. Vòng đời*\n\n## Yêu cầu\n\n| Mã | Nội dung |\n|---|---|\n| UC01 | Dòng 1<br>Dòng 2 |\n",
            false,
        );
        assert!(html.contains("<title>SRS &lt;Đặt lịch&gt;</title>"));
        assert!(html.contains(r#"<h1 class="title">SRS &lt;Đặt lịch&gt;</h1>"#));
        assert!(html.contains(r#"<h2 id="muc-0">1. Phạm vi</h2>"#));
        assert!(
            html.contains(r##"<div class="deep"><a href="#muc-1">1.1. Trong phạm vi</a></div>"##)
        );
        assert!(html.contains(r#"<h2 id="muc-2">2. Yêu cầu</h2>"#));
        assert!(html.contains("<p>Có <strong>đậm</strong> &amp; <code>mã</code>.</p>"));
        assert!(html.contains(r#"<figure><img src="data:image/svg+xml;base64,"#));
        assert!(html.contains("<figcaption>Hình 1. Vòng đời</figcaption></figure>"));
        assert!(html.contains("<td>Dòng 1<br>Dòng 2</td>"));
        assert!(!html.contains("<script") && !html.contains("http"));
    }

    #[test]
    fn sheets_get_the_name_of_the_document_as_title() {
        let html = written(
            "# Đăng nhập\n\n| Mã |\n|---|\n| TC01 |\n\n# Đặt lịch\n\n| Mã |\n|---|\n| TC02 |\n",
            true,
        );
        assert!(html.contains(r#"<h1 class="title">Tài liệu</h1>"#));
        assert!(html.contains(r#"<h2 id="muc-1">Đặt lịch</h2>"#));
    }

    #[test]
    fn chapters_without_a_title_above_them_are_the_highest() {
        let html = written(
            "## Phạm vi\n\nĐặt lịch.\n\n### Ngoài phạm vi\n\nThanh toán.\n",
            false,
        );
        assert!(html.contains(r#"<h1 class="title">Tài liệu</h1>"#));
        assert!(html.contains(r#"<h2 id="muc-0">1. Phạm vi</h2>"#));
        assert!(html.contains(r#"<h3 id="muc-1">1.1. Ngoài phạm vi</h3>"#));
    }

    #[test]
    fn names_of_groups_and_steps_have_their_own_rows() {
        let html = written(
            "# Giải pháp\n\n| Đầu vào | |\n|---|---|\n| **Trường** | **Kiểu** |\n| # Người dùng |\n| ## Liên hệ |\n| email | String |\n\n\
             | STT | Xử lý |\n|---|---|\n\n1. Tìm lịch\n\n   ```sql\n   SELECT 1\n   ```\n2. Lưu\n",
            false,
        );
        assert!(html.contains(
            r#"<thead><tr><th colspan="2" style="background:#dde1e7">Đầu vào</th></tr>"#
        ));
        assert!(html.contains(r#"padding-left:1.5em"><strong>Liên hệ</strong></td></tr>"#));
        assert!(html.contains(
            "<tr><td>1</td><td>Tìm lịch<pre>SELECT 1</pre>\n</td></tr>\n<tr><td>2</td><td>Lưu</td></tr>"
        ));
        // Without a style the lines and the bold words are left.
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let blocks = parse("| A | B |\n|---|---|\n| # Nhóm |\n", &files).blocks;
        assert!(fragment(&blocks).contains(r#"<table border="1"><thead><tr><th>A</th>"#));
    }

    #[test]
    fn a_field_gets_plain_elements() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let blocks = parse("### Luồng\n\nMở *trước*\n\n1. Mở\n2. Lưu\n", &files).blocks;
        let html = fragment(&blocks);
        assert_eq!(
            html,
            "<p><strong>Luồng</strong></p>\n<p>Mở <em>trước</em></p>\n<ol><li>Mở</li><li>Lưu</li></ol>\n"
        );
    }
}
