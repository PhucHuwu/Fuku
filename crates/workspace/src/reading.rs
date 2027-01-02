//! Reads files of the project: office documents and PDFs as numbered passages, everything else as numbered lines.
//! The numbers are what the agent cites.

use std::{collections::HashSet, io::Cursor, panic::catch_unwind, path::Path, sync::LazyLock};

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use fuku_template::{
    Cell, Item, Kind, ListKind, Outline, Paragraph, Row, SlideText, Table, read_outline,
    read_slides,
};
use regex::Regex;
use serde::Serialize;
use thiserror::Error;

use crate::{api, pictures};

/// Longer passages are split, because a citation of several pages is no help.
const LONGEST: usize = 1500;
/// A PDF with fewer letters than this per page was scanned.
const FEWEST_LETTERS: usize = 20;
/// Stands in a cell that is merged with the one above.
pub(crate) const SAME: &str = "″";
/// Markdown has six levels of headings.
const DEEPEST: usize = 6;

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
    /// Depth of a heading, or of a row that names a group of rows in a sheet. Nothing else has any.
    pub level: u8,
    /// The number or bullet that Word puts in front.
    pub mark: String,
    /// Page, sheet or slide, when the file has them.
    pub place: Option<String>,
    /// Row in the sheet, as Excel shows it.
    pub row: Option<u32>,
    /// What the paragraph or the row of a table is called where the pages of a Word file are shown.
    pub at: Option<String>,
    /// Whether it holds the names of the columns of a table.
    #[serde(skip)]
    pub head: bool,
    /// The words as the first versions of Fuku read them, where the text says more.
    #[serde(skip)]
    pub(crate) plain: Option<String>,
}

impl Passage {
    /// What documents are compared with their sources by. It has to stay the same when Fuku learns to read more of a
    /// file. Otherwise all sources would seem to have changed.
    pub(crate) fn words(&self) -> &str {
        self.plain.as_deref().unwrap_or(&self.text)
    }

    /// With its number, the way the agent sees it.
    pub(crate) fn line(&self) -> String {
        let depth = "#".repeat(self.level.into());
        let space = if depth.is_empty() { "" } else { " " };
        format!("{depth}{space}{}{}", self.mark, self.text)
    }
}

/// Text that says more than its words.
#[derive(Clone, Debug, Default)]
struct Shown {
    text: String,
    words: String,
    /// What both have in common: where it begins in the words and in the text, and how long it is.
    common: Vec<(usize, usize, usize)>,
}

impl Shown {
    fn both(&mut self, text: &str) {
        let place = (self.words.len(), self.text.len(), text.len());
        self.common.push(place);
        self.words.push_str(text);
        self.text.push_str(text);
    }

    fn add(&mut self, text: &str, words: &str) {
        if text == words {
            self.both(text);
        } else {
            self.text.push_str(text);
            self.words.push_str(words);
        }
    }

    fn append(&mut self, other: Self) {
        let (words, text) = (self.words.len(), self.text.len());
        let common = other.common.into_iter();
        let common = common.map(|(from, to, length)| (from + words, to + text, length));
        self.common.extend(common);
        self.words.push_str(&other.words);
        self.text.push_str(&other.text);
    }

    /// Where a place in the words is in the text.
    fn place(&self, at: usize) -> usize {
        let mut common = self.common.iter().rev();
        let before = common.find(|(from, ..)| *from <= at);
        before.map_or(0, |(from, to, length)| to + (at - from).min(*length))
    }
}

/// A passage that may still be too long.
struct Draft {
    shown: Shown,
    passage: Passage,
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
    /// Its secrets cannot be found, so nobody gets to see it.
    #[error("File Postman này bị hỏng nên không đọc được. Hãy xuất lại từ Postman.")]
    Postman,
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
        _ => return lines(name, data),
    };
    let passages: Vec<Passage> = passages.into_iter().flat_map(split).collect();
    if passages.iter().all(|passage| passage.text.is_empty()) {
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
        passages: vec![line(text)],
    })
}

fn lines(name: &str, data: &[u8]) -> Result<Reading, ReadingError> {
    let text = decode(data)
        .filter(|text| !text.contains('\0'))
        .ok_or(ReadingError::Unsupported)?;
    if text.trim().is_empty() {
        return Err(ReadingError::Empty);
    }
    let text = api::readable(name, &text).ok_or(ReadingError::Postman)?;
    let passages = text.lines().map(|text| line(text.trim_end())).collect();
    Ok(Reading {
        lines: true,
        picture: false,
        passages,
    })
}

fn refused(error: fuku_template::TemplateError) -> ReadingError {
    ReadingError::Office(error.to_string())
}

fn line(text: impl Into<String>) -> Passage {
    Passage {
        text: text.into(),
        ..Passage::default()
    }
}

fn draft(text: &str, passage: Passage) -> Draft {
    let mut shown = Shown::default();
    shown.both(text);
    Draft { shown, passage }
}

fn office(outline: &Outline) -> Vec<Draft> {
    let mut drafts = Vec::new();
    for item in outline.parts.iter().flat_map(|part| &part.items) {
        match item {
            // A sheet is a table that starts with its name.
            Item::Table(sheet) if outline.kind == Kind::Xlsx => add_sheet(sheet, &mut drafts),
            Item::Table(table) => add_table(table, &mut drafts),
            Item::Row(_) => {}
            // Pictures and tables of contents say nothing.
            Item::Paragraph(paragraph) if paragraph.fixed.is_some() => {}
            Item::Paragraph(paragraph) => drafts.push(draft(
                &paragraph.plain(),
                Passage {
                    level: paragraph.heading.unwrap_or(0),
                    mark: mark(paragraph),
                    at: Some(paragraph.id.clone()),
                    ..Passage::default()
                },
            )),
        }
    }
    drafts.retain(|draft| !draft.shown.words.trim().is_empty());
    drafts
}

fn rows_of(table: &Table) -> Vec<&Row> {
    let rows = table.rows.iter().filter_map(|item| match item {
        Item::Row(row) => Some(row),
        _ => None,
    });
    rows.collect()
}

/// A table in Word. A row with a single cell names the table, or the rows below it.
fn add_table(table: &Table, drafts: &mut Vec<Draft>) {
    let rows = rows_of(table);
    let mut head = rows.iter().position(|row| row.cells.len() > 1);
    for (at, row) in rows.iter().enumerate() {
        let name = head.is_some() && row.cells.len() == 1;
        let mut shown = Shown::default();
        shown.add(if name { "| " } else { "" }, "");
        shown.append(join(row.cells.iter().flat_map(spread), true));
        shown.add(if name { " |" } else { "" }, "");
        // The names are in the next row when nothing is in this one.
        if head == Some(at) && shown.words.trim().is_empty() {
            head = Some(at + 1);
        }
        drafts.push(Draft {
            shown,
            passage: Passage {
                head: head == Some(at),
                at: Some(row.id.clone()),
                ..Passage::default()
            },
        });
    }
}

fn add_sheet(sheet: &Table, drafts: &mut Vec<Draft>) {
    let name = sheet.rows.first().map(Item::plain).unwrap_or_default();
    let place = Some(if sheet.hidden {
        format!("{name} (ẩn)")
    } else {
        name
    });
    let rows = rows_of(sheet);
    let mut roles = roles(&rows).into_iter();
    for item in sheet.rows.iter().skip(1) {
        let place = place.clone();
        let Item::Row(row) = item else {
            // Text that lies on the sheet.
            let passage = Passage {
                place,
                ..Passage::default()
            };
            drafts.push(draft(&item.plain(), passage));
            continue;
        };
        let role = roles.next().unwrap_or_default();
        let level = match role {
            Role::Group(level) => level,
            _ => 0,
        };
        drafts.push(Draft {
            shown: join(row.cells.iter().map(show), level == 0),
            passage: Passage {
                level,
                head: matches!(role, Role::Head),
                // The id of a row ends with its number, as in "s2!5".
                row: row.id.rsplit('!').next().and_then(|row| row.parse().ok()),
                place,
                ..Passage::default()
            },
        });
    }
}

/// What a row of a sheet is for.
#[derive(Clone, Copy, Default)]
enum Role {
    /// It holds the names of the columns.
    Head,
    /// It names a group of rows, at this depth from 1.
    Group(u8),
    #[default]
    Other,
}

/// Finds out what the rows of a sheet are for, by their looks and the way they fold.
fn roles(rows: &[&Row]) -> Vec<Role> {
    type Look<'a> = (usize, u32, &'a str);
    let looks: Vec<Vec<Look>> = rows
        .iter()
        .map(|row| {
            let cells = row.cells.iter().enumerate();
            let filled = cells.filter(|(_, cell)| !text_of(cell).is_empty());
            let look = filled.map(|(at, cell)| {
                let paragraph = cell.items.first().and_then(Item::paragraph);
                (at, cell.columns, paragraph.map_or("", |one| &one.look[..]))
            });
            look.collect()
        })
        .collect();
    let mut roles = vec![Role::Other; rows.len()];
    // Above the names of the columns stands what the sheet is about.
    let Some(first) = looks.iter().position(|cells| cells.len() > 2) else {
        return roles;
    };
    let names: HashSet<&str> = looks[first].iter().map(|(_, _, look)| *look).collect();
    let is_head = |cells: &[Look]| {
        let fits = |(_, _, look): &Look| !look.is_empty() && names.contains(look);
        cells.len() > 1 && cells.iter().all(fits)
    };
    // An id that is alone in its row looks like other ids.
    let usual: HashSet<Look> = looks[first + 1..]
        .iter()
        .filter(|cells| cells.len() > 1)
        .flatten()
        .copied()
        .collect();
    let folds = rows[first + 1..].iter().any(|row| row.level > 0);
    let mut known: Vec<Look> = Vec::new();
    roles[first] = Role::Head;
    for at in first + 1..rows.len() {
        if is_head(&looks[at]) && !matches!(roles[at - 1], Role::Head) {
            roles[at] = Role::Head;
        }
        let [own] = looks[at][..] else { continue };
        let plain = own.1 == 1 && own.2.is_empty();
        // The next table has a name, too.
        let titled = looks.get(at + 1).is_some_and(|cells| is_head(cells));
        if plain || titled || usual.contains(&own) {
            continue;
        }
        let depth = if folds {
            usize::from(rows[at].level)
        } else {
            // Outer groups come first, and all of one depth look alike.
            known
                .iter()
                .position(|look| *look == own)
                .unwrap_or_else(|| {
                    known.push(own);
                    known.len() - 1
                })
        };
        roles[at] = Role::Group(depth.min(DEEPEST - 1) as u8 + 1);
    }
    roles
}

/// What stands in front of a paragraph in a list. Inner lists stand further to the right.
fn mark(paragraph: &Paragraph) -> String {
    let list = paragraph.list.as_ref();
    let sign = match (&paragraph.number, list) {
        (Some(number), _) => number.trim(),
        (None, Some(list)) if list.kind == ListKind::Bullet => "-",
        _ => return String::new(),
    };
    let space = "  ".repeat(list.map_or(0, |list| list.level));
    format!("{space}{sign} ")
}

/// An item as it is shown in a cell. The columns of tables in a cell are told apart from those around them.
fn written(item: &Item) -> String {
    let join = |texts: Vec<String>, between: &str| {
        let texts = texts.into_iter().filter(|text| !text.is_empty());
        texts.collect::<Vec<_>>().join(between)
    };
    match item {
        Item::Paragraph(paragraph) => {
            let text = match &paragraph.formula {
                Some(formula) if paragraph.pending => format!("(={formula})"),
                Some(_) => paragraph.text.trim().into(),
                None => paragraph.plain(),
            };
            format!("{}{text}", mark(paragraph)).trim_end().into()
        }
        Item::Table(table) => join(table.rows.iter().map(written).collect(), " // "),
        Item::Row(row) => join(row.cells.iter().map(text_of).collect(), " ¦ "),
    }
}

fn text_of(cell: &Cell) -> String {
    show(cell).text
}

fn show(cell: &Cell) -> Shown {
    let mut shown = Shown::default();
    if cell.covered {
        shown.add(SAME, &cell.plain());
        return shown;
    }
    // Most cells of a sheet are empty.
    let empty = |item: &&Item| {
        let paragraph = item.paragraph();
        paragraph
            .is_some_and(|one| one.text.is_empty() && one.fixed.is_none() && one.number.is_none())
    };
    for item in cell.items.iter().filter(|item| !empty(item)) {
        let (text, words) = (written(item), item.plain());
        let between = |before: &str, now: &str| {
            if before.is_empty() || now.is_empty() {
                ""
            } else {
                " ⏎ "
            }
        };
        let (shows, says) = (between(&shown.text, &text), between(&shown.words, &words));
        shown.add(shows, says);
        match text.strip_suffix(&words[..]) {
            Some(sign) => {
                shown.add(sign, "");
                shown.both(&words);
            }
            None => shown.add(&text, &words),
        }
    }
    shown
}

/// A cell in Word, and the empty places of those that it covers.
fn spread(cell: &Cell) -> impl Iterator<Item = Shown> {
    let covered = (1..cell.span).map(|_| Shown::default());
    std::iter::once(show(cell)).chain(covered)
}

/// The cells of a row in one text. With `places`, those that are empty keep theirs, except at the end.
fn join(cells: impl Iterator<Item = Shown>, places: bool) -> Shown {
    let cells: Vec<Shown> = cells.collect();
    let filled = |cell: &Shown| !cell.text.trim().is_empty();
    let last = cells.iter().rposition(filled).unwrap_or(0);
    let mut row = Shown::default();
    for (at, cell) in cells.into_iter().enumerate() {
        let shows = if places {
            (1..=last).contains(&at)
        } else {
            filled(&cell) && !row.text.is_empty()
        };
        let says = !cell.words.is_empty() && !row.words.is_empty();
        let sign = |wanted| if wanted { " | " } else { "" };
        row.add(sign(shows), sign(says));
        row.append(cell);
    }
    row
}

fn slides(slides: &[SlideText]) -> Vec<Draft> {
    let mut drafts = Vec::new();
    for (slide, number) in slides.iter().zip(1..) {
        let mut add = |text: &str, level: u8| {
            if !text.trim().is_empty() {
                let place = Some(format!("slide {number}"));
                drafts.push(draft(
                    text,
                    Passage {
                        level,
                        place,
                        ..Passage::default()
                    },
                ));
            }
        };
        add(&slide.title, 1);
        for text in &slide.texts {
            add(text, 0);
        }
        if !slide.notes.is_empty() {
            add(&format!("Ghi chú của người nói: {}", slide.notes), 0);
        }
    }
    drafts
}

fn workbook(data: &[u8]) -> Option<Vec<Draft>> {
    let mut book = open_workbook_auto_from_rs(Cursor::new(data)).ok()?;
    let mut drafts = Vec::new();
    for (sheet, range) in book.worksheets() {
        let top = range.start().map_or(0, |(row, _)| row);
        let mut headed = false;
        for (number, cells) in (top + 1..).zip(range.rows()) {
            let cells = cells.iter().map(|cell| {
                let mut shown = Shown::default();
                shown.both(&shown_as(cell));
                shown
            });
            let shown = join(cells, true);
            if !shown.words.is_empty() {
                let head = !headed && shown.words.matches(" | ").count() > 1;
                headed |= head;
                drafts.push(Draft {
                    shown,
                    passage: Passage {
                        head,
                        place: Some(sheet.clone()),
                        row: Some(number),
                        ..Passage::default()
                    },
                });
            }
        }
    }
    Some(drafts)
}

pub(crate) fn shown_as(cell: &Data) -> String {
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

fn pdf(data: &[u8]) -> Result<Vec<Draft>, ReadingError> {
    // The reader gives up on some broken files with a panic.
    let pages = catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(data))
        .map_err(|_| ReadingError::Pdf)?
        .map_err(|_| ReadingError::Pdf)?;
    let letters = |text: &str| text.chars().filter(|char| char.is_alphabetic()).count();
    if pages.iter().map(|page| letters(page)).sum::<usize>() < FEWEST_LETTERS * pages.len().max(1) {
        return Err(ReadingError::Scanned);
    }
    let mut drafts = Vec::new();
    for (page, number) in pages.iter().zip(1..) {
        drafts.extend(plain(page).iter().map(|text| {
            let place = Some(format!("trang {number}"));
            draft(
                text,
                Passage {
                    place,
                    ..Passage::default()
                },
            )
        }));
    }
    Ok(drafts)
}

pub(crate) fn decode(data: &[u8]) -> Option<String> {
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
fn plain(text: &str) -> Vec<String> {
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
    passages
}

/// Cuts a long passage at the end of a line or sentence.
fn split(Draft { shown, passage }: Draft) -> Vec<Passage> {
    let words = shown.words.trim_end();
    let begin = |at: usize| words.len() - words[at..].trim_start().len();
    let mut parts = Vec::new();
    let (mut from, mut start) = (begin(0), 0);
    while let Some((limit, _)) = words[from..].char_indices().nth(LONGEST) {
        let head = &words[from..from + limit];
        let at = head
            .rfind('\n')
            .or_else(|| head.rfind(". ").map(|at| at + 1))
            .or_else(|| head.rfind(' '))
            .filter(|&at| at > 0)
            .unwrap_or(limit);
        let end = shown.place(from + at);
        parts.push((&words[from..from + at], &shown.text[start..end]));
        (from, start) = (begin(from + at), end);
    }
    parts.push((&words[from..], &shown.text[start..]));
    let parts = parts.into_iter().enumerate().map(|(index, (words, text))| {
        // A row can begin with an empty cell.
        let text = match text.starts_with(" | ") {
            true => text.trim_end(),
            false => text.trim(),
        };
        Passage {
            text: text.into(),
            mark: match index {
                0 => passage.mark.clone(),
                _ => String::new(),
            },
            head: passage.head && index == 0,
            plain: (text != words.trim()).then(|| words.trim().into()),
            ..passage.clone()
        }
    });
    parts.filter(|part| !part.words().is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packed::packed;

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
        assert!(!word.lines && find(&word, "Giới thiệu").level == 1);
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
                .any(|row| row.shown.text.contains("KHO-NK-02 | Bỏ trống nhà cung cấp"))
        );
        let pdf = read("srs.pdf", &fixture("srs-plain.pdf")).unwrap();
        let place = find(&pdf, "Độ ưu tiên: Trung bình").place.as_deref();
        assert_eq!(place, Some("trang 2"));
    }

    /// What the agent sees and what sources are compared by.
    fn both(reading: &Reading) -> Vec<(String, &str)> {
        let passages = reading.passages.iter();
        passages.map(|one| (one.line(), one.words())).collect()
    }

    #[test]
    fn tables_in_word_keep_their_places_and_numbers() {
        let text = |text: &str| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>");
        let listed = |list: u8, text: &str| {
            let list =
                format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{list}"/></w:numPr>"#);
            format!("<w:p><w:pPr>{list}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
        };
        let cell =
            |looks: &str, content: &str| format!("<w:tc><w:tcPr>{looks}</w:tcPr>{content}</w:tc>");
        let row = |cells: &[String]| format!("<w:tr>{}</w:tr>", cells.concat());
        let below = r#"<w:vMerge w:val="restart"/>"#;
        let table = [
            row(&[cell(r#"<w:gridSpan w:val="4"/>"#, &text("Input"))]),
            row(&["STT", "Tên", "Dài", "Mô tả"].map(|name| cell("", &text(name)))),
            row(&[
                cell("", &listed(1, "")),
                cell("", &text("phone")),
                cell("", &text("")),
                cell(below, &text("Bắt buộc")),
            ]),
            row(&[
                cell("", &listed(1, "")),
                cell(r#"<w:gridSpan w:val="2"/>"#, &text("otp")),
                cell("<w:vMerge/>", &text("")),
            ]),
        ];
        let body = [
            text("Mở đầu"),
            listed(1, "Kiểm tra"),
            listed(2, "Báo lỗi"),
            format!("<w:tbl>{}</w:tbl>", table.concat()),
        ];
        let word = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
        let types = "http://schemas.openxmlformats.org/package/2006/content-types";
        let links = "http://schemas.openxmlformats.org/package/2006/relationships";
        let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let main = "application/vnd.openxmlformats-officedocument.wordprocessingml";
        let list = |id: u8, format: &str, sign: &str| {
            format!(
                r#"<w:abstractNum w:abstractNumId="{id}"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{sign}"/></w:lvl></w:abstractNum>"#
            )
        };
        let files = [
            (
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="{types}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{main}.document.main+xml"/><Override PartName="/word/numbering.xml" ContentType="{main}.numbering+xml"/></Types>"#
                ),
            ),
            (
                "_rels/.rels",
                format!(
                    r#"<Relationships xmlns="{links}"><Relationship Id="rId1" Type="{office}/officeDocument" Target="word/document.xml"/></Relationships>"#
                ),
            ),
            (
                "word/_rels/document.xml.rels",
                format!(
                    r#"<Relationships xmlns="{links}"><Relationship Id="rId1" Type="{office}/numbering" Target="numbering.xml"/></Relationships>"#
                ),
            ),
            (
                "word/numbering.xml",
                format!(
                    r#"<w:numbering {word}>{}{}<w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="2"/></w:num></w:numbering>"#,
                    list(1, "decimal", "%1."),
                    list(2, "bullet", "-")
                ),
            ),
            (
                "word/document.xml",
                format!(
                    "<w:document {word}><w:body>{}</w:body></w:document>",
                    body.concat()
                ),
            ),
        ];
        let files = files
            .each_ref()
            .map(|(name, text)| (*name, text.as_bytes()));
        let reading = read("a.docx", &packed(&files).unwrap()).unwrap();
        let expected = [
            ("Mở đầu", "Mở đầu"),
            ("1. Kiểm tra", "Kiểm tra"),
            ("- Báo lỗi", "Báo lỗi"),
            ("| Input |", "Input"),
            ("STT | Tên | Dài | Mô tả", "STT | Tên | Dài | Mô tả"),
            ("2. | phone |  | Bắt buộc", "phone | Bắt buộc"),
            ("3. | otp |  | ″", "otp"),
        ];
        let expected = expected.map(|(shown, words)| (shown.to_string(), words));
        assert_eq!(both(&reading), expected);
        assert!(reading.passages[4].head);
    }

    #[test]
    fn sheets_tell_groups_merged_cells_and_results() {
        use rust_xlsxwriter::{Color, Format, Formula, Workbook};
        let mut book = Workbook::new();
        let plain = Format::new();
        let color = Format::new().set_background_color(Color::Yellow);
        let sheet = book.add_worksheet().set_name("Đăng nhập").unwrap();
        for (column, name) in ["Mã", "Mục đích", "Kết quả", "Ghi chú"].iter().enumerate()
        {
            sheet.write(1, column as u16, *name).unwrap();
        }
        sheet.write(0, 2, "KỊCH BẢN").unwrap();
        sheet.merge_range(2, 1, 2, 3, "Giao diện", &color).unwrap();
        sheet.merge_range(3, 1, 3, 3, "Ô tên", &color).unwrap();
        let id = Formula::new("=\"A_\"&ROW()").set_result("A_5");
        sheet.write_formula(4, 0, id).unwrap();
        sheet.merge_range(4, 1, 5, 1, "Độ dài", &plain).unwrap();
        sheet.write(4, 2, "Báo lỗi").unwrap();
        sheet.write(5, 0, "A_6").unwrap();
        sheet.write(5, 2, "Lưu được").unwrap();
        sheet.group_rows(3, 5).unwrap();
        sheet.group_rows(4, 5).unwrap();
        book.add_worksheet()
            .set_name("Cũ")
            .unwrap()
            .set_hidden(true)
            .write(0, 0, "Bỏ")
            .unwrap();
        let reading = read("a.xlsx", &book.save_to_buffer().unwrap()).unwrap();
        let expected = [
            (" |  | KỊCH BẢN", "KỊCH BẢN"),
            (
                "Mã | Mục đích | Kết quả | Ghi chú",
                "Mã | Mục đích | Kết quả | Ghi chú",
            ),
            ("# Giao diện", "Giao diện"),
            ("## Ô tên", "Ô tên"),
            ("A_5 | Độ dài | Báo lỗi", "(công thức) | Độ dài | Báo lỗi"),
            ("A_6 | ″ | Lưu được", "A_6 | Lưu được"),
            ("Bỏ", "Bỏ"),
        ];
        let expected = expected.map(|(shown, words)| (shown.to_string(), words));
        assert_eq!(both(&reading), expected);
        assert_eq!(reading.passages[6].place.as_deref(), Some("Cũ (ẩn)"));
        // A test belongs to the groups above it, and to what its merged cell says.
        let lines = crate::checks::from_reading(&reading);
        let last = lines
            .iter()
            .find(|line| line.text.starts_with("A_6"))
            .unwrap();
        assert_eq!(last.text, "A_6 | Độ dài | Lưu được");
        assert_eq!(last.group, "Giao diện > Ô tên");
    }

    #[test]
    fn long_passages_are_cut_between_sentences() {
        let long = "Một câu khá dài về yêu cầu. ".repeat(200);
        let parts = split(draft(&long, Passage::default()));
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
        let data = crate::powerpoint::write(text, &files, &crate::Look::default(), None).unwrap();
        let reading = read("Họp.PPTX", &data).unwrap();
        let passages: Vec<(&str, &str, bool)> = reading
            .passages
            .iter()
            .map(|passage| {
                let place = passage.place.as_deref().unwrap();
                (&passage.text[..], place, passage.level > 0)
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
