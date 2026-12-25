//! Splits an Excel file into items with ids: sheets are s1, s2..., rows s1!5 and cells s1!B5.

use std::collections::{HashMap, HashSet};

use super::{
    clean::merged,
    formula::column_name,
    outside,
    styles::is_on,
    workbook::{Sheet, Workbook, cells, rows},
};
use crate::{
    model::{Cell, Fixed, Item, Kind, Outline, Paragraph, Part, Result, Row, Table},
    ooxml::dom::Node,
};

/// An open Excel file split into items with ids.
pub struct XlsxFile {
    pub workbook: Workbook,
    pub outline: Outline,
}

/// Rows that are missing in the file still count as empty lines between others, unless there are too many.
const LONGEST_GAP: u32 = 100;

/// Content further to the right is a stray cell. Rows are not made that long because of it.
const WIDEST_TABLE: u32 = 200;

impl XlsxFile {
    pub fn open(data: &[u8]) -> Result<Self> {
        let mut workbook = Workbook::open(data)?;
        let mut items = Vec::new();
        let mut notes = Vec::new();
        for (index, sheet) in workbook.sheets.clone().iter().enumerate() {
            let id = format!("s{}", index + 1);
            let mut lines = vec![Item::Paragraph(Paragraph {
                id: format!("{id}!tab"),
                text: sheet.name.clone(),
                look: "tên trang tính".into(),
                ..Paragraph::default()
            })];
            for text in outside::texts(&mut workbook.package, sheet)? {
                lines.push(Item::Paragraph(Paragraph {
                    id: format!("{id}!{}", text.name),
                    text: text.text,
                    look: text.look.into(),
                    ..Paragraph::default()
                }));
            }
            lines.extend(read_rows(&workbook, sheet, &id));
            notes.extend(note(&mut workbook, sheet, &id)?);
            items.push(Item::Table(Table {
                id,
                rows: lines,
                hidden: sheet.hidden,
            }));
        }
        let outline = Outline {
            kind: Kind::Xlsx,
            parts: vec![Part {
                id: "s".into(),
                title: "File Excel".into(),
                items,
                notes,
            }],
            warnings: std::mem::take(&mut workbook.warnings),
        };
        Ok(Self { workbook, outline })
    }
}

/// Index of the sheet an id belongs to, and the rest of the id: "s2!B5" → 1 and "B5".
pub fn place_of(id: &str) -> (usize, &str) {
    let (sheet, place) = id.split_once('!').unwrap_or((id, ""));
    let number: usize = sheet[1..].parse().expect("ids of sheets end with a number");
    (number - 1, place)
}

fn read_rows(workbook: &Workbook, sheet: &Sheet, id: &str) -> Vec<Item> {
    let dom = &workbook.package.dom;
    let mut lines: Vec<(u32, Vec<(u32, Paragraph)>)> = Vec::new();
    let mut levels = HashMap::new();
    for (row, line) in rows(dom, sheet.root) {
        let level = dom.attr(line, "outlineLevel");
        levels.insert(row, level.and_then(|level| level.parse().ok()).unwrap_or(0));
        let filled = cells(dom, line).into_iter().filter_map(|(column, cell)| {
            let paragraph = read_cell(workbook, cell)?;
            Some((column, paragraph))
        });
        lines.push((row, filled.collect()));
    }
    while lines.last().is_some_and(|(_, cells)| cells.is_empty()) {
        lines.pop();
    }
    let used = lines.iter().flat_map(|(_, cells)| cells);
    let columns = used.map(|&(column, _)| column);
    let width = columns
        .filter(|&column| column <= WIDEST_TABLE)
        .max()
        .unwrap_or_default();
    let mut sizes: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
    let mut covered = HashSet::new();
    let bottom = lines.last().map_or(0, |&(row, _)| row);
    for area in merged(dom, sheet.root) {
        let (Some((left, right)), Some((top, end))) = (area.columns, area.rows) else {
            continue;
        };
        sizes.insert((left, top), (right - left + 1, end - top + 1));
        covered.extend((top + 1..=end.min(bottom)).map(|row| (left, row)));
    }
    let row_item = |row: u32, filled: Vec<(u32, Paragraph)>| {
        let last = filled.last().map_or(0, |&(column, _)| column);
        let mut filled: HashMap<u32, Paragraph> = filled.into_iter().collect();
        let cells = (1..=width.max(last)).map(|column| {
            let id = format!("{id}!{}{row}", column_name(column));
            let mut paragraph = filled.remove(&column).unwrap_or_default();
            paragraph.id.clone_from(&id);
            let (columns, rows) = sizes.get(&(column, row)).copied().unwrap_or((1, 1));
            Cell {
                columns,
                rows,
                covered: covered.contains(&(column, row)),
                ..Cell::new(id, vec![Item::Paragraph(paragraph)])
            }
        });
        Item::Row(Row {
            id: format!("{id}!{row}"),
            cells: cells.collect(),
            level: levels.get(&row).copied().unwrap_or(0),
        })
    };
    let mut out = Vec::new();
    let mut next = 1;
    for (row, filled) in lines {
        if row - next <= LONGEST_GAP {
            out.extend((next..row).map(|row| row_item(row, Vec::new())));
        }
        out.push(row_item(row, filled));
        next = row + 1;
    }
    out
}

/// None for empty cells.
fn read_cell(workbook: &Workbook, cell: Node) -> Option<Paragraph> {
    let dom = &workbook.package.dom;
    let text = workbook.show(cell);
    let formula = dom.child(cell, "f").map(|formula| dom.text(formula));
    if formula.is_none() && text.trim().is_empty() {
        return None;
    }
    let look = workbook.styles.of(dom, cell);
    let plain = formula.is_none() && dom.child(cell, "v").is_some();
    let is_number = plain && matches!(dom.attr(cell, "t"), None | Some("n"));
    let runs = dom.find(cell, &["r"]);
    let bold = |&run: &Node| {
        dom.child(run, "rPr")
            .map_or(look.bold, |format| is_on(dom, dom.child(format, "b")))
    };
    let bold = if runs.is_empty() {
        look.bold
    } else {
        runs.iter().all(bold)
    };
    let mut words = Vec::new();
    if bold {
        words.push("đậm".to_string());
    }
    words.extend(look.fill.map(|fill| format!("nền {fill}")));
    Some(Paragraph {
        text,
        look: words.join(", "),
        bold,
        fixed: formula.is_some().then_some(Fixed::Formula),
        pending: formula.is_some() && dom.child(cell, "v").is_none(),
        formula,
        format: is_number.then_some(look.format),
        ..Paragraph::default()
    })
}

/// What cannot be seen from the rows alone.
fn note(workbook: &mut Workbook, sheet: &Sheet, id: &str) -> Result<Option<String>> {
    let (mut pictures, mut charts) = (0, 0);
    for (part, drawing) in workbook.package.related_roots(&sheet.part, "drawing")? {
        pictures += workbook.package.dom.find(drawing, &["pic"]).len();
        let kinds = workbook.package.relationships(&part).into_iter();
        charts += kinds.filter(|rel| rel.kind.starts_with("chart")).count();
    }
    let mut notes = Vec::new();
    if sheet.hidden {
        notes.push("là trang ẩn".to_string());
    }
    for (count, what) in [(pictures, "hình"), (charts, "biểu đồ")] {
        if count > 0 {
            notes.push(format!("có {count} {what}"));
        }
    }
    Ok((!notes.is_empty()).then(|| format!("{id} {}", notes.join(", "))))
}
