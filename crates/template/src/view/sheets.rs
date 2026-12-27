//! Excel files as they look when somebody opens them.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{
    color::Color,
    drawing::{Basis, Drawer},
    look::{Kind, Look, Looks},
    media::{Media, Pictures},
    page::{Text, Thing},
    reckon::{Slot, Value, Values},
    shape::{Frame, Theme, emu, is_on},
};
use crate::{
    model::{Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    xlsx::{
        clean::merged,
        formula::{Area, corner},
        number::Format,
        text::{read_text, unescape},
        workbook::main_element,
    },
};

/// More cells make the window slow. Counted over all sheets.
const MOST: usize = 300_000;
/// Of a row about which nothing is said, in points.
const ROW: f32 = 15.0;
/// Of a column about which nothing is said, in letters.
const COLUMN: f32 = 9.14;
/// What stays free beside the text of a cell, in letters.
const FREE: f32 = 0.71;
/// The last column that Excel has.
const LAST: u32 = 16_384;
/// More points of a chart cannot be told from each other.
const POINTS: usize = 2000;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub sheets: Vec<Sheet>,
    /// How cells look, by the numbers that the cells have for them.
    pub looks: Vec<Look>,
    /// By the names that the sheets use.
    #[serde(skip)]
    pub pictures: Pictures,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub name: String,
    pub hidden: bool,
    /// Of its tab.
    pub color: Option<String>,
    /// Whether thin lines stand between the cells.
    pub ruled: bool,
    /// How many columns and rows stay in their places while the others move.
    pub frozen: [u32; 2],
    /// In points. Hidden columns have none.
    pub widths: Vec<f32>,
    /// Of rows about which nothing is said, in points.
    pub usual: f32,
    pub rows: Vec<Line>,
    /// Cells that are one: the column and the row of the first, and how many there are across and down.
    pub joined: Vec<[u32; 4]>,
    /// Pictures, shapes and charts.
    pub things: Vec<Lying>,
    /// What people have noted at cells: the column, the row and the text.
    pub notes: Vec<(u32, u32, String)>,
    /// How many rows at the end are left out.
    pub more: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub row: u32,
    /// In points. Hidden rows have none. Nothing is said about rows that are as high as their text.
    pub height: Option<f32>,
    pub cells: Vec<Cell>,
}

/// A cell: its column, the number of its look, and its text. Nothing stands for a formula whose result is not known.
/// Text with several looks is there once more in its parts.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Cell(
    pub u32,
    pub usize,
    pub Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub Vec<Text>,
);

/// A thing that lies on the cells.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lying {
    /// Where its corner is, and how far in it is there, in points.
    pub column: u32,
    pub row: u32,
    pub thing: Thing,
}

/// A sheet of which nothing is known but what stands in its cells.
#[derive(Clone, Debug, Default)]
pub struct Plain {
    pub name: String,
    pub rows: Vec<PlainRow>,
}

#[derive(Clone, Debug, Default)]
pub struct PlainRow {
    pub row: u32,
    /// Of the first cell.
    pub column: u32,
    /// The texts, and whether they are numbers.
    pub cells: Vec<(String, bool)>,
}

/// A sheet before it is read.
struct Raw {
    name: String,
    hidden: bool,
    root: Node,
    drawing: Option<(Node, Media)>,
    tables: Vec<Node>,
    notes: Vec<Node>,
}

/// Texts that cells share, and where those with several looks are.
type Shared = Vec<(String, Option<Node>)>;

fn number(dom: &Dom, node: Node, name: &str) -> Option<f32> {
    dom.attr(node, name)?.parse().ok()
}

/// Sheets without looks. Their columns are as wide as their texts, and long texts have several lines.
pub fn plain(sheets: Vec<Plain>) -> Book {
    /// Of a letter in the usual size, in points.
    const LETTER: f32 = 5.6;
    const WIDEST: f32 = 260.0;
    let most = (MOST / sheets.len().max(1)).max(20_000);
    let sheets = sheets.into_iter().map(|Plain { name, rows }| {
        let mut left = most;
        let count = rows.len();
        let kept: Vec<PlainRow> = rows
            .into_iter()
            .take_while(|row| {
                let fits = left > 0;
                left = left.saturating_sub(row.cells.len());
                fits
            })
            .collect();
        let mut widths: Vec<f32> = Vec::new();
        for row in &kept {
            for (at, (text, _)) in (row.column as usize - 1..).zip(&row.cells) {
                let longest = text.lines().map(|line| line.chars().count()).max();
                let width = longest.unwrap_or(0) as f32 * LETTER + 8.0;
                if widths.len() <= at {
                    widths.resize(at + 1, COLUMN * LETTER);
                }
                widths[at] = widths[at].max(width.min(WIDEST));
            }
        }
        Sheet {
            name,
            ruled: true,
            usual: ROW,
            more: count - kept.len(),
            rows: kept
                .into_iter()
                .map(|PlainRow { row, column, cells }| Line {
                    row,
                    height: None,
                    cells: (column..)
                        .zip(cells)
                        .filter(|(_, (text, _))| !text.is_empty())
                        .map(|(column, (text, number))| {
                            Cell(column, number.into(), Some(text), Vec::new())
                        })
                        .collect(),
                })
                .collect(),
            widths,
            ..Sheet::default()
        }
    });
    let look = |number: bool| Look {
        number,
        size: 11.0,
        align: if number { "right" } else { "left" },
        stands: "top",
        wraps: !number,
        ..Look::default()
    };
    Book {
        sheets: sheets.collect(),
        looks: vec![look(false), look(true)],
        pictures: Pictures::new(),
    }
}

pub fn sheets(data: &[u8]) -> Result<Book> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = main_element(&mut package, &main)?;
    let theme = match package.related(&main, "theme") {
        Some(theme) => {
            let root = package.root(&theme)?;
            Theme::read(&package.dom, root)
        }
        None => Theme::default(),
    };
    let styles = package.related(&main, "styles");
    let styles = styles.map(|styles| package.root(&styles)).transpose()?;
    let texts = package.related(&main, "sharedStrings");
    let texts = texts.map(|texts| package.root(&texts)).transpose()?;
    let raw = raw(&mut package, &main, root)?;
    let dom = &mut package.dom;
    let texts = texts.map_or(Vec::new(), |texts| dom.children_named(texts, "si"));
    let texts = texts.into_iter().map(|text| {
        let several = dom.child(text, "r").is_some();
        (unescape(&read_text(dom, text)), several.then_some(text))
    });
    let shared: Shared = texts.collect();
    let bare = bare(dom, &raw);
    let values = values(dom, &raw, &shared, !bare.is_empty());
    for (holder, formula) in bare {
        fill(dom, holder, &values.named(&formula, POINTS))?;
    }
    let dom = &package.dom;
    let settings = dom.child(root, "workbookPr");
    let date1904 = settings.is_some_and(|settings| is_on(dom.attr(settings, "date1904")));
    let mut looks = Looks::new(dom, &theme, styles, date1904);
    let letters = styles.and_then(|styles| {
        let font = dom.path(styles, &["fonts", "font"])?;
        dom.value(font, &["sz"])?.parse::<f32>().ok()
    });
    // About half as wide as they are high, in whole pixels.
    let letters = letters.unwrap_or(11.0);
    let letter = (letters * 96.0 / 72.0 * 0.5).round() * 0.75;
    let mut pictures = Pictures::new();
    let most = (MOST / raw.len().max(1)).max(20_000);
    let sheets = raw.iter().map(|raw| {
        let reader = Reader {
            package: &package,
            dom,
            theme: &theme,
            shared: &shared,
            values: &values,
            letters,
            letter,
            most,
        };
        reader.sheet(raw, &mut looks, &mut pictures)
    });
    Ok(Book {
        sheets: sheets.collect(),
        looks: looks.used,
        pictures,
    })
}

fn raw(package: &mut Package, main: &str, root: Node) -> Result<Vec<Raw>> {
    let links = package.relationships(main);
    let list = package.dom.child(root, "sheets");
    let mut found = Vec::new();
    for entry in list.map_or(Vec::new(), |list| package.dom.children(list)) {
        let dom = &package.dom;
        let name = dom.attr(entry, "name").unwrap_or_default().to_string();
        let hidden = dom
            .attr(entry, "state")
            .is_some_and(|state| state != "visible");
        let id = dom.link_name(entry).and_then(|name| {
            let mut attributes = dom.attributes(entry).iter();
            attributes.find(|(key, _)| **key == *name).map(|(_, id)| id)
        });
        let link = links.iter().find(|link| Some(&link.id) == id);
        let Some(part) = link
            .map(|link| &link.target)
            .filter(|part| package.has(part))
        else {
            continue;
        };
        let roots = |package: &mut Package, kind: &str| -> Result<Vec<Node>> {
            let roots = package.related_roots(part, kind)?.into_iter();
            Ok(roots.map(|(_, root)| root).collect())
        };
        let drawing = match package.related(part, "drawing") {
            Some(drawing) => Some((package.root(&drawing)?, Media::load(package, &drawing)?)),
            None => None,
        };
        found.push(Raw {
            name,
            hidden,
            root: package.root(part)?,
            drawing,
            tables: roots(package, "table")?,
            notes: roots(package, "comments")?,
        });
    }
    if found.is_empty() {
        return Err(TemplateError::new("File Excel không có trang tính nào."));
    }
    Ok(found)
}

/// The rows of a sheet with their numbers. Some programs leave the numbers out when nothing is skipped.
fn rows(dom: &Dom, sheet: Node) -> Vec<(u32, Node)> {
    let data = dom.child(sheet, "sheetData");
    let rows = data.map_or(Vec::new(), |data| dom.children_named(data, "row"));
    let mut last = 0;
    let numbered = rows.into_iter().map(|row| {
        let own = dom.attr(row, "r").and_then(|own| own.parse().ok());
        last = own.unwrap_or(last + 1);
        (last, row)
    });
    numbered.collect()
}

fn cells(dom: &Dom, row: Node) -> Vec<(u32, Node)> {
    let mut last = 0;
    let cells = dom.children_named(row, "c").into_iter().map(|cell| {
        let own = dom.attr(cell, "r").and_then(corner);
        let own = own.and_then(|own| Some(own.column?.at));
        last = own.unwrap_or(last + 1);
        (last, cell)
    });
    cells.collect()
}

/// The result of a formula, or what stands in a cell without one. Some programs write an empty one for all formulas.
fn result(dom: &Dom, cell: Node) -> Option<String> {
    let result = dom.text(dom.child(cell, "v")?);
    let text = dom.attr(cell, "t") == Some("str");
    (text || !result.is_empty()).then_some(result)
}

fn slot(dom: &Dom, shared: &Shared, cell: Node) -> Slot {
    let known = match (dom.attr(cell, "t"), result(dom, cell)) {
        (Some("inlineStr"), _) => {
            let text = dom.child(cell, "is").map(|text| read_text(dom, text));
            Value::Text(unescape(&text.unwrap_or_default()))
        }
        (_, None) => {
            return match dom.child(cell, "f") {
                Some(formula) => Slot::Open(dom.text(formula)),
                None => Slot::Known(Value::Empty),
            };
        }
        (Some("s"), Some(at)) => {
            let text = at
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|at| shared.get(at));
            text.map_or(Value::Empty, |(text, _)| Value::Text(text.clone()))
        }
        (Some("b"), Some(value)) => Value::Bool(value.trim() == "1"),
        (Some("e"), Some(_)) => Value::Error,
        (Some("str" | "d"), Some(value)) => Value::Text(unescape(&value)),
        (_, Some(value)) => match value.trim().parse() {
            Ok(number) => Value::Number(number),
            Err(_) => Value::Text(value),
        },
    };
    Slot::Known(known)
}

/// What charts are made of, where the file only names the cells: the element for it, and the formula with the names.
fn bare(dom: &Dom, sheets: &[Raw]) -> Vec<(Node, String)> {
    let drawings = sheets.iter().filter_map(|sheet| sheet.drawing.as_ref());
    let charts = drawings.flat_map(|(_, media)| media.roots());
    let holders = charts.flat_map(|chart| dom.find(chart, &["numRef", "strRef"]));
    let bare = holders.filter(|&holder| {
        let kept = ["numCache", "strCache"]
            .iter()
            .find_map(|name| dom.child(holder, name));
        kept.is_none_or(|kept| dom.child(kept, "pt").is_none())
    });
    bare.filter_map(|holder| Some((holder, dom.text(dom.child(holder, "f")?))))
        .collect()
}

/// Keeps the values of cells in a chart, as Excel does.
fn fill(dom: &mut Dom, holder: Node, values: &[Value]) -> Result<()> {
    let points = values.iter().enumerate();
    let points = points.filter(|(_, value)| **value != Value::Empty);
    let points = points.map(|(at, value)| {
        let text = value.text().replace('&', "&amp;").replace('<', "&lt;");
        format!(r#"<c:pt idx="{at}"><c:v>{text}</c:v></c:pt>"#)
    });
    let points: String = points.collect();
    let count = values.len();
    let kept = format!(r#"<c:numCache><c:ptCount val="{count}"/>{points}</c:numCache>"#);
    let kept = dom.parse(&kept)?;
    dom.append(holder, kept);
    Ok(())
}

/// What stands in all cells, if something in the file depends on it.
fn values(dom: &Dom, sheets: &[Raw], shared: &Shared, needed: bool) -> Values {
    let mut values = Values::default();
    let open = |cell: &Node| dom.child(*cell, "f").is_some() && result(dom, *cell).is_none();
    let needed = needed
        || sheets.iter().any(|sheet| {
            dom.child(sheet.root, "conditionalFormatting").is_some()
                || rows(dom, sheet.root)
                    .into_iter()
                    .any(|(_, row)| dom.children_named(row, "c").iter().any(open))
        });
    if !needed {
        return values;
    }
    for sheet in sheets {
        let rows = rows(dom, sheet.root).into_iter();
        let all = rows.flat_map(|(row, line)| {
            let cells = cells(dom, line).into_iter();
            cells.map(move |(column, cell)| ((column, row), slot(dom, shared, cell)))
        });
        let all = all.filter(|(_, slot)| !matches!(slot, Slot::Known(Value::Empty)));
        values
            .sheets
            .insert(sheet.name.to_lowercase(), all.collect());
    }
    values
}

/// A table with its own look: where it is, its rows with names and sums, and the numbers of its changes.
struct Styled {
    area: Area,
    head: bool,
    last: bool,
    sides: [bool; 2],
    stripes: bool,
    looks: [Option<usize>; 7],
}

impl Styled {
    fn changes(&self, column: u32, row: u32) -> Vec<usize> {
        let (Some((left, right)), Some((top, bottom))) = (self.area.columns, self.area.rows) else {
            return Vec::new();
        };
        if !self.area.contains(column, row) {
            return Vec::new();
        }
        let (head, last) = (self.head && row == top, self.last && row == bottom);
        let body = !head && !last;
        let striped = (row - top).saturating_sub(u32::from(self.head));
        let odd = striped.is_multiple_of(2);
        let parts = [
            head,
            last,
            self.sides[0] && column == left && body,
            self.sides[1] && column == right && body,
            self.stripes && body && odd,
            self.stripes && body && !odd,
            true,
        ];
        let looks = self.looks.iter().zip(parts).filter(|(_, is)| *is);
        looks.filter_map(|(look, _)| *look).collect()
    }
}

struct Reader<'v> {
    package: &'v Package,
    dom: &'v Dom,
    theme: &'v Theme,
    shared: &'v Shared,
    values: &'v Values,
    /// The size of the usual letters and the width of one of them, in points.
    letters: f32,
    letter: f32,
    /// How many cells of the sheet are shown.
    most: usize,
}

impl Reader<'_> {
    fn sheet(&self, raw: &Raw, looks: &mut Looks, pictures: &mut Pictures) -> Sheet {
        let dom = self.dom;
        let view = dom.path(raw.root, &["sheetViews", "sheetView"]);
        let pane = view.and_then(|view| dom.child(view, "pane"));
        let pane = pane.filter(|&pane| {
            let state = dom.attr(pane, "state");
            state.is_some_and(|state| state.starts_with("frozen"))
        });
        let split =
            |name: &str| pane.and_then(|pane| number(dom, pane, name)).unwrap_or(0.0) as u32;
        let format = dom.child(raw.root, "sheetFormatPr");
        let usual = format.and_then(|format| number(dom, format, "defaultRowHeight"));
        let color = dom.path(raw.root, &["sheetPr", "tabColor"]);
        let color = color.and_then(|color| looks.color(color));
        let mut sheet = Sheet {
            name: raw.name.clone(),
            hidden: raw.hidden,
            color: color.map(|color| color.to_string()),
            ruled: view.is_none_or(|view| {
                dom.attr(view, "showGridLines")
                    .is_none_or(|on| is_on(Some(on)))
            }),
            frozen: ["xSplit", "ySplit"].map(split),
            usual: usual.unwrap_or(ROW),
            ..Sheet::default()
        };
        let tables: Vec<Styled> = raw
            .tables
            .iter()
            .filter_map(|&table| self.styled(table, looks))
            .collect();
        let rules = self.rules(raw, looks);
        let name = raw.name.to_lowercase();
        sheet.widths = self.widths(raw.root, LAST);
        sheet.joined = merged(dom, raw.root)
            .into_iter()
            .filter_map(|area| {
                let ((left, right), (top, bottom)) = (area.columns?, area.rows?);
                Some([left, top, right - left + 1, bottom - top + 1])
            })
            .collect();
        let joined: HashMap<(u32, u32), u32> = sheet
            .joined
            .iter()
            .map(|&[left, top, across, _]| ((left, top), across))
            .collect();
        let mut count = 0;
        let mut widest = 0;
        for (row, line) in rows(dom, raw.root) {
            if count > self.most {
                sheet.more += 1;
                continue;
            }
            let hidden = is_on(dom.attr(line, "hidden"));
            let mut shown = Line {
                row,
                height: if hidden {
                    Some(0.0)
                } else {
                    number(dom, line, "ht")
                },
                cells: Vec::new(),
            };
            for (column, cell) in cells(dom, line) {
                let slot = slot(dom, self.shared, cell);
                let mut changes = rules.changes(self, &name, (column, row), &slot, looks);
                changes.extend(tables.iter().flat_map(|table| table.changes(column, row)));
                let across = joined.get(&(column, row)).copied().unwrap_or(1);
                let widths = sheet.widths.iter().skip(column as usize - 1);
                let room = widths.take(across as usize).sum();
                let shown_cell = self.cell(&name, (column, row), cell, &slot, room, changes, looks);
                let look = &looks.used[shown_cell.1];
                let bare = look.fill.is_none() && look.lines.iter().all(Option::is_none);
                if shown_cell.2.as_deref() == Some("") && bare {
                    continue;
                }
                widest = widest.max(column);
                shown.cells.push(shown_cell);
            }
            count += shown.cells.len();
            if !shown.cells.is_empty() || shown.height.is_some() {
                sheet.rows.push(shown);
            }
        }
        for [left, _, across, _] in &sheet.joined {
            widest = widest.max(left + (across - 1).min(200));
        }
        if let Some((root, media)) = &raw.drawing {
            self.lying(*root, media, pictures, &mut sheet);
        }
        sheet.widths.truncate(widest.max(sheet.frozen[0]) as usize);
        sheet.notes = self.notes(&raw.notes);
        sheet
    }

    #[expect(clippy::too_many_arguments, reason = "they are all about one cell")]
    fn cell(
        &self,
        sheet: &str,
        place: (u32, u32),
        cell: Node,
        slot: &Slot,
        room: f32,
        changes: Vec<usize>,
        looks: &mut Looks,
    ) -> Cell {
        let dom = self.dom;
        let value = match slot {
            Slot::Known(value) => Some(value.clone()),
            Slot::Open(_) => self.values.of(sheet, place),
        };
        let kind = match &value {
            Some(Value::Number(_)) => Kind::Number,
            Some(Value::Bool(_) | Value::Error) => Kind::Bool,
            _ => Kind::Text,
        };
        let form = number(dom, cell, "s").unwrap_or(0.0) as usize;
        let (format, size) = looks.format(form);
        let text = value.map(|value| match value {
            Value::Number(number) => match *format {
                Format::General => {
                    let letters = (room / self.letter - FREE) * self.letters / size;
                    fitting(number, letters.max(1.0) as usize)
                }
                _ => format.show(number),
            },
            Value::Error => {
                let own = dom.child(cell, "v").map(|value| dom.text(value));
                own.unwrap_or_else(|| Value::Error.text())
            }
            value => value.text(),
        });
        // Text with several looks.
        let shared = dom.attr(cell, "t") == Some("s");
        let own = dom
            .child(cell, "v")
            .filter(|_| shared)
            .map(|at| dom.text(at));
        let own = own.and_then(|at| self.shared.get(at.trim().parse::<usize>().ok()?)?.1);
        let own = own.or_else(|| {
            dom.child(cell, "is")
                .filter(|&text| dom.child(text, "r").is_some())
        });
        let parts = own
            .map_or(Vec::new(), |text| dom.children(text))
            .into_iter();
        let parts = parts.filter(|&part| matches!(dom.name(part), "r" | "t"));
        let parts = parts.map(|part| {
            let own = if dom.is(part, "t") {
                Some(part)
            } else {
                dom.child(part, "t")
            };
            Text {
                text: own.map_or(String::new(), |text| unescape(&dom.text(text))),
                ..looks.text(part)
            }
        });
        let parts = parts.collect();
        Cell(place.0, looks.of(form, kind, changes), text, parts)
    }

    /// Of all columns, in points.
    fn widths(&self, sheet: Node, count: u32) -> Vec<f32> {
        let dom = self.dom;
        let format = dom.child(sheet, "sheetFormatPr");
        let usual = format.and_then(|format| {
            let own = number(dom, format, "defaultColWidth");
            own.or_else(|| Some(number(dom, format, "baseColWidth")? + 1.14))
        });
        let mut widths = vec![usual.unwrap_or(COLUMN) * self.letter; count as usize];
        let columns = dom.child(sheet, "cols");
        for column in columns.map_or(Vec::new(), |columns| dom.children(columns)) {
            let side = |name: &str| number(dom, column, name).map(|side| side as usize);
            let (Some(from), Some(to)) = (side("min"), side("max")) else {
                continue;
            };
            let width = if is_on(dom.attr(column, "hidden")) {
                0.0
            } else {
                number(dom, column, "width").or(usual).unwrap_or(COLUMN) * self.letter
            };
            let own = widths.iter_mut().take(to).skip(from.max(1) - 1);
            own.for_each(|own| *own = width);
        }
        widths
    }

    fn styled(&self, table: Node, looks: &mut Looks) -> Option<Styled> {
        let dom = self.dom;
        let info = dom.child(table, "tableStyleInfo")?;
        let is = |name: &str| is_on(dom.attr(info, name));
        Some(Styled {
            area: Area::parse(dom.attr(table, "ref")?)?,
            head: dom.attr(table, "headerRowCount") != Some("0"),
            last: number(dom, table, "totalsRowCount").is_some_and(|count| count > 0.0),
            sides: ["showFirstColumn", "showLastColumn"].map(is),
            stripes: is("showRowStripes"),
            looks: looks.table(dom.attr(info, "name")?),
        })
    }

    fn notes(&self, lists: &[Node]) -> Vec<(u32, u32, String)> {
        let dom = self.dom;
        let notes = lists.iter().flat_map(|&list| dom.find(list, &["comment"]));
        let notes = notes.filter_map(|note| {
            let place = corner(dom.attr(note, "ref")?)?;
            let text = unescape(&read_text(dom, dom.child(note, "text")?));
            Some((place.column?.at, place.row?.at, text.trim().to_string()))
        });
        notes.filter(|(_, _, text)| !text.is_empty()).collect()
    }

    /// Reads what lies on the cells of a sheet.
    fn lying(&self, root: Node, media: &Media, pictures: &mut Pictures, sheet: &mut Sheet) {
        let dom = self.dom;
        let heights: HashMap<u32, f32> = sheet
            .rows
            .iter()
            .filter_map(|line| Some((line.row, line.height?)))
            .collect();
        let width = |column: u32| {
            let own = sheet.widths.get(column as usize).copied();
            own.unwrap_or(COLUMN * self.letter)
        };
        let height = |row: u32| heights.get(&(row + 1)).copied().unwrap_or(sheet.usual);
        // Both count from 0 here.
        let corner = |anchor: Node, name: &str| {
            let corner = dom.child(anchor, name)?;
            let text = |name: &str| dom.child(corner, name).map(|node| dom.text(node));
            let count = |name: &str| text(name)?.trim().parse::<u32>().ok();
            let deep = |name: &str| emu(text(name).as_deref().map(str::trim)).unwrap_or(0.0);
            Some((count("col")?, deep("colOff"), count("row")?, deep("rowOff")))
        };
        let mut drawer = Drawer {
            package: self.package,
            dom,
            theme: self.theme,
            media,
            pictures,
            basis: Basis::default(),
            size: 11.0,
        };
        let mut things = Vec::new();
        for anchor in dom.children(root) {
            let from = corner(anchor, "from");
            let (column, x, row, y) = from.unwrap_or_default();
            let extent = dom.child(anchor, "ext");
            let extent = extent
                .map(|extent| ["cx", "cy"].map(|side| emu(dom.attr(extent, side)).unwrap_or(0.0)));
            let between = corner(anchor, "to").map(|(right, x1, bottom, y1)| {
                let across: f32 = (column..right).take(20_000).map(width).sum();
                let down: f32 = (row..bottom).take(200_000).map(height).sum();
                [across + x1 - x, down + y1 - y]
            });
            for shape in dom.children(anchor) {
                let Some(shape) = drawer.known(shape) else {
                    continue;
                };
                let own = drawer.place(shape).unwrap_or_default();
                let on_its_side = (45.0..135.0).contains(&(own.turn % 180.0));
                let size = extent
                    .or(between)
                    .filter(|_| !on_its_side || own.size[0] == 0.0);
                let place = Frame {
                    at: [x, y],
                    size: size.unwrap_or(own.size).map(|side| side.max(0.0)),
                    ..own
                };
                things.extend(drawer.thing(shape, place).map(|thing| Lying {
                    column: column + 1,
                    row: row + 1,
                    thing,
                }));
            }
        }
        sheet.things = things;
    }

    // Conditions

    fn rules(&self, raw: &Raw, looks: &Looks) -> Rules {
        let dom = self.dom;
        let name = raw.name.to_lowercase();
        let mut rules = Vec::new();
        for group in dom.children_named(raw.root, "conditionalFormatting") {
            let areas = dom.attr(group, "sqref").unwrap_or_default();
            let areas: Vec<Area> = areas.split_whitespace().filter_map(Area::parse).collect();
            let first = areas.first().map(|area| {
                let left = area.columns.map_or(1, |(left, _)| left);
                (left, area.all_rows().0)
            });
            for rule in dom.children_named(group, "cfRule") {
                let formulas = dom.children_named(rule, "formula").into_iter();
                let formulas: Vec<String> = formulas.map(|formula| dom.text(formula)).collect();
                let Some(test) = self.test(rule, &formulas, &areas, &name, looks) else {
                    continue;
                };
                let look = number(dom, rule, "dxfId").map(|look| look as usize);
                rules.push((
                    number(dom, rule, "priority").unwrap_or(0.0),
                    Rule {
                        areas: areas.clone(),
                        first: first.unwrap_or((1, 1)),
                        test,
                        look,
                    },
                ));
            }
        }
        rules.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        Rules(rules.into_iter().map(|(_, rule)| rule).collect())
    }

    fn test(
        &self,
        rule: Node,
        formulas: &[String],
        areas: &[Area],
        sheet: &str,
        looks: &Looks,
    ) -> Option<Test> {
        let dom = self.dom;
        let text = || dom.attr(rule, "text").map(str::to_lowercase);
        let formula = |at: usize| formulas.get(at).cloned();
        // The values of all cells that the rule is about.
        let all = || {
            let cells = self.values.sheets.get(sheet).into_iter().flatten();
            let cells = cells
                .filter(|((column, row), _)| areas.iter().any(|area| area.contains(*column, *row)));
            cells.filter_map(|(place, _)| self.values.of(sheet, *place))
        };
        let numbers = || {
            let mut numbers: Vec<f64> = all()
                .filter_map(|value| match value {
                    Value::Number(number) => Some(number),
                    _ => None,
                })
                .collect();
            numbers.sort_by(f64::total_cmp);
            numbers
        };
        // Where the colours of a scale stand.
        let places = |holder: Node| {
            let numbers = numbers();
            let (least, most) = (*numbers.first()?, *numbers.last()?);
            let places = dom.children_named(holder, "cfvo").into_iter().map(|place| {
                let value = dom
                    .attr(place, "val")
                    .and_then(|value| value.parse::<f64>().ok());
                let share = value.unwrap_or(0.0) / 100.0;
                match dom.attr(place, "type") {
                    Some("min" | "autoMin") => least,
                    Some("max" | "autoMax") => most,
                    Some("percent") => least + (most - least) * share,
                    Some("percentile") => {
                        numbers[((numbers.len() - 1) as f64 * share).round() as usize]
                    }
                    _ => value.unwrap_or(least),
                }
            });
            Some(places.collect::<Vec<f64>>())
        };
        let colors = |holder: Node| {
            let colors = dom.children_named(holder, "color").into_iter();
            colors
                .map(|color| looks.color(color))
                .collect::<Option<Vec<Color>>>()
        };
        Some(match dom.attr(rule, "type")? {
            "cellIs" => Test::Is(dom.attr(rule, "operator")?.into(), formula(0)?, formula(1)),
            "containsText" => Test::Has("contains", text()?, true),
            "notContainsText" => Test::Has("contains", text()?, false),
            "beginsWith" => Test::Has("begins", text()?, true),
            "endsWith" => Test::Has("ends", text()?, true),
            "containsBlanks" => Test::Empty(true),
            "notContainsBlanks" => Test::Empty(false),
            "containsErrors" => Test::Error(true),
            "notContainsErrors" => Test::Error(false),
            "expression" => Test::Formula(formula(0)?),
            kind @ ("duplicateValues" | "uniqueValues") => {
                let (mut once, mut twice) = (HashSet::new(), HashSet::new());
                for value in all() {
                    let text = value.text().to_lowercase();
                    if !once.insert(text.clone()) {
                        twice.insert(text);
                    }
                }
                if kind == "uniqueValues" {
                    once.retain(|text| !twice.contains(text));
                    twice = once;
                }
                Test::OneOf(twice)
            }
            "colorScale" => {
                let scale = dom.child(rule, "colorScale")?;
                Test::Scale(places(scale)?.into_iter().zip(colors(scale)?).collect())
            }
            "dataBar" => {
                let bar = dom.child(rule, "dataBar")?;
                let places = places(bar)?;
                let color = *colors(bar)?.first()?;
                Test::Bar(places.first()?.min(0.0), *places.last()?, color)
            }
            _ => return None,
        })
    }
}

/// When a cell gets another look.
enum Test {
    /// How Excel names the comparison, and what the cell is compared with.
    Is(String, String, Option<String>),
    /// `contains`, `begins` or `ends`, and whether that has to be so.
    Has(&'static str, String, bool),
    Empty(bool),
    Error(bool),
    Formula(String),
    OneOf(HashSet<String>),
    Scale(Vec<(f64, Color)>),
    /// Of a bar in the cell: where it begins, where it is full, and its colour.
    Bar(f64, f64, Color),
}

struct Rule {
    areas: Vec<Area>,
    /// The cell that the formulas are written for.
    first: (u32, u32),
    test: Test,
    look: Option<usize>,
}

/// The first ones count more.
struct Rules(Vec<Rule>);

impl Rules {
    fn changes(
        &self,
        reader: &Reader,
        sheet: &str,
        place: (u32, u32),
        slot: &Slot,
        looks: &mut Looks,
    ) -> Vec<usize> {
        let mut changes = Vec::new();
        let (column, row) = place;
        let mut known = None;
        for rule in &self.0 {
            if !rule.areas.iter().any(|area| area.contains(column, row)) {
                continue;
            }
            let value = known.get_or_insert_with(|| match slot {
                Slot::Known(value) => value.clone(),
                Slot::Open(_) => reader.values.of(sheet, place).unwrap_or(Value::Empty),
            });
            let shift = (
                i64::from(column) - i64::from(rule.first.0),
                i64::from(row) - i64::from(rule.first.1),
            );
            let result = |formula: &str| reader.values.work_out(sheet, place, formula, shift, 0);
            let text = || value.text().to_lowercase();
            let is = match &rule.test {
                Test::Is(sign, one, other) => {
                    let order = |formula: &str| value.compare(&result(formula)?);
                    let first = order(one);
                    let second = other.as_deref().and_then(order);
                    match &sign[..] {
                        "equal" => first.is_some_and(|order| order.is_eq()),
                        "notEqual" => first.is_some_and(|order| order.is_ne()),
                        "lessThan" => first.is_some_and(|order| order.is_lt()),
                        "lessThanOrEqual" => first.is_some_and(|order| order.is_le()),
                        "greaterThan" => first.is_some_and(|order| order.is_gt()),
                        "greaterThanOrEqual" => first.is_some_and(|order| order.is_ge()),
                        sign => {
                            let within = first
                                .zip(second)
                                .is_some_and(|(first, second)| first.is_ge() && second.is_le());
                            within == (sign == "between")
                        }
                    }
                }
                Test::Has(how, wanted, is) => {
                    let text = text();
                    let has = match *how {
                        "begins" => text.starts_with(wanted),
                        "ends" => text.ends_with(wanted),
                        _ => text.contains(wanted),
                    };
                    has == *is
                }
                Test::Empty(is) => text().trim().is_empty() == *is,
                Test::Error(is) => (*value == Value::Error) == *is,
                Test::Formula(formula) => {
                    let result = result(formula);
                    matches!(result, Some(Value::Bool(true)))
                        || matches!(result, Some(Value::Number(number)) if number != 0.0)
                }
                Test::OneOf(texts) => texts.contains(&text()),
                Test::Scale(stops) => {
                    if let Value::Number(number) = value {
                        changes.push(looks.painted(scaled(stops, *number).to_string()));
                    }
                    false
                }
                Test::Bar(from, to, color) => {
                    if let Value::Number(number) = value {
                        let share =
                            ((*number - from) / (to - from).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
                        // Bars that are nearly as long as others have the same look.
                        let share = (share * 50.0).round() * 2.0;
                        let color = color.tinted(0.3);
                        let bar = format!(
                            "linear-gradient(90deg, {color} {share}%, transparent {share}%)"
                        );
                        changes.push(looks.painted(bar));
                    }
                    false
                }
            };
            changes.extend(rule.look.filter(|_| is));
        }
        changes
    }
}

/// A number as Excel shows it if nothing is said about its format: with as many digits as the cell has room for.
fn fitting(number: f64, room: usize) -> String {
    /// More are never shown.
    const MOST: usize = 11;
    let whole = Format::General.show(number);
    let room = room.min(MOST);
    if whole.len() <= room {
        return whole;
    }
    let before = format!("{:.0}", number.trunc()).len();
    let rounded = |digits: usize| {
        let text = format!("{number:.digits$}");
        let text = if digits > 0 {
            text.trim_end_matches('0').trim_end_matches('.')
        } else {
            &text
        };
        text.to_string()
    };
    if before <= room {
        let text = rounded(room.saturating_sub(before + 1));
        if text.contains(|char: char| matches!(char, '1'..='9')) && text.len() <= room {
            return text;
        }
    }
    // `1.2346E+11`
    let digits = room.saturating_sub(6 + usize::from(number < 0.0));
    let text = format!("{number:.digits$E}");
    let (digits, power) = text.split_once('E').unwrap_or((&text, "0"));
    let digits = if digits.contains('.') {
        digits.trim_end_matches('0').trim_end_matches('.')
    } else {
        digits
    };
    let (sign, power) = power
        .strip_prefix('-')
        .map_or(('+', power), |power| ('-', power));
    let text = format!("{digits}E{sign}{power:0>2}");
    if text.len() <= room { text } else { whole }
}

/// The colour of a number between those of a scale.
fn scaled(stops: &[(f64, Color)], number: f64) -> Color {
    let above = stops.iter().position(|(at, _)| *at >= number);
    match above {
        Some(0) => stops[0].1,
        Some(above) => {
            let ((from, low), (to, high)) = (stops[above - 1], stops[above]);
            let share = (number - from) / (to - from).max(f64::MIN_POSITIVE);
            // Few steps, because each of them is a look of its own.
            low.mixed(high, ((share * 24.0).round() / 24.0) as f32)
        }
        None => stops.last().map_or(Color::WHITE, |(_, color)| *color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{file, relations};

    /// Formats that the cells use by their numbers, from 0: none, a head, a date, a text of several lines.
    const STYLES: &str = r#"<styleSheet>
        <numFmts count="1"><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/></numFmts>
        <fonts><font><sz val="11"/><name val="Calibri"/></font>
            <font><b/><sz val="13"/><color theme="0"/><name val="Times New Roman"/></font></fonts>
        <fills><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>
            <fill><patternFill patternType="solid"><fgColor rgb="FF2F75B5"/></patternFill></fill></fills>
        <borders><border/><border><left style="thin"/><right style="thin"/><top style="thin"/>
            <bottom style="medium"><color rgb="FF2F75B5"/></bottom></border></borders>
        <cellXfs><xf/>
            <xf fontId="1" fillId="2" borderId="1"><alignment horizontal="center" vertical="center"/></xf>
            <xf numFmtId="164"/>
            <xf><alignment vertical="top" wrapText="1"/></xf></cellXfs>
        <dxfs><dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf></dxfs>
        </styleSheet>"#;

    /// A file with sheets, of which each has a name, what its entry in the list says besides that, and its content.
    fn workbook(sheets: &[(&str, &str, &str)], more: &[(&str, &str)]) -> Vec<u8> {
        let ids: Vec<String> = (1..=sheets.len()).map(|at| format!("s{at}")).collect();
        let entries = sheets
            .iter()
            .zip(&ids)
            .map(|((name, more, _), id)| format!(r#"<sheet name="{name}" r:id="{id}" {more}/>"#));
        let entries: String = entries.collect();
        let main = format!(r#"<workbook xmlns:r="r"><sheets>{entries}</sheets></workbook>"#);
        let targets: Vec<String> = ids
            .iter()
            .map(|id| format!("worksheets/{id}.xml"))
            .collect();
        let links = ids
            .iter()
            .zip(&targets)
            .map(|(id, target)| (&id[..], "worksheet", &target[..]));
        let links: Vec<_> = [("r1", "styles", "styles.xml")]
            .into_iter()
            .chain(links)
            .collect();
        let mut parts = vec![
            (
                "_rels/.rels".to_string(),
                relations(&[("r1", "officeDocument", "xl/workbook.xml")]),
            ),
            ("xl/workbook.xml".into(), main),
            ("xl/_rels/workbook.xml.rels".into(), relations(&links)),
            ("xl/styles.xml".into(), STYLES.into()),
        ];
        for ((_, _, content), target) in sheets.iter().zip(&targets) {
            let sheet = format!(r#"<worksheet xmlns:r="r">{content}</worksheet>"#);
            parts.push((format!("xl/{target}"), sheet));
        }
        parts.extend(
            more.iter()
                .map(|(name, text)| (name.to_string(), text.to_string())),
        );
        file(
            &parts
                .iter()
                .map(|(name, text)| (&name[..], &text[..]))
                .collect::<Vec<_>>(),
        )
    }

    fn one(content: &str) -> Book {
        sheets(&workbook(&[("Kết quả", "", content)], &[])).unwrap()
    }

    fn text(book: &Book, column: u32, row: u32) -> Option<&str> {
        cell(book, column, row).2.as_deref()
    }

    fn cell(book: &Book, column: u32, row: u32) -> &Cell {
        let line = book.sheets[0]
            .rows
            .iter()
            .find(|line| line.row == row)
            .unwrap();
        line.cells.iter().find(|cell| cell.0 == column).unwrap()
    }

    fn look(book: &Book, column: u32, row: u32) -> &Look {
        &book.looks[cell(book, column, row).1]
    }

    #[test]
    fn a_sheet_looks_as_its_file_says() {
        let book = one(r#"<sheetPr><tabColor rgb="FF70AD47"/></sheetPr>
            <sheetViews><sheetView showGridLines="0"><pane xSplit="1" ySplit="2" state="frozen"/></sheetView></sheetViews>
            <sheetFormatPr defaultRowHeight="16.5"/>
            <cols><col min="1" max="1" width="20"/><col min="2" max="2" hidden="1"/></cols>
            <sheetData>
            <row r="1" ht="30"><c r="A1" s="1" t="inlineStr"><is><t>Mã</t></is></c><c r="B1" s="1"/></row>
            <row r="2" hidden="1"><c r="A2" t="inlineStr"><is><t>ẩn</t></is></c></row>
            <row r="4"><c r="A4" s="2"><v>46000</v></c><c r="C4" s="3" t="str"><v>dòng 1&#10;dòng 2</v></c>
                <c r="D4" t="b"><v>1</v></c>
                <c r="E4" t="inlineStr"><is><r><t>TC-01 </t></r><r><rPr><b/><color rgb="FFC00000"/></rPr><t>lỗi</t></r></is></c></row>
            </sheetData><mergeCells><mergeCell ref="A1:B1"/></mergeCells>"#);
        let sheet = &book.sheets[0];
        assert_eq!(
            (&sheet.name[..], sheet.hidden, sheet.ruled),
            ("Kết quả", false, false)
        );
        assert_eq!(
            (sheet.color.as_deref(), sheet.frozen),
            (Some("#70AD47"), [1, 2])
        );
        // Letters of 11 points are 5.25 points wide.
        assert_eq!(sheet.widths[..2], [105.0, 0.0]);
        assert_eq!(
            (sheet.usual, sheet.joined.as_slice()),
            (16.5, &[[1, 1, 2, 1]][..])
        );
        let heights: Vec<_> = sheet
            .rows
            .iter()
            .map(|line| (line.row, line.height))
            .collect();
        assert_eq!(heights, [(1, Some(30.0)), (2, Some(0.0)), (4, None)]);
        let head = look(&book, 1, 1);
        assert_eq!(
            (head.fill.as_deref(), head.color.as_deref()),
            (Some("#2F75B5"), Some("#FFFFFF"))
        );
        assert_eq!(
            (head.bold, head.size, head.font.as_deref()),
            (true, 13.0, Some("Times New Roman"))
        );
        assert_eq!((head.align, head.stands), ("center", "middle"));
        assert_eq!(head.lines[0].as_deref(), Some("1px solid #000000"));
        assert_eq!(head.lines[2].as_deref(), Some("2px solid #2F75B5"));
        assert_eq!(text(&book, 1, 4), Some("09/12/2025"));
        assert_eq!(
            (look(&book, 1, 4).align, look(&book, 1, 4).number),
            ("right", true)
        );
        assert_eq!(text(&book, 3, 4), Some("dòng 1\ndòng 2"));
        assert_eq!(
            (look(&book, 3, 4).wraps, look(&book, 3, 4).stands),
            (true, "top")
        );
        assert_eq!(
            (text(&book, 4, 4), look(&book, 4, 4).align),
            (Some("TRUE"), "center")
        );
        let Cell(_, _, whole, parts) = cell(&book, 5, 4);
        assert_eq!(whole.as_deref(), Some("TC-01 lỗi"));
        let parts: Vec<_> = parts
            .iter()
            .map(|part| (&part.text[..], part.bold, part.color.as_deref()))
            .collect();
        assert_eq!(
            parts,
            [("TC-01 ", false, None), ("lỗi", true, Some("#C00000"))]
        );
    }

    #[test]
    fn formulas_without_a_result_are_worked_out() {
        let book = one(
            r#"<sheetData><row r="1"><c r="A1"><v>2</v></c><c r="B1"><v>3</v></c></row>
            <row r="2"><c r="A2"><f>SUM(A1:B1)*10</f></c><c r="B2"><f>A1</f><v>7</v></c><c r="C2"><f>WEBSERVICE("x")</f></c></row></sheetData>"#,
        );
        assert_eq!(text(&book, 1, 2), Some("50"));
        // The file knows better.
        assert_eq!(text(&book, 2, 2), Some("7"));
        assert_eq!(text(&book, 3, 2), None);
    }

    #[test]
    fn conditions_change_the_look_of_cells() {
        let book = one(
            r#"<sheetData><row r="1"><c r="A1" t="str"><v>Fail</v></c><c r="B1"><v>1</v></c></row>
            <row r="2"><c r="A2" t="str"><v>Pass</v></c><c r="B2"><v>5</v></c></row>
            <row r="3"><c r="B3"><v>9</v></c></row></sheetData>
            <conditionalFormatting sqref="A1:A9"><cfRule type="cellIs" operator="equal" priority="1" dxfId="0"><formula>"fail"</formula></cfRule></conditionalFormatting>
            <conditionalFormatting sqref="B1:B9"><cfRule type="colorScale" priority="2"><colorScale><cfvo type="min"/><cfvo type="max"/>
                <color rgb="FFFFFFFF"/><color rgb="FF000000"/></colorScale></cfRule></conditionalFormatting>"#,
        );
        let red = look(&book, 1, 1);
        assert_eq!(
            (red.fill.as_deref(), red.color.as_deref()),
            (Some("#FFC7CE"), Some("#9C0006"))
        );
        assert_eq!(look(&book, 1, 2).fill, None);
        let fills = [1, 2, 3].map(|row| look(&book, 2, row).fill.as_deref());
        assert_eq!(fills, [Some("#FFFFFF"), Some("#808080"), Some("#000000")]);
    }

    #[test]
    fn tables_have_stripes_and_notes_stay_at_their_cells() {
        let content = r#"<sheetData><row r="1"><c r="A1" t="str"><v>Tên</v></c></row><row r="2"><c r="A2" t="str"><v>An</v></c></row>
            <row r="3"><c r="A3" t="str"><v>Bình</v></c></row></sheetData>"#;
        let book = sheets(&workbook(
            &[("A", "", content), ("B", r#"state="hidden""#, "")],
            &[
                (
                    "xl/worksheets/_rels/s1.xml.rels",
                    &relations(&[("r1", "table", "../tables/t1.xml"), ("r2", "comments", "../c1.xml")]),
                ),
                (
                    "xl/tables/t1.xml",
                    r#"<table ref="A1:A3"><tableStyleInfo name="TableStyleMedium2" showRowStripes="1"/></table>"#,
                ),
                (
                    "xl/c1.xml",
                    r#"<comments><commentList><comment ref="A3"><text><r><t>Hỏi lại khách</t></r></text></comment></commentList></comments>"#,
                ),
            ],
        ))
        .unwrap();
        assert!(!book.sheets[0].hidden && book.sheets[1].hidden);
        assert_eq!(book.sheets[0].notes, [(1, 3, "Hỏi lại khách".to_string())]);
        let head = look(&book, 1, 1);
        assert!(head.bold && head.color.as_deref() == Some("#FFFFFF"));
        let fills: HashSet<_> = [1, 2].map(|row| look(&book, 1, row).fill.clone()).into();
        assert_eq!(fills.len(), 2);
    }

    #[test]
    fn pictures_and_shapes_lie_where_the_file_says() {
        let anchor = |from: [u32; 2], more: &str| {
            let [column, row] = from;
            format!(
                r#"<xdr:oneCellAnchor><xdr:from><xdr:col>{column}</xdr:col><xdr:colOff>12700</xdr:colOff><xdr:row>{row}</xdr:row><xdr:rowOff>25400</xdr:rowOff></xdr:from><xdr:ext cx="1270000" cy="635000"/>{more}</xdr:oneCellAnchor>"#
            )
        };
        let picture = |id: &str| {
            format!(
                r#"<xdr:pic><xdr:blipFill><a:blip r:embed="{id}"/></xdr:blipFill><xdr:spPr/></xdr:pic>"#
            )
        };
        let shape = r#"<xdr:sp><xdr:spPr><a:prstGeom prst="ellipse"/></xdr:spPr><xdr:txBody><a:p><a:r><a:t>Chú ý</a:t></a:r></a:p></xdr:txBody></xdr:sp>"#;
        let drawing = [
            anchor([1, 3], &picture("p1")),
            anchor([2, 5], shape),
            anchor([0, 0], &picture("p2")),
        ];
        let drawing = format!(r#"<xdr:wsDr xmlns:r="r">{}</xdr:wsDr>"#, drawing.concat());
        let book = sheets(&workbook(
            &[("A", "", "<sheetData/>")],
            &[
                (
                    "xl/worksheets/_rels/s1.xml.rels",
                    &relations(&[("r1", "drawing", "../drawings/d1.xml")]),
                ),
                ("xl/drawings/d1.xml", &drawing),
                (
                    "xl/drawings/_rels/d1.xml.rels",
                    &relations(&[
                        ("p1", "image", "../media/i1.png"),
                        ("p2", "image", "../media/i2.emf"),
                    ]),
                ),
                ("xl/media/i1.png", "a picture"),
                ("xl/media/i2.emf", "one that browsers do not know"),
            ],
        ))
        .unwrap();
        let [picture, shape, unknown] = &book.sheets[0].things[..] else {
            panic!("{:?}", book.sheets[0].things);
        };
        let Thing {
            x,
            y,
            width,
            height,
            ..
        } = picture.thing;
        assert_eq!(
            (picture.column, picture.row, [x, y, width, height]),
            (2, 4, [1.0, 2.0, 100.0, 50.0])
        );
        assert_eq!(
            book.pictures[picture.thing.picture.as_ref().unwrap()],
            b"a picture"
        );
        assert_eq!((shape.column, shape.row), (3, 6));
        assert!(shape.thing.path.is_some() && shape.thing.blocks.len() == 1);
        assert!(unknown.thing.picture.is_none() && unknown.thing.unseen.is_some());
    }

    #[test]
    fn sheets_without_looks_are_as_wide_as_their_texts() {
        let row = |row: u32, cells: &[(&str, bool)]| PlainRow {
            row,
            column: 2,
            cells: cells
                .iter()
                .map(|(text, number)| (text.to_string(), *number))
                .collect(),
        };
        let long = "x".repeat(400);
        let book = plain(vec![Plain {
            name: "data".into(),
            rows: vec![
                row(1, &[("Mã", false), ("Mô tả", false)]),
                row(3, &[("12", true), (&long, false)]),
            ],
        }]);
        let sheet = &book.sheets[0];
        assert_eq!(sheet.widths.len(), 3);
        assert!(sheet.widths[1] < 60.0 && sheet.widths[2] == 260.0);
        assert_eq!((sheet.rows[1].row, sheet.rows[1].cells[0].0), (3, 2));
        let looks = [0, 1].map(|at| &book.looks[sheet.rows[1].cells[at].1]);
        assert!(looks[0].number && !looks[1].number && looks[1].wraps);
    }

    #[test]
    fn numbers_have_as_many_digits_as_their_cells_have_room_for() {
        assert_eq!(fitting(12.5, 8), "12.5");
        assert_eq!(fitting(1.0 / 3.0, 20), "0.333333333");
        assert_eq!(fitting(1.0 / 3.0, 6), "0.3333");
        assert_eq!(fitting(123_456_789_012.0, 20), "1.23457E+11");
        // It cannot be shorter, and whoever shows it puts signs there instead.
        assert_eq!(fitting(1234.0, 2), "1234");
    }
}
