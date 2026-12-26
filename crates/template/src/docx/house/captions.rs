//! How a sample names its tables and pictures.

use std::{collections::BTreeMap, sync::LazyLock};

use regex::Regex;

use super::looks::is_caption;
use crate::model::{Fixed, Item};

/// Of a sample, for documents that are not made by Word.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    /// How many levels of headings its content has.
    pub depth: usize,
    /// Whether tables have their names in a row above those of the columns.
    pub titled: bool,
    pub tables: Option<Naming>,
    pub pictures: Option<Naming>,
}

/// What stands before the name of a table or a picture, and where.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Naming {
    /// Such as "Bảng".
    pub word: String,
    /// Between the number of the chapter and that of the table. Nothing if they are counted all through.
    pub chapter: Option<String>,
    /// Behind the number, such as ": ".
    pub sign: String,
    pub above: bool,
}

/// Those that most tables and most pictures have.
pub fn namings(items: &[Item]) -> [Option<Naming>; 2] {
    static CAPTION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(\p{L}+(?: \p{L}+)?)\s*\d+(?:([.–-])\d+)?(\s*[.:–-]?\s*)").unwrap()
    });
    let mut found: [BTreeMap<Naming, usize>; 2] = Default::default();
    let mut shown = items.iter().filter(|item| !item.is_blank()).peekable();
    let mut before: Option<&Item> = None;
    while let Some(item) = shown.next() {
        let text = item.plain();
        let below = shown.peek().copied();
        let above = before.replace(item);
        if !matches!(item, Item::Paragraph(_)) || !is_caption(&text) {
            continue;
        }
        let Some(parts) = CAPTION.captures(&text) else {
            continue;
        };
        let word = parts[1].to_string();
        let table = matches!(&word.to_lowercase()[..], "bảng" | "table");
        let named = |item: Option<&Item>| match item {
            Some(Item::Table(_)) => table,
            Some(Item::Paragraph(line)) => !table && line.fixed == Some(Fixed::Image),
            _ => false,
        };
        // Between two of them it is hard to say. Tables mostly have their names above, pictures below.
        let above = match (named(above), named(below)) {
            (true, false) => false,
            (false, true) => true,
            _ => table,
        };
        let naming = Naming {
            word,
            chapter: parts.get(2).map(|sign| sign.as_str().into()),
            sign: parts[3].into(),
            above,
        };
        *found[usize::from(!table)].entry(naming).or_default() += 1;
    }
    found.map(|found| {
        let most = found.into_iter().max_by_key(|(_, count)| *count);
        most.map(|(naming, _)| naming)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Paragraph, Table};

    fn line(text: &str) -> Item {
        Item::Paragraph(Paragraph {
            text: text.into(),
            ..Paragraph::default()
        })
    }

    #[test]
    fn most_names_decide() {
        let picture = || {
            Item::Paragraph(Paragraph {
                fixed: Some(Fixed::Image),
                ..Paragraph::default()
            })
        };
        let table = || {
            Item::Table(Table {
                id: String::new(),
                rows: Vec::new(),
                hidden: false,
            })
        };
        let items = [
            line("Bảng 1.1: Danh sách"),
            table(),
            line("Bảng 1.2: Khác"),
            table(),
            line("Bảng 3. Lạc"),
            line("Bảng này không có số"),
            picture(),
            line("Hình 2 - Luồng"),
        ];
        let [tables, pictures] = namings(&items);
        let naming = |word: &str, chapter: Option<&str>, sign: &str, above| {
            Some(Naming {
                word: word.into(),
                chapter: chapter.map(String::from),
                sign: sign.into(),
                above,
            })
        };
        assert_eq!(tables, naming("Bảng", Some("."), ": ", true));
        assert_eq!(pictures, naming("Hình", None, " - ", false));
        assert_eq!(namings(&[line("Mở đầu")]), [None, None]);
    }
}
