//! Reads files of the project: office documents and PDFs as numbered passages, everything else as numbered lines.
//! The numbers are what the agent cites.

use std::{io::Cursor, panic::catch_unwind, path::Path, sync::LazyLock};

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use fuku_template::{Item, Outline, SlideText, read_outline, read_slides};
use regex::Regex;
use serde::Serialize;
use thiserror::Error;

use crate::pictures;

/// Longer passages are split, because a citation of several pages is no help.
const LONGEST: usize = 1500;
/// A PDF with fewer letters than this per page was scanned.
const FEWEST_LETTERS: usize = 20;

/// The words of a file. Passage number 1 is the first one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reading {
    /// Whether passages are the lines of a text file.
    pub lines: bool,
    /// Whether it is a picture. Its only passage tells the size.
    pub picture: bool,
    pub passages: Vec<Passage>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Passage {
    pub text: String,
    pub heading: bool,
    /// Page, sheet or slide, when the file has them.
    pub place: Option<String>,
    /// Row in the sheet, as Excel shows it.
    pub row: Option<u32>,
}

/// The message can be shown to the user as is.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ReadingError {
    #[error(
        "Chưa đọc được loại file này. Fuku đọc được Word (.docx), Excel, PowerPoint (.pptx), PDF, ảnh PNG hoặc JPG và mọi file chữ."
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
    #[error("{0}")]
    Office(String),
}

pub fn read(name: &str, data: &[u8]) -> Result<Reading, ReadingError> {
    let extension = Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if pictures::is_picture(name) {
        return picture(data);
    }
    let passages = match extension.as_str() {
        "docx" | "docm" | "dotx" | "doc" => office(&read_outline(data).map_err(refused)?),
        "xlsx" | "xlsm" | "xltx" => match read_outline(data) {
            Ok(outline) => office(&outline),
            // Refused as a sample, for example because of a pivot table. The values can still be read.
            Err(error) => workbook(data).ok_or_else(|| refused(error))?,
        },
        "xls" | "xlsb" | "ods" => workbook(data)
            .ok_or_else(|| ReadingError::Office("Không đọc được file Excel.".into()))?,
        "pptx" | "pptm" | "ppsx" | "potx" => slides(&read_slides(data).map_err(|_| {
            ReadingError::Office(
                "Không đọc được file PowerPoint. File có thể bị hỏng hoặc có mật khẩu. File .ppt cũ thì mở bằng PowerPoint rồi lưu lại dạng .pptx."
                    .into(),
            )
        })?),
        "pdf" => pdf(data)?,
        _ => return lines(data),
    };
    let passages: Vec<Passage> = passages.into_iter().flat_map(split).collect();
    if passages.is_empty() {
        return Err(ReadingError::Empty);
    }
    Ok(Reading {
        lines: false,
        picture: false,
        passages,
    })
}

/// The size of the file is part of it, so that another picture under the same name is noticed.
fn picture(data: &[u8]) -> Result<Reading, ReadingError> {
    let (width, height) = pictures::size(data).ok_or(ReadingError::Unsupported)?;
    let text = format!("Ảnh {width} × {height}, {} KB", data.len().div_ceil(1024));
    Ok(Reading {
        lines: false,
        picture: true,
        passages: vec![passage(text)],
    })
}

fn lines(data: &[u8]) -> Result<Reading, ReadingError> {
    let text = decode(data)
        .filter(|text| !text.contains('\0'))
        .ok_or(ReadingError::Unsupported)?;
    if text.trim().is_empty() {
        return Err(ReadingError::Empty);
    }
    let passages = text.lines().map(|line| passage(line.trim_end())).collect();
    Ok(Reading {
        lines: true,
        picture: false,
        passages,
    })
}

fn refused(error: fuku_template::TemplateError) -> ReadingError {
    ReadingError::Office(error.to_string())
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
                // The id of a row ends with its number, as in "s2!5".
                let number = match row {
                    Item::Row(row) if sheets => row.id.rsplit('!').next(),
                    _ => None,
                };
                if !text.trim().is_empty() {
                    passages.push(Passage {
                        heading,
                        place: place.clone(),
                        row: number.and_then(|number| number.parse().ok()),
                        ..passage(text)
                    });
                }
            }
        }
    }
    passages
}

fn slides(slides: &[SlideText]) -> Vec<Passage> {
    let mut passages = Vec::new();
    for (slide, number) in slides.iter().zip(1..) {
        let mut add = |text: String, heading: bool| {
            if !text.trim().is_empty() {
                passages.push(Passage {
                    heading,
                    place: Some(format!("slide {number}")),
                    ..passage(text)
                });
            }
        };
        add(slide.title.clone(), true);
        for text in &slide.texts {
            add(text.clone(), false);
        }
        if !slide.notes.is_empty() {
            add(format!("Ghi chú của người nói: {}", slide.notes), false);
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
        let top = range.start().map_or(0, |(row, _)| row);
        for (number, row) in (top + 1..).zip(range.rows()) {
            let text = cells(row.iter().map(show));
            if !text.is_empty() {
                passages.push(Passage {
                    place: Some(sheet.clone()),
                    row: Some(number),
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

fn pdf(data: &[u8]) -> Result<Vec<Passage>, ReadingError> {
    // The reader gives up on some broken files with a panic.
    let pages = catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(data))
        .map_err(|_| ReadingError::Pdf)?
        .map_err(|_| ReadingError::Pdf)?;
    let letters = |text: &str| text.chars().filter(|char| char.is_alphabetic()).count();
    if pages.iter().map(|page| letters(page)).sum::<usize>() < FEWEST_LETTERS * pages.len().max(1) {
        return Err(ReadingError::Scanned);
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

fn decode(data: &[u8]) -> Option<String> {
    let wide = |read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = data[2..]
            .chunks_exact(2)
            .map(|pair| read([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units).ok()
    };
    match data {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => decode(rest),
        _ => String::from_utf8(data.into()).ok(),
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
    let mut rest = passage.text.trim();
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

    fn fixture(name: &str) -> Vec<u8> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/");
        std::fs::read(format!("{folder}{name}")).unwrap()
    }

    fn find<'a>(reading: &'a Reading, text: &str) -> &'a Passage {
        let mut passages = reading.passages.iter();
        passages
            .find(|passage| passage.text.contains(text))
            .unwrap()
    }

    #[test]
    fn text_files_keep_their_line_numbers() {
        let reading = read("src/đặt-lịch.ts", "a\r\n\r\n  b\n".as_bytes()).unwrap();
        let texts: Vec<_> = reading.passages.iter().map(|line| &line.text[..]).collect();
        assert_eq!((reading.lines, &texts[..]), (true, &["a", "", "  b"][..]));
        let wide: Vec<u8> = [0xff, 0xfe]
            .into_iter()
            .chain("Đặt lịch".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(read("a.txt", &wide).unwrap().passages[0].text, "Đặt lịch");
    }

    #[test]
    fn office_files_and_pdfs_are_read_in_passages() {
        let word = read("srs.docx", &fixture("srs-use-case.docx")).unwrap();
        assert!(!word.lines && find(&word, "Giới thiệu").heading);
        find(&word, "Người lập | Trần Minh Anh");
        let excel = read("tc.xlsx", &fixture("testcase-flat.xlsx")).unwrap();
        let row = find(&excel, "KHO-NK-02");
        assert_eq!(row.place.as_deref(), Some("Test case"));
        assert!(row.row.is_some_and(|row| row > 1), "{row:?}");
        // The other reader, for files that cannot be a sample, finds the same rows.
        let again = workbook(&fixture("testcase-flat.xlsx")).unwrap();
        assert!(
            again
                .iter()
                .any(|row| row.text.contains("KHO-NK-02 | Bỏ trống nhà cung cấp"))
        );
        let pdf = read("srs.pdf", &fixture("srs-plain.pdf")).unwrap();
        let place = find(&pdf, "Độ ưu tiên: Trung bình").place.as_deref();
        assert_eq!(place, Some("trang 2"));
    }

    #[test]
    fn long_passages_are_cut_between_sentences() {
        let parts = split(passage("Một câu khá dài về yêu cầu. ".repeat(200)));
        assert!(parts.len() > 3);
        assert!(parts.iter().all(|part| part.text.ends_with("yêu cầu.")));
    }

    #[test]
    fn unusable_files_are_explained() {
        let fails = |name: &str, data: &[u8]| read(name, data).unwrap_err();
        assert_eq!(fails("a.png", b"\x89PNG\0"), ReadingError::Unsupported);
        assert_eq!(fails("a.txt", b" \n"), ReadingError::Empty);
        assert_eq!(fails("a.pdf", b"%PDF-1.4 broken"), ReadingError::Pdf);
        assert!(matches!(fails("a.docx", b"x"), ReadingError::Office(_)));
        assert!(matches!(fails("a.xls", b"x"), ReadingError::Office(_)));
        assert!(matches!(fails("a.pptx", b"x"), ReadingError::Office(_)));
        // An old presentation is no text.
        assert_eq!(fails("a.ppt", b"\xd0\xcf\0"), ReadingError::Unsupported);
    }

    #[test]
    fn slides_are_read_with_their_numbers() {
        let folder = tempfile::tempdir().unwrap();
        let files = crate::Files::open(folder.path()).unwrap();
        let text = "# Báo cáo\n\nCho Ban giám đốc\n\n## Việc\n\n- Một\n- Hai\n\n| Mã | Tên |\n|---|---|\n| UC01 | Mượn sách |\n\n> Nhắc hạn trả\n";
        let data = crate::powerpoint::write(text, &files, &crate::Look::default()).unwrap();
        let reading = read("Họp.PPTX", &data).unwrap();
        let passages: Vec<(&str, &str, bool)> = reading
            .passages
            .iter()
            .map(|passage| {
                let place = passage.place.as_deref().unwrap();
                (&passage.text[..], place, passage.heading)
            })
            .collect();
        assert_eq!(
            passages,
            [
                ("Báo cáo", "slide 1", true),
                ("Cho Ban giám đốc", "slide 1", false),
                ("Việc", "slide 2", true),
                ("Một\nHai", "slide 2", false),
                ("Mã | Tên", "slide 2", false),
                ("UC01 | Mượn sách", "slide 2", false),
                ("Ghi chú của người nói: Nhắc hạn trả", "slide 2", false),
            ]
        );
    }
}
