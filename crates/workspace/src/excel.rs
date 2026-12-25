//! Writes a document as an Excel file: every heading with something below it becomes a sheet.

use fuku_diagram::Diagram;
use rust_xlsxwriter::{
    Color, DataValidation, Format, FormatAlign, FormatBorder, Formula, Image, Workbook, Worksheet,
    XlsxError,
};

use crate::{
    Files, Result,
    columns::{Column, share},
    markdown::{Block, Parsed, Span, parse, plain},
};

const LONGEST_NAME: usize = 31;
/// Wider columns make a printed test case too small to read.
const WIDEST: f64 = 38.0;
/// A column with long texts may take what the others leave.
const WIDEST_LONG: f64 = 64.0;
const NARROWEST: f64 = 8.0;
/// Room for the button of the filter.
const MARGIN: f64 = 3.0;
/// Height of an empty row in pixels.
const ROW: f32 = 20.0;
/// In pixels, about a page in landscape.
const WIDEST_PICTURE: f64 = 900.0;
/// Width of a column that somebody writes in.
const BLANK: f64 = 32.0;
/// A hidden sheet with what can be chosen.
const CHOICES: &str = "Phương án";

pub fn write(text: &str, files: &Files) -> Result<Vec<u8>> {
    let Parsed { blocks, sources } = parse(text, files);
    let mut sheets: Vec<(String, Vec<Block>)> = Vec::new();
    for block in blocks {
        match block {
            Block::Heading(_, spans) => sheets.push((plain(&spans), Vec::new())),
            block => {
                if sheets.is_empty() {
                    sheets.push(("Sheet1".into(), Vec::new()));
                }
                if let Some((_, blocks)) = sheets.last_mut() {
                    blocks.push(block);
                }
            }
        }
    }
    sheets.retain(|(_, blocks)| !blocks.is_empty());
    if !sources.is_empty() {
        let mut rows = vec![vec![cell("Số"), cell("File")]];
        rows.extend(
            sources
                .iter()
                .enumerate()
                .map(|(index, path)| vec![cell(&(index + 1).to_string()), cell(path)]),
        );
        sheets.push(("Nguồn trích dẫn".into(), vec![Block::Table(rows)]));
    }
    if sheets.is_empty() {
        return Err("Tài liệu chưa có bảng nào để đưa vào Excel.".into());
    }
    finish(&sheets, files)
}

fn failed(error: XlsxError) -> String {
    format!("Không tạo được file Excel: {error}")
}

fn finish(sheets: &[(String, Vec<Block>)], files: &Files) -> Result<Vec<u8>> {
    let book = build(sheets, files);
    book.and_then(|mut book| book.save_to_buffer())
        .map_err(failed)
}

/// A sheet with nothing but a table. Its first row tells what is in the columns.
#[derive(Default)]
pub(crate) struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
    /// Columns for others to write in.
    pub blank: Vec<usize>,
    /// What they can pick in the first of these columns, for each row below the names.
    pub choices: Vec<Vec<String>>,
}

pub(crate) fn write_sheets(all: &[Sheet], files: &Files) -> Result<Vec<u8>> {
    let row = |row: &Vec<String>| row.iter().map(|text| cell(text)).collect();
    let table = |sheet: &Sheet| Block::Table(sheet.rows.iter().map(row).collect());
    let sheets = all
        .iter()
        .map(|sheet| (sheet.name.clone(), vec![table(sheet)]));
    let book = build(&sheets.collect::<Vec<_>>(), files);
    book.and_then(|book| ask(book, all)).map_err(failed)
}

/// Prepares the cells that somebody else fills in.
fn ask(mut book: Workbook, sheets: &[Sheet]) -> std::result::Result<Vec<u8>, XlsxError> {
    // What is written there stays as it is. Otherwise Excel makes a date out of `1/2`.
    let blank = body()
        .set_num_format("@")
        .set_background_color(Color::RGB(0xFF_FB_EB));
    let mut lists: Vec<&Vec<String>> = Vec::new();
    for (index, sheet) in sheets.iter().enumerate() {
        let page = book.worksheet_from_index(index)?;
        for (at, column) in sheet.blank.iter().enumerate() {
            let column = *column as u16;
            page.set_column_width(column, BLANK)?;
            for row in 1..sheet.rows.len() {
                let choices = sheet.choices.get(row - 1).filter(|_| at == 0);
                let row = row as u32;
                page.set_cell_format(row, column, &blank)?;
                let Some(choices) = choices.filter(|choices| !choices.is_empty()) else {
                    continue;
                };
                let known = lists.iter().position(|list| *list == choices);
                let line = known.unwrap_or(lists.len()) + 1;
                if known.is_none() {
                    lists.push(choices);
                }
                // A list in the rule itself could hold no commas.
                let last =
                    rust_xlsxwriter::utility::column_number_to_name(choices.len() as u16 - 1);
                let range = format!("'{CHOICES}'!$A${line}:${last}${line}");
                let list = DataValidation::new()
                    .allow_list_formula(Formula::new(range))
                    .set_input_message("Chọn một phương án, hoặc tự viết câu trả lời.")?
                    .show_error_message(false);
                page.add_data_validation(row, column, row, column, &list)?;
            }
        }
    }
    if !lists.is_empty() {
        let page = book.add_worksheet();
        page.set_name(CHOICES)?.set_hidden(true);
        for (row, list) in lists.iter().enumerate() {
            for (column, choice) in list.iter().enumerate() {
                page.write_string(row as u32, column as u16, choice)?;
            }
        }
    }
    book.save_to_buffer()
}

fn base() -> Format {
    Format::new()
        .set_font_name("Times New Roman")
        .set_font_size(12)
        .set_text_wrap()
        .set_align(FormatAlign::Top)
}

fn body() -> Format {
    base()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0x8A_94_8F))
}

fn cell(text: &str) -> Vec<Span> {
    vec![Span {
        text: text.into(),
        ..Span::default()
    }]
}

fn build(
    sheets: &[(String, Vec<Block>)],
    files: &Files,
) -> std::result::Result<Workbook, XlsxError> {
    let (base, body) = (base(), body());
    let head = body
        .clone()
        .set_bold()
        .set_background_color(Color::RGB(0xEE_F0_F3))
        .set_align(FormatAlign::VerticalCenter);
    let mut book = Workbook::new();
    let mut names = Vec::new();
    for (title, blocks) in sheets {
        let sheet = book.add_worksheet();
        sheet.set_name(sheet_name(title, &mut names))?;
        sheet
            .set_landscape()
            .set_paper_size(9)
            .set_print_fit_to_pages(1, 0);
        let mut row = 0;
        let mut texts: Vec<Vec<String>> = Vec::new();
        let tables = blocks
            .iter()
            .filter(|block| matches!(block, Block::Table(_)))
            .count();
        for block in blocks {
            match block {
                Block::Table(rows) => {
                    let first = row;
                    for (index, cells) in rows.iter().enumerate() {
                        let cells: Vec<String> = cells.iter().map(|cell| plain(cell)).collect();
                        for (column, text) in cells.iter().enumerate() {
                            let format = if index == 0 { &head } else { &body };
                            write_cell(sheet, row, column as u16, text, format)?;
                        }
                        texts.push(cells);
                        row += 1;
                    }
                    if tables == 1 && rows.len() > 1 {
                        sheet.set_freeze_panes(first + 1, 0)?;
                        let last = rows[0].len().saturating_sub(1) as u16;
                        sheet.autofilter(first, 0, row - 1, last)?;
                    }
                    row += 1;
                }
                Block::Diagram((kind, text)) if Diagram::parse(kind, text).is_ok() => {
                    row += insert(sheet, row, kind, text)? + 1;
                }
                Block::Picture { path, text } if files.picture(path).is_ok() => {
                    let (_, data) = files.picture(path).map_err(XlsxError::ParameterError)?;
                    let image = Image::new_from_buffer(&data)?;
                    let scale = (WIDEST_PICTURE / image.width()).min(1.0);
                    let (width, height) = (image.width() * scale, image.height() * scale);
                    let image = image
                        .set_scale_to_size(width, height, true)
                        .set_alt_text(text);
                    sheet.insert_image(row, 0, &image)?;
                    row += (height / f64::from(ROW)).ceil() as u32 + 1;
                }
                block => {
                    for line in lines(block) {
                        sheet.write_string_with_format(
                            row,
                            0,
                            line,
                            &base.clone().unset_text_wrap(),
                        )?;
                        row += 1;
                    }
                }
            }
        }
        for (column, width) in columns(&texts).into_iter().enumerate() {
            sheet.set_column_width(column as u16, width)?;
        }
    }
    Ok(book)
}

/// How wide the columns are. Together they take no more than if each had its own width up to `WIDEST`, but long
/// texts get the room that others do not need, so that the rows stay low.
fn columns(rows: &[Vec<String>]) -> Vec<f64> {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut room = 0.0;
    let mut found = Vec::new();
    for column in 0..count {
        let texts = || rows.iter().filter_map(move |row| row.get(column));
        let line = |text: &str| width(text) + MARGIN;
        let cells: Vec<Vec<f64>> = texts()
            .map(|cell| cell.split('\n').map(line).collect())
            .collect();
        let whole = cells.iter().flatten().copied().fold(0.0, f64::max);
        // Names of columns stay on one line.
        let head = texts().next().map_or(0.0, |head| line(head));
        let words = texts().flat_map(|cell| cell.split_whitespace()).map(line);
        let least = words.fold(head, f64::max).clamp(NARROWEST, WIDEST);
        room += whole.clamp(NARROWEST, WIDEST) - least;
        found.push(Column {
            width: least,
            most: whole.min(WIDEST_LONG),
            cells,
        });
    }
    share(&mut found, room, 2.0, MARGIN);
    found.into_iter().map(|column| column.width).collect()
}

/// Puts a drawing on the sheet. Returns how many rows it covers.
fn insert(
    sheet: &mut Worksheet,
    row: u32,
    kind: &str,
    text: &str,
) -> std::result::Result<u32, XlsxError> {
    let failed = XlsxError::ParameterError;
    let diagram = Diagram::parse(kind, text).map_err(failed)?;
    let picture = diagram.draw();
    let image = Image::new_from_buffer(&picture.png(2.0).map_err(failed)?)?
        .set_scale_to_size(picture.width, picture.height, true)
        .set_alt_text(diagram.describe());
    sheet.insert_image(row, 0, &image)?;
    Ok((picture.height / ROW).ceil() as u32)
}

/// About how wide a line is, in the unit of Excel's columns. A code such as `TC_LOGIN_001` has to fit on one line.
fn width(line: &str) -> f64 {
    line.chars()
        .map(|char| match char {
            // Dots to write on.
            '…' => 2.1,
            _ if char.is_uppercase() => 1.5,
            _ => 1.1,
        })
        .sum()
}

/// Counts are numbers. Everything else stays as it is written, such as `001` or something that looks like a formula.
fn write_cell(
    sheet: &mut Worksheet,
    row: u32,
    column: u16,
    text: &str,
    format: &Format,
) -> std::result::Result<(), XlsxError> {
    let whole = text.len() < 10
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    match text.parse::<u32>().ok().filter(|_| whole) {
        Some(number) => sheet.write_number_with_format(row, column, number, format)?,
        None => sheet.write_string_with_format(row, column, text, format)?,
    };
    Ok(())
}

fn lines(block: &Block) -> Vec<String> {
    match block {
        Block::Paragraph(spans) => plain(spans).lines().map(Into::into).collect(),
        Block::Code(text) | Block::Diagram((_, text)) => text.lines().map(Into::into).collect(),
        Block::Picture { text, .. } => vec![text.clone()],
        Block::Quote(blocks) => blocks.iter().flat_map(lines).collect(),
        Block::List { start, items } => {
            let mut all = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let mark = start.map_or("- ".into(), |start| format!("{}. ", start + index as u64));
                for (index, line) in item.iter().flat_map(lines).enumerate() {
                    all.push(if index == 0 {
                        format!("{mark}{line}")
                    } else {
                        format!("   {line}")
                    });
                }
            }
            all
        }
        Block::Heading(..) | Block::Table(_) | Block::Contents | Block::PageBreak => Vec::new(),
    }
}

/// Excel allows 31 characters, not these ones, and no name twice.
fn sheet_name(title: &str, known: &mut Vec<String>) -> String {
    let clean: String = title
        .chars()
        .map(|char| if "[]:*?/\\".contains(char) { ' ' } else { char })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches('\'');
    let clean = if clean.is_empty() { "Sheet" } else { clean };
    let mut name: String = clean.chars().take(LONGEST_NAME).collect();
    let mut number = 2;
    while known.contains(&name.to_lowercase()) {
        let end = format!(" ({number})");
        name = clean
            .chars()
            .take(LONGEST_NAME - end.len())
            .collect::<String>()
            + &end;
        number += 1;
    }
    known.push(name.to_lowercase());
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagrams_lie_above_what_follows_them() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "# A\n\n```usecase\nX -> UC01\nUC01: Tên\n```\n\nSau\n\n```usecase\nsai\n```\n";
        let data = write(text, &files).unwrap();
        let zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        assert!(zip.index_for_name("xl/media/image1.png").is_some());
        let rows = crate::reading::read("a.xlsx", &data).unwrap().passages;
        let texts: Vec<_> = rows.iter().map(|row| &row.text[..]).collect();
        assert_eq!(texts, ["Sau", "sai"]);
    }

    #[test]
    fn long_texts_get_the_room_that_short_ones_leave() {
        let long = "Hệ thống báo lỗi khi hai người đặt cùng một phòng. ".repeat(8);
        let texts = |cells: &[&str]| cells.iter().map(|cell| cell.to_string()).collect();
        let mut rows = vec![texts(&["Mã", "Vị trí", "Mức độ", "Vấn đề"])];
        rows.push(texts(&[
            "TC_DANGNHAP_001",
            &"một ".repeat(12),
            "Cao",
            &long,
        ]));
        rows.extend((2..9).map(|_| texts(&["TC_DANGNHAP_002", "FR01", "Cao", &long])));
        let widths = columns(&rows);
        assert!(widths[0] >= width("TC_DANGNHAP_001"), "{widths:?}");
        assert!(widths[1] < WIDEST && widths[3] > WIDEST, "{widths:?}");
        assert!(widths.iter().sum::<f64>() <= 2.0 * WIDEST + widths[0] + widths[2] + 1.0);
        assert!(columns(&[]).is_empty());
    }

    #[test]
    fn headings_become_sheets() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.txt"), "x").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let table = "| Mã | Các bước |\n|---|---|\n| 001 | 1. Mở<br>2. =Lưu [[a.txt:1]] |\n";
        let text =
            format!("# Đăng nhập: một/hai\n\nGhi chú\n\n{table}\n# Đăng nhập: một/hai\n\n{table}");
        let data = write(&text, &files).unwrap();
        let reading = crate::reading::read("a.xlsx", &data).unwrap();
        let find = |text: &str| {
            reading
                .passages
                .iter()
                .find(|row| row.text.contains(text))
                .unwrap()
        };
        assert_eq!(
            find("001 | 1. Mở").place.as_deref(),
            Some("Đăng nhập một hai")
        );
        assert!(
            reading
                .passages
                .iter()
                .any(|row| row.place.as_deref() == Some("Đăng nhập một hai (2)"))
        );
        assert_eq!(find("1 | a.txt").place.as_deref(), Some("Nguồn trích dẫn"));
        assert!(write("# Trống", &files).is_err());
    }
}
