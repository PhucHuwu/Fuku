//! Writes a sample as text for the agent: one line per paragraph or table row, each with its id.

use fuku_template::{Cell, Fixed, Item, Kind, Outline, Paragraph, Row};

/// How much the agent reads at a time. Engines cut off longer tool results.
const PAGE: usize = 20_000;
/// Longer paragraphs are cut, so they can only be labelled as a whole.
const LONGEST: usize = 1_500;
/// Of many rows that look alike, these are shown at the start and at the end.
const FIRST_ROWS: usize = 20;
const LAST_ROWS: usize = 3;

/// Stands for a line break inside a paragraph or cell.
pub const LINE_BREAK: &str = "⏎";

/// The sample as text, in pages. There is always at least one.
pub fn pages(outline: &Outline) -> Vec<String> {
    let mut pages = vec![String::new()];
    for line in lines(outline) {
        let page = pages.last_mut().expect("there is always one");
        if !page.is_empty() && page.chars().count() + line.chars().count() > PAGE {
            pages.push(String::new());
        }
        let page = pages.last_mut().expect("there is always one");
        page.push_str(&line);
        page.push('\n');
    }
    pages
}

fn lines(outline: &Outline) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for warning in &outline.warnings {
        out.push(format!("Lưu ý: {warning}"));
    }
    for part in &outline.parts {
        out.push(format!("# {}", part.title));
        out.extend(part.notes.iter().map(|note| format!("Lưu ý: {note}")));
        for item in &part.items {
            add(item, outline.kind, &mut out);
        }
    }
    out
}

fn add(item: &Item, kind: Kind, out: &mut Vec<String>) {
    match item {
        Item::Paragraph(paragraph) => {
            if !paragraph.is_blank() {
                let look = look(paragraph, "Normal");
                out.push(format!("{}{look} {}", paragraph.id, text(paragraph)));
            }
        }
        Item::Table(table) => {
            let what = match kind {
                Kind::Docx => "bảng",
                Kind::Xlsx => "trang tính",
            };
            out.push(format!("{} ({what})", table.id));
            add_rows(&table.rows, kind, out);
        }
        Item::Row(row) => out.push(line(row, kind)),
    }
}

/// Leaves out the middle of long runs of rows that look alike.
fn add_rows(rows: &[Item], kind: Kind, out: &mut Vec<String>) {
    let visible: Vec<&Item> = rows
        .iter()
        .filter(|item| kind == Kind::Docx || !item.is_blank())
        .collect();
    for run in visible.chunk_by(|a, b| shape(a).is_some() && shape(a) == shape(b)) {
        let prepared = matches!(shape(run[0]), Some(Shape::Prepared));
        let (first, last) = if prepared {
            (1, 1)
        } else {
            (FIRST_ROWS, LAST_ROWS)
        };
        if run.len() <= first + last + 1 {
            run.iter().for_each(|item| add(item, kind, out));
            continue;
        }
        let hidden = &run[first..run.len() - last];
        run[..first].iter().for_each(|item| add(item, kind, out));
        let what = if prepared {
            "dòng trống có sẵn công thức"
        } else {
            "dòng cùng dạng"
        };
        out.push(format!(
            "… lược bớt {} {what}, từ {} đến {}",
            hidden.len(),
            hidden[0].id(),
            hidden[hidden.len() - 1].id()
        ));
        run[run.len() - last..]
            .iter()
            .for_each(|item| add(item, kind, out));
    }
}

#[derive(PartialEq)]
enum Shape {
    /// Only formulas that show nothing, prepared for more content.
    Prepared,
    /// Headings and groups usually have one filled cell, bold text or merged cells.
    Filled {
        alone: bool,
        bold: bool,
        merged: Vec<(usize, u32, u32)>,
    },
}

fn shape(item: &Item) -> Option<Shape> {
    let Item::Row(row) = item else { return None };
    let paragraphs = || {
        let items = row.cells.iter().flat_map(|cell| &cell.items);
        items.filter_map(Item::paragraph)
    };
    let shows = |paragraph: &&Paragraph| !paragraph.text.trim().is_empty();
    if !paragraphs().any(|paragraph| shows(&paragraph)) {
        return paragraphs()
            .any(|paragraph| paragraph.formula.is_some())
            .then_some(Shape::Prepared);
    }
    let cells = row.cells.iter().enumerate();
    Some(Shape::Filled {
        alone: row.cells.iter().filter(|cell| !cell.is_blank()).count() == 1,
        bold: paragraphs().filter(shows).all(|paragraph| paragraph.bold),
        merged: cells
            .filter(|(_, cell)| cell.columns * cell.rows > 1)
            .map(|(index, cell)| (index, cell.columns, cell.rows))
            .collect(),
    })
}

fn line(row: &Row, kind: Kind) -> String {
    let cells = row
        .cells
        .iter()
        // In Word, an empty cell is often a place to fill in. A sheet has endless ones.
        .filter(|cell| kind == Kind::Docx || !cell.is_blank())
        .map(cell);
    format!("{}: {}", row.id, cells.collect::<Vec<_>>().join(" | "))
}

fn cell(cell: &Cell) -> String {
    let merged = match (cell.columns, cell.rows) {
        (1, 1) => String::new(),
        (columns, 1) => format!(" (gộp {columns} cột)"),
        (1, rows) => format!(" (gộp {rows} dòng)"),
        (columns, rows) => format!(" (gộp {columns} cột, {rows} dòng)"),
    };
    let filled: Vec<&Item> = cell.items.iter().filter(|item| !item.is_blank()).collect();
    match filled.as_slice() {
        [] => format!("{}{merged}=", cell.id),
        [Item::Paragraph(only)] => {
            format!("{}{merged}{}={}", cell.id, look(only, "Normal"), text(only))
        }
        several => {
            let inner = several.iter().map(|item| match item {
                Item::Paragraph(paragraph) => {
                    let look = look(paragraph, "Normal");
                    format!("{}{look} {}", paragraph.id, text(paragraph))
                }
                Item::Table(table) => {
                    let mut rows = Vec::new();
                    add_rows(&table.rows, Kind::Docx, &mut rows);
                    format!("{} (bảng con) {{{}}}", table.id, rows.join(" // "))
                }
                Item::Row(row) => line(row, Kind::Docx),
            });
            let inner: Vec<String> = inner.collect();
            format!("{}{merged}={{ {} }}", cell.id, inner.join(" ; "))
        }
    }
}

fn look(paragraph: &Paragraph, usual: &str) -> String {
    let look = paragraph.look.strip_prefix(usual);
    let look = look.map_or(paragraph.look.as_str(), |rest| {
        rest.trim_start_matches(", ")
    });
    let anchor = paragraph.anchor.as_ref();
    let anchor = anchor.map_or(String::new(), |anchor| format!(" (chú thích của {anchor})"));
    if look.is_empty() {
        anchor
    } else {
        format!(" [{look}]{anchor}")
    }
}

fn text(paragraph: &Paragraph) -> String {
    if let Some(formula) = &paragraph.formula {
        let shown = cut(&paragraph.text);
        return format!("{shown} (công thức ={formula})");
    }
    match paragraph.fixed {
        Some(Fixed::Formula) | None => cut(&paragraph.text),
        Some(fixed) => format!("({})", fixed.label()),
    }
}

fn cut(text: &str) -> String {
    let text = text.trim().replace('\n', LINE_BREAK);
    let length = text.chars().count();
    if length <= LONGEST {
        return text;
    }
    let start: String = text.chars().take(LONGEST).collect();
    format!("{start}… (còn {} ký tự)", length - LONGEST)
}

#[cfg(test)]
mod tests {
    use fuku_template::read_outline;

    use super::*;

    fn text_of(name: &str) -> String {
        let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let outline = read_outline(&std::fs::read(path).unwrap()).unwrap();
        pages(&outline).concat()
    }

    #[test]
    fn shows_ids_looks_and_formulas() {
        let word = text_of("srs-use-case.docx");
        for line in [
            "b15 [heading 1] Giới thiệu\n",
            "b7.r1: b7.r1.c1 [đậm]=Mã tài liệu | b7.r1.c2=AT-SRS-01\n",
        ] {
            assert!(word.contains(line), "{line} not in {word}");
        }
        assert!(!word.contains("\nb6 "), "blank paragraphs are left out");
        let excel = text_of("testcase-modules.xlsx");
        for line in [
            "s2!4: s2!A4=1 (công thức =ROW()-3) | s2!B4=Đăng nhập |",
            "s3!D9=1. Nhập số điện thoại⏎2. ",
        ] {
            assert!(excel.contains(line), "{line} not in {excel}");
        }
    }

    fn row(number: usize, text: &str, bold: bool) -> Item {
        let paragraph = |id: String| {
            let mut paragraph = Paragraph::default();
            (paragraph.id, paragraph.text, paragraph.bold) = (id, text.into(), bold);
            Item::Paragraph(paragraph)
        };
        let cell = |column: &str| {
            let id = format!("s1!{column}{number}");
            Cell {
                items: vec![paragraph(id.clone())],
                id,
                columns: 1,
                rows: 1,
            }
        };
        Item::Row(Row {
            id: format!("s1!{number}"),
            cells: vec![cell("A"), cell("B")],
        })
    }

    #[test]
    fn leaves_out_the_middle_of_long_lists_but_no_headings() {
        let rows: Vec<Item> = (1..=200)
            .map(|number| row(number, "Mở ứng dụng", number == 100))
            .collect();
        let mut out = Vec::new();
        add_rows(&rows, Kind::Xlsx, &mut out);
        assert!(out.iter().any(|line| line.starts_with("s1!100:")));
        assert!(out.contains(&"… lược bớt 76 dòng cùng dạng, từ s1!21 đến s1!96".into()));
        assert_eq!(out.len(), 2 * 24 + 1);
    }

    #[test]
    fn long_samples_are_split_into_pages() {
        let paragraph = |number| {
            let mut paragraph = Paragraph::default();
            (paragraph.id, paragraph.text) = (format!("b{number}"), "Chữ ".repeat(500));
            Item::Paragraph(paragraph)
        };
        let outline = Outline {
            kind: Kind::Docx,
            parts: vec![fuku_template::Part {
                id: "b".into(),
                title: "Thân tài liệu".into(),
                items: (1..=30).map(paragraph).collect(),
                notes: Vec::new(),
            }],
            warnings: Vec::new(),
        };
        let pages = pages(&outline);
        assert!(pages.len() > 1);
        assert!(pages.iter().all(|page| page.chars().count() <= PAGE + 1));
        assert!(pages.concat().contains("… (còn 499 ký tự)"));
    }
}
