//! What a sample contains, for those who write something with the same structure.

use super::start::Heading;
use crate::model::{Cell, Fixed, Item, Paragraph, Row, Table, paragraphs};

/// Letters of a bold line that names what comes after it.
const LONGEST_NAME: usize = 80;

/// A heading and what stands below it, up to the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chapter {
    /// 1 is the outermost. What stands before the first heading has 0 and no title.
    pub level: usize,
    /// Without its number.
    pub title: String,
    pub parts: Vec<Held>,
}

/// Several texts in a row count once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    Text,
    /// A short bold line.
    Name(String),
    List,
    Picture,
    Table {
        /// That of a first row over all columns.
        name: String,
        /// Names of columns, or those at the start of its rows when it has none for columns.
        names: Vec<String>,
        by_rows: bool,
    },
}

/// The chapters of a sample from the item where its content begins.
pub fn read(items: &[Item], headings: &[Heading], begin: usize) -> Vec<Chapter> {
    let top = headings.iter().filter(|heading| heading.index >= begin);
    let top = top.map(|heading| heading.level).min().unwrap_or(1);
    let mut chapters = vec![Chapter::default()];
    for (index, item) in items.iter().enumerate().skip(begin) {
        if let Some(heading) = headings.iter().find(|heading| heading.index == index) {
            let text = item.plain().replace('\n', " ");
            let number = heading.typed.as_ref().map_or(0, |typed| typed.length);
            chapters.push(Chapter {
                level: usize::from(heading.level - top) + 1,
                title: text.get(number..).unwrap_or(&text).trim().into(),
                parts: Vec::new(),
            });
            continue;
        }
        let parts = &mut chapters.last_mut().expect("there is always one").parts;
        let held = match item {
            Item::Table(table) => table_of(table),
            Item::Paragraph(line) => paragraph(line),
            Item::Row(_) => None,
        };
        if let Some(held) = held.filter(|held| parts.last() != Some(held)) {
            parts.push(held);
        }
    }
    if chapters[0].parts.is_empty() {
        chapters.remove(0);
    }
    chapters
}

fn paragraph(line: &Paragraph) -> Option<Held> {
    let text = line.plain();
    match line.fixed {
        Some(Fixed::Image | Fixed::TextBox) => Some(Held::Picture),
        Some(Fixed::Contents) => None,
        _ if text.is_empty() => None,
        _ if line.list.is_some() => Some(Held::List),
        _ if line.bold && text.chars().count() < LONGEST_NAME => {
            Some(Held::Name(text.trim_end_matches(':').replace('\n', " ")))
        }
        _ => Some(Held::Text),
    }
}

fn table_of(table: &Table) -> Option<Held> {
    let rows: Vec<&Row> = table
        .rows
        .iter()
        .filter_map(|row| match row {
            Item::Row(row) if !row.cells.iter().all(Cell::is_blank) => Some(row),
            _ => None,
        })
        .collect();
    let text = |cell: &Cell| cell.plain().replace(" ⏎ ", " ").replace('\n', " ");
    let (name, rows) = match &rows[..] {
        [first, rest @ ..]
            if first.cells.len() == 1 && first.cells[0].span > 1 && !rest.is_empty() =>
        {
            (text(&first.cells[0]), rest)
        }
        rows => (String::new(), rows),
    };
    let first = rows.first()?;
    let bold = |cell: &&Cell| {
        let mut lines = paragraphs(&cell.items).into_iter();
        !cell.is_blank() && lines.all(|line| line.bold || line.is_blank())
    };
    let shown = |cell: &&Cell| !cell.is_blank();
    let head = first.cells.iter().filter(shown).all(|cell| bold(&cell));
    let mut starts = rows.iter().filter_map(|row| row.cells.first());
    let by_rows = !head && rows.len() > 1 && starts.all(|cell| bold(&cell));
    let names = if by_rows {
        rows.iter().map(|row| text(&row.cells[0])).collect()
    } else {
        first.cells.iter().map(text).collect()
    };
    Some(Held::Table {
        name,
        names,
        by_rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docx::house::start::headings;

    fn line(text: &str, heading: Option<u8>, bold: bool) -> Item {
        Item::Paragraph(Paragraph {
            text: text.into(),
            heading,
            bold,
            ..Paragraph::default()
        })
    }

    fn row(cells: &[(&str, bool)], span: u32) -> Item {
        let cell = |(text, bold): &(&str, bool)| Cell {
            span,
            ..Cell::new(String::new(), vec![line(text, None, *bold)])
        };
        Item::Row(Row {
            id: String::new(),
            cells: cells.iter().map(cell).collect(),
            level: 0,
        })
    }

    fn table(rows: Vec<Item>) -> Item {
        Item::Table(Table {
            id: String::new(),
            rows,
            hidden: false,
        })
    }

    #[test]
    fn a_sample_tells_its_structure() {
        let items = [
            line("SRS", None, true),
            line("1. Giới thiệu", Some(1), true),
            line("Một.", None, false),
            line("Hai.", None, false),
            line("1.1. API đăng nhập", Some(2), true),
            line("Đầu vào:", None, true),
            table(vec![
                row(&[("Request body", true)], 2),
                row(&[("Tên", true), ("Kiểu", true)], 1),
                row(&[("user", false), ("chuỗi", false)], 1),
            ]),
            table(vec![
                row(&[("Mã", true), ("UC01", false)], 1),
                row(&[("Actor", true), ("Khách", false)], 1),
            ]),
            line("2. Khác", Some(1), true),
        ];
        let chapters = read(&items, &headings(&items), 1);
        let shown: Vec<(usize, &str, usize)> = chapters
            .iter()
            .map(|chapter| (chapter.level, &chapter.title[..], chapter.parts.len()))
            .collect();
        assert_eq!(
            shown,
            [
                (1, "Giới thiệu", 1),
                (2, "API đăng nhập", 3),
                (1, "Khác", 0)
            ]
        );
        let names = |names: [&str; 2]| names.map(String::from).to_vec();
        assert_eq!(
            chapters[1].parts,
            [
                Held::Name("Đầu vào".into()),
                Held::Table {
                    name: "Request body".into(),
                    names: names(["Tên", "Kiểu"]),
                    by_rows: false,
                },
                Held::Table {
                    name: String::new(),
                    names: names(["Mã", "Actor"]),
                    by_rows: true,
                },
            ]
        );
    }
}
