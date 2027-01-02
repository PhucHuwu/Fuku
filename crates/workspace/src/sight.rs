//! Files of the project as they look in the programs that they were made with.

use std::{collections::BTreeMap, io::Cursor, mem, path::Path};

use calamine::{Data, Reader as _, open_workbook_auto_from_rs};
use fuku_template::view::{self, Book, Deck, Paper, Plain, PlainRow};
use serde::Serialize;

use crate::{
    Api, Files, Result,
    reading::{decode, shown_as},
};

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Sight {
    Word(Paper),
    Book(Book),
    Slides(Deck),
    Pdf {
        #[serde(skip)]
        data: Vec<u8>,
    },
    Markdown {
        text: String,
    },
    /// A description in OpenAPI or a file of Postman.
    Api(Box<Api>),
    /// Nothing but its text can be shown.
    Text,
}

impl Sight {
    /// The pictures that it has, by the names that it uses for them.
    pub fn take_pictures(&mut self) -> BTreeMap<String, Vec<u8>> {
        match self {
            Self::Word(paper) => mem::take(&mut paper.pictures),
            Self::Book(book) => mem::take(&mut book.pictures),
            Self::Slides(deck) => mem::take(&mut deck.pictures),
            _ => BTreeMap::new(),
        }
    }
}

impl Files {
    pub fn view(&self, path: &str) -> Result<Sight> {
        let extension = Path::new(path).extension().unwrap_or_default();
        let extension = extension.to_string_lossy().to_lowercase();
        let known = [
            "docx", "docm", "dotx", "dotm", "doc", "xlsx", "xlsm", "xltx", "xltm", "xls", "xlsb",
            "ods", "csv", "tsv", "pptx", "pptm", "ppsx", "potx", "pdf", "md", "markdown",
        ];
        if !known.contains(&&extension[..]) {
            let api = self.api(path)?;
            return Ok(api.map_or(Sight::Text, |api| Sight::Api(Box::new(api))));
        }
        look(&extension, self.content(path)?)
    }
}

fn look(extension: &str, data: Vec<u8>) -> Result<Sight> {
    let refused = |error: fuku_template::TemplateError| error.to_string();
    Ok(match extension {
        "docx" | "docm" | "dotx" | "dotm" | "doc" => {
            Sight::Word(view::word(&data).map_err(refused)?)
        }
        "pptx" | "pptm" | "ppsx" | "potx" => Sight::Slides(view::slides(&data).map_err(refused)?),
        "pdf" => Sight::Pdf { data },
        "csv" | "tsv" => match decode(&data) {
            Some(text) => Sight::Book(view::plain(vec![separated(&text)])),
            None => Sight::Text,
        },
        "md" | "markdown" => decode(&data).map_or(Sight::Text, |text| Sight::Markdown { text }),
        "xls" | "xlsb" | "ods" => Sight::Book(values(&data).ok_or("Không đọc được file Excel.")?),
        // The values of other files can still be shown.
        _ => match view::sheets(&data) {
            Ok(book) => Sight::Book(book),
            Err(error) => Sight::Book(values(&data).ok_or_else(|| refused(error))?),
        },
    })
}

/// What stands in the cells, without their looks.
fn values(data: &[u8]) -> Option<Book> {
    let mut book = open_workbook_auto_from_rs(Cursor::new(data)).ok()?;
    let sheets = book.worksheets().into_iter().map(|(name, range)| {
        let (top, left) = range.start().unwrap_or_default();
        let rows = (top + 1..).zip(range.rows()).map(|(row, cells)| {
            let is_number =
                |cell: &Data| matches!(cell, Data::Int(_) | Data::Float(_) | Data::DateTime(_));
            let cells = cells.iter().map(|cell| (shown_as(cell), is_number(cell)));
            PlainRow {
                row,
                column: left + 1,
                cells: cells.collect(),
            }
        });
        Plain {
            name,
            rows: rows.collect(),
        }
    });
    Some(view::plain(sheets.collect()))
}

/// A table whose cells are separated by the sign that its first line has most of.
fn separated(text: &str) -> Plain {
    let first = text.lines().next().unwrap_or_default();
    let count = |sign: char| first.matches(sign).count();
    let signs = [',', ';', '\t', '|'];
    let sign = signs.into_iter().rev().max_by_key(|&sign| count(sign));
    let sign = sign.unwrap_or(',');
    let mut rows: Vec<Vec<String>> = vec![vec![String::new()]];
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        let row = rows.last_mut().expect("there is always one");
        let cell = row.last_mut().expect("there is always one");
        match char {
            '"' if quoted && chars.peek() == Some(&'"') => cell.extend(chars.next()),
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            '\r' if !quoted => {}
            '\n' if !quoted => rows.push(vec![String::new()]),
            _ if char == sign && !quoted => row.push(String::new()),
            _ => cell.push(char),
        }
    }
    let is_number = |text: &str| {
        let digits = text.trim_start_matches('-').replace([',', '.', '%'], "");
        // Codes such as 007 are none.
        let whole = !digits.starts_with('0') || digits.len() == 1 || text.contains(['.', ',']);
        whole
            && digits.len() < 16
            && !digits.is_empty()
            && digits.chars().all(|char| char.is_ascii_digit())
    };
    let rows = (1..).zip(rows).map(|(row, cells)| PlainRow {
        row,
        column: 1,
        cells: cells
            .into_iter()
            .map(|text| {
                let number = is_number(&text);
                (text, number)
            })
            .collect(),
    });
    Plain {
        name: "CSV".into(),
        rows: rows.collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_file_with_cells_is_a_sheet() {
        let text = "Mã;Tên;Giá\r\n007;\"Bàn; \"\"gỗ\"\"\nxoan\";1.250.000\r\n";
        let Sight::Book(book) = look("csv", text.into()).unwrap() else {
            panic!("no sheets");
        };
        let sheet = &book.sheets[0];
        let texts = |row: usize| -> Vec<_> {
            let cells = sheet.rows[row].cells.iter();
            cells
                .map(|cell| (cell.2.clone().unwrap(), book.looks[cell.1].number))
                .collect()
        };
        assert_eq!(texts(0).len(), 3);
        let row = [
            ("007", false),
            ("Bàn; \"gỗ\"\nxoan", false),
            ("1.250.000", true),
        ];
        assert_eq!(
            texts(1),
            row.map(|(text, number)| (text.to_string(), number))
        );
    }

    #[test]
    fn files_are_shown_as_they_look() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");
        let files = Files::open(Path::new(folder)).unwrap();
        let Sight::Word(paper) = files.view("srs-use-case.docx").unwrap() else {
            panic!("no pages");
        };
        // A place that is named in the text can be found on the pages, unless it stands on each of them.
        let reading = files.read("srs-use-case.docx").unwrap();
        let shown = serde_json::to_string(&paper).unwrap();
        let mut count = 0;
        for passage in &reading.passages {
            let at = passage.at.as_ref().unwrap();
            if at.starts_with(['b', 'x']) {
                assert!(shown.contains(&format!("\"id\":\"{at}\"")), "{passage:?}");
                count += 1;
            }
        }
        assert!(count > 50, "{count}");
        assert!(matches!(
            files.view("testcase-flat.xlsx"),
            Ok(Sight::Book(_))
        ));
        assert!(matches!(
            files.view("README.md"),
            Err(_) | Ok(Sight::Markdown { .. })
        ));
    }
}
