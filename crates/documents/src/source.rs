//! Reads the user's documents and splits them into passages with ids, so that every requirement can be traced back.

use std::{io::Cursor, panic::catch_unwind, path::Path, sync::LazyLock};

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use fuku_template::{Item, Outline, read_outline};
use regex::Regex;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Longer passages are split, because a citation of several pages is no help.
const LONGEST: usize = 1500;
/// A PDF with fewer letters than this per page was scanned.
const FEWEST_LETTERS: usize = 20;

/// A document the user provided.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    /// File name.
    pub name: String,
    pub passages: Vec<Passage>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// Such as `TL1.12`: passage 12 of source TL1.
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heading: bool,
    /// Page or sheet, when the file has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

/// The message can be shown to the user as is.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum SourceError {
    #[error(
        "Chưa đọc được loại file này. Fuku đọc được Word (.docx), Excel, PDF và file chữ (.txt, .md, .csv)."
    )]
    Unsupported,
    #[error("File không có chữ nào.")]
    Empty,
    #[error(
        "File PDF này là ảnh chụp nên không có chữ để đọc. Hãy dùng bản PDF xuất từ Word, hoặc chuyển ảnh thành chữ trước."
    )]
    Scanned,
    #[error("Không đọc được file PDF này. File có thể bị hỏng hoặc có mật khẩu.")]
    Pdf,
    #[error("Không đọc được chữ trong file. Hãy lưu lại file với bảng mã UTF-8.")]
    Encoding,
    #[error("{0}")]
    Office(String),
}

/// Reads a file. `id` becomes the first part of the ids of its passages.
pub fn read_source(id: &str, name: &str, data: &[u8]) -> Result<Source, SourceError> {
    let extension = Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let passages = match extension.as_str() {
        "docx" | "docm" | "dotx" | "doc" => office(&read_outline(data).map_err(refused)?),
        "xlsx" | "xlsm" | "xltx" => match read_outline(data) {
            Ok(outline) => office(&outline),
            // Refused as a sample, for example because of a pivot table. The values can still be read.
            Err(error) => workbook(data).ok_or_else(|| refused(error))?,
        },
        "xls" | "xlsb" | "ods" => workbook(data)
            .ok_or_else(|| SourceError::Office("Không đọc được file Excel.".into()))?,
        "pdf" => pdf(data)?,
        "txt" | "md" | "csv" | "log" => plain(&decode(data)?),
        _ => return Err(SourceError::Unsupported),
    };
    let passages: Vec<Passage> = passages.into_iter().flat_map(split).collect();
    if passages.is_empty() {
        return Err(SourceError::Empty);
    }
    let mut source = Source {
        id: String::new(),
        name: name.into(),
        passages,
    };
    source.rename(id);
    Ok(source)
}

impl Source {
    /// Gives the source and its passages another id. Only for sources that nothing refers to yet.
    pub fn rename(&mut self, id: &str) {
        self.id = id.into();
        for (index, passage) in self.passages.iter_mut().enumerate() {
            passage.id = format!("{id}.{}", index + 1);
        }
    }
}

fn refused(error: fuku_template::TemplateError) -> SourceError {
    SourceError::Office(error.to_string())
}

fn passage(text: impl Into<String>) -> Passage {
    Passage {
        text: text.into(),
        ..Passage::default()
    }
}

fn office(outline: &Outline) -> Vec<Passage> {
    let sheets = outline.kind == fuku_template::Kind::Xlsx;
    let mut passages = Vec::new();
    for part in &outline.parts {
        for item in &part.items {
            let mut place = None;
            let mut rows = match item {
                Item::Table(table) => &table.rows[..],
                _ => std::slice::from_ref(item),
            };
            // A sheet is a table that starts with its name.
            if sheets && let Some((name, rest)) = rows.split_first() {
                (place, rows) = (Some(name.plain()), rest);
            }
            for row in rows {
                let (text, heading) = match row {
                    // Pictures and tables of contents say nothing.
                    Item::Paragraph(paragraph) if paragraph.fixed.is_some() => continue,
                    Item::Paragraph(paragraph) => (paragraph.plain(), paragraph.heading.is_some()),
                    Item::Row(row) => (cells(row.cells.iter().map(|cell| cell.plain())), false),
                    Item::Table(table) => (table.rows.iter().map(Item::plain).collect(), false),
                };
                if !text.trim().is_empty() {
                    passages.push(Passage {
                        heading,
                        place: place.clone(),
                        ..passage(text)
                    });
                }
            }
        }
    }
    passages
}

fn cells(cells: impl Iterator<Item = String>) -> String {
    let cells: Vec<_> = cells.filter(|cell| !cell.trim().is_empty()).collect();
    cells.join(" | ")
}

fn workbook(data: &[u8]) -> Option<Vec<Passage>> {
    let mut book = open_workbook_auto_from_rs(Cursor::new(data)).ok()?;
    let mut passages = Vec::new();
    for (sheet, range) in book.worksheets() {
        for row in range.rows() {
            let text = cells(row.iter().map(show));
            if !text.is_empty() {
                passages.push(Passage {
                    place: Some(sheet.clone()),
                    ..passage(text)
                });
            }
        }
    }
    Some(passages)
}

fn show(cell: &Data) -> String {
    match cell {
        Data::DateTime(date) if date.is_datetime() => {
            let (year, month, day, hour, minute, ..) = date.to_ymd_hms_milli();
            if (hour, minute) == (0, 0) {
                format!("{day:02}/{month:02}/{year}")
            } else {
                format!("{day:02}/{month:02}/{year} {hour:02}:{minute:02}")
            }
        }
        cell => cell.to_string().trim().into(),
    }
}

fn pdf(data: &[u8]) -> Result<Vec<Passage>, SourceError> {
    // The reader gives up on some broken files with a panic.
    let pages = catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(data))
        .map_err(|_| SourceError::Pdf)?
        .map_err(|_| SourceError::Pdf)?;
    let letters = |text: &str| text.chars().filter(|char| char.is_alphabetic()).count();
    if pages.iter().map(|page| letters(page)).sum::<usize>() < FEWEST_LETTERS * pages.len().max(1) {
        return Err(SourceError::Scanned);
    }
    let mut passages = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        passages.extend(plain(page).into_iter().map(|passage| Passage {
            place: Some(format!("trang {}", index + 1)),
            ..passage
        }));
    }
    Ok(passages)
}

fn decode(data: &[u8]) -> Result<String, SourceError> {
    let wide = |read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = data[2..]
            .chunks_exact(2)
            .map(|pair| read([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units).map_err(|_| SourceError::Encoding)
    };
    match data {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => decode(rest),
        _ => String::from_utf8(data.into()).map_err(|_| SourceError::Encoding),
    }
}

/// Splits plain text at blank lines and after sentences that end a line. List items stand on their own.
fn plain(text: &str) -> Vec<Passage> {
    static ITEM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:[-*•+–]\s|\d{1,3}[.)]\s|#{1,6}\s|\[?\d{1,2}[:h]\d{2})").unwrap()
    });
    let mut passages: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            open = false;
            continue;
        }
        match passages.last_mut().filter(|_| open && !ITEM.is_match(line)) {
            Some(last) => {
                last.push('\n');
                last.push_str(line);
            }
            None => passages.push(line.into()),
        }
        open = !line.ends_with(['.', ':', ';', '?', '!']);
    }
    passages.into_iter().map(passage).collect()
}

/// Cuts a long passage at the end of a line or sentence.
fn split(passage: Passage) -> Vec<Passage> {
    let mut parts = Vec::new();
    let mut rest = passage.text.as_str();
    while let Some((limit, _)) = rest.char_indices().nth(LONGEST) {
        let head = &rest[..limit];
        let at = head
            .rfind('\n')
            .or_else(|| head.rfind(". ").map(|at| at + 1))
            .or_else(|| head.rfind(' '))
            .filter(|&at| at > 0)
            .unwrap_or(limit);
        parts.push(rest[..at].trim().to_string());
        rest = rest[at..].trim_start();
    }
    parts.push(rest.into());
    parts
        .into_iter()
        .filter(|text| !text.is_empty())
        .map(|text| Passage {
            text,
            ..passage.clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(name: &str, data: &[u8]) -> Vec<String> {
        let source = read_source("TL1", name, data).unwrap();
        source
            .passages
            .into_iter()
            .map(|passage| format!("{} {}", passage.id, passage.text))
            .collect()
    }

    fn fixture(name: &str) -> Vec<u8> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/");
        std::fs::read(format!("{folder}{name}")).unwrap()
    }

    #[test]
    fn plain_text_is_split_at_blank_lines_and_list_items() {
        let text = "Biên bản họp\r\n\r\nKhách muốn đặt lịch\nqua điện thoại.\nMỗi ca 20 phút\n- Nhắc trước 1 ngày\n- Hủy trước 2 giờ\n";
        assert_eq!(
            texts("họp.TXT", text.as_bytes()),
            [
                "TL1.1 Biên bản họp",
                "TL1.2 Khách muốn đặt lịch\nqua điện thoại.",
                "TL1.3 Mỗi ca 20 phút",
                "TL1.4 - Nhắc trước 1 ngày",
                "TL1.5 - Hủy trước 2 giờ",
            ]
        );
        let wide: Vec<u8> = [0xff, 0xfe]
            .into_iter()
            .chain("Đặt lịch".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(texts("a.txt", &wide), ["TL1.1 Đặt lịch"]);
    }

    #[test]
    fn long_passages_are_cut_between_sentences() {
        let text = "Một câu khá dài về yêu cầu. ".repeat(200);
        let source = read_source("TL1", "a.txt", text.as_bytes()).unwrap();
        assert!(source.passages.len() > 3);
        for passage in &source.passages {
            assert!(passage.text.ends_with("yêu cầu."), "{}", passage.text);
        }
    }

    #[test]
    fn word_and_excel_are_read_row_by_row() {
        let word = read_source("TL1", "srs.docx", &fixture("srs-use-case.docx")).unwrap();
        let heading = word
            .passages
            .iter()
            .find(|passage| passage.heading)
            .unwrap();
        assert_eq!(heading.text, "Giới thiệu");
        assert!(
            word.passages
                .iter()
                .any(|passage| passage.text == "Người lập | Trần Minh Anh")
        );
        assert!(
            !word
                .passages
                .iter()
                .any(|passage| passage.text.contains("(hình)"))
        );
        let excel = read_source("TL2", "tc.xlsx", &fixture("testcase-flat.xlsx")).unwrap();
        let row = excel
            .passages
            .iter()
            .find(|passage| passage.text.contains("KHO-NK-02"))
            .unwrap();
        assert_eq!(row.place.as_deref(), Some("Test case"));
        // The other reader, for files that cannot be a sample, finds the same rows.
        let again = workbook(&fixture("testcase-flat.xlsx")).unwrap();
        assert!(
            again
                .iter()
                .any(|passage| passage.text.contains("KHO-NK-02 | Bỏ trống nhà cung cấp"))
        );
    }

    #[test]
    fn pdf_passages_know_their_page() {
        let source = read_source("TL1", "srs.pdf", &fixture("srs-plain.pdf")).unwrap();
        let find = |text: &str| {
            source
                .passages
                .iter()
                .find(|passage| passage.text == text)
                .unwrap()
        };
        assert_eq!(find("Mã yêu cầu: FR02").place.as_deref(), Some("trang 1"));
        assert_eq!(
            find("Độ ưu tiên: Trung bình").place.as_deref(),
            Some("trang 2")
        );
    }

    #[test]
    fn unusable_files_are_explained() {
        let fails = |name: &str, data: &[u8]| read_source("TL1", name, data).unwrap_err();
        assert_eq!(fails("a.png", b"x"), SourceError::Unsupported);
        assert_eq!(fails("a.txt", b" \n"), SourceError::Empty);
        assert_eq!(fails("a.txt", &[0xc3, 0x28]), SourceError::Encoding);
        assert_eq!(fails("a.pdf", b"%PDF-1.4 broken"), SourceError::Pdf);
        assert!(matches!(fails("a.docx", b"x"), SourceError::Office(_)));
        assert!(matches!(fails("a.xls", b"x"), SourceError::Office(_)));
    }
}
