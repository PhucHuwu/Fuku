//! Writes a document as an Excel file: every heading with something below it becomes a sheet.

use fuku_diagram::UseCases;
use rust_xlsxwriter::{
    Color, Format, FormatAlign, FormatBorder, Image, Workbook, Worksheet, XlsxError,
};

use crate::{
    Files, Result,
    markdown::{Block, Parsed, Span, parse, plain},
};

const LONGEST_NAME: usize = 31;
/// Wider columns make a printed test case too small to read.
const WIDEST: f64 = 38.0;
/// Height of an empty row in pixels.
const ROW: f32 = 20.0;
/// In pixels, about a page in landscape.
const WIDEST_PICTURE: f64 = 900.0;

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
    build(&sheets, files).map_err(|error| format!("Không tạo được file Excel: {error}"))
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
) -> std::result::Result<Vec<u8>, XlsxError> {
    let base = Format::new()
        .set_font_name("Times New Roman")
        .set_font_size(12)
        .set_text_wrap()
        .set_align(FormatAlign::Top);
    let body = base
        .clone()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0x8A_94_8F));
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
        let mut widths: Vec<f64> = Vec::new();
        let tables = blocks
            .iter()
            .filter(|block| matches!(block, Block::Table(_)))
            .count();
        for block in blocks {
            match block {
                Block::Table(rows) => {
                    let first = row;
                    for (index, cells) in rows.iter().enumerate() {
                        for (column, cell) in cells.iter().enumerate() {
                            let text = plain(cell);
                            let longest = text.split('\n').map(width).fold(0.0, f64::max);
                            if widths.len() <= column {
                                widths.push(0.0);
                            }
                            widths[column] = widths[column].max(longest);
                            let format = if index == 0 { &head } else { &body };
                            write_cell(sheet, row, column as u16, &text, format)?;
                        }
                        row += 1;
                    }
                    if tables == 1 && rows.len() > 1 {
                        sheet.set_freeze_panes(first + 1, 0)?;
                        let last = rows[0].len().saturating_sub(1) as u16;
                        sheet.autofilter(first, 0, row - 1, last)?;
                    }
                    row += 1;
                }
                Block::Diagram(text) if UseCases::parse(text).is_ok() => {
                    row += insert(sheet, row, text)? + 1;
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
        for (column, width) in widths.iter().enumerate() {
            sheet.set_column_width(column as u16, (width + 3.0).clamp(8.0, WIDEST))?;
        }
    }
    book.save_to_buffer()
}

/// Puts a drawing on the sheet. Returns how many rows it covers.
fn insert(sheet: &mut Worksheet, row: u32, text: &str) -> std::result::Result<u32, XlsxError> {
    let failed = XlsxError::ParameterError;
    let diagram = UseCases::parse(text).map_err(failed)?;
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
        .map(|char| if char.is_uppercase() { 1.5 } else { 1.1 })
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
        Block::Code(text) | Block::Diagram(text) => text.lines().map(Into::into).collect(),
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
