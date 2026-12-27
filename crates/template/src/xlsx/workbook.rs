//! An open Excel file, reduced to its simplest form.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    clean,
    formula::{Area, column_name, corner},
    styles::Styles,
    text::{escape, read_text},
};
use crate::{
    fonts,
    model::{Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

pub struct Workbook {
    pub package: Package,
    /// Path of the main part.
    pub main: String,
    pub root: Node,
    pub sheets: Vec<Sheet>,
    pub styles: Styles,
    /// Things about the file the user should know.
    pub warnings: Vec<String>,
}

#[derive(Clone)]
pub struct Sheet {
    pub name: String,
    pub part: String,
    /// The element in the list of sheets.
    pub entry: Node,
    pub root: Node,
    pub hidden: bool,
}

impl Workbook {
    pub fn open(data: &[u8]) -> Result<Self> {
        let mut package = Package::open(data)?;
        let main = package.main_part()?;
        let root = main_element(&mut package, &main)?;
        let mut cleaner = clean::Cleaner::new(&mut package, &main, root)?;
        let list = cleaner.dom().child(root, "sheets");
        let mut sheets = Vec::new();
        for entry in list.map_or(Vec::new(), |list| cleaner.dom().children(list)) {
            let dom = cleaner.dom();
            let name = dom.attr(entry, "name").unwrap_or_default().to_string();
            let hidden = dom
                .attr(entry, "state")
                .is_some_and(|state| state != "visible");
            let id = dom.attr(entry, "id").unwrap_or_default().to_string();
            let Some(part) = cleaner.sheet_part(&id) else {
                continue;
            };
            let root = cleaner.sheet(&part)?;
            sheets.push(Sheet {
                name,
                part,
                entry,
                root,
                hidden,
            });
        }
        if sheets.is_empty() {
            return Err(TemplateError::new("File Excel không có trang tính nào."));
        }
        let mut warnings = cleaner.finish()?;
        let date1904 = package
            .dom
            .child(root, "workbookPr")
            .and_then(|properties| package.dom.attr(properties, "date1904"))
            .is_some_and(|value| value == "1" || value == "true");
        let styles = Styles::load(&mut package, &main, date1904)?;
        let mut workbook = Self {
            package,
            main,
            root,
            sheets,
            styles,
            warnings: Vec::new(),
        };
        warnings.extend(workbook.old_fonts());
        workbook.warnings = warnings;
        Ok(workbook)
    }

    /// What a cell shows.
    pub fn show(&self, cell: Node) -> String {
        let dom = &self.package.dom;
        if let Some(text) = dom.child(cell, "is") {
            return read_text(dom, text);
        }
        let value = dom.child(cell, "v").map(|value| dom.text(value));
        let value = value.unwrap_or_default();
        match dom.attr(cell, "t") {
            Some("b") => if value == "1" { "TRUE" } else { "FALSE" }.into(),
            Some("e" | "str" | "d") => value,
            _ => match value.parse() {
                Ok(number) => self.styles.of(dom, cell).format.show(number),
                Err(_) => value,
            },
        }
    }

    /// A cell by its place, created if the file does not have it yet.
    pub fn cell_at(&mut self, sheet: Node, column: u32, row: u32) -> Node {
        let dom = &mut self.package.dom;
        let data = dom.child(sheet, "sheetData").unwrap_or_else(|| {
            let data = dom.create(sheet, "sheetData");
            dom.append(sheet, data);
            data
        });
        let line = find_or_insert(dom, data, "row", row, row_number, |dom, line| {
            dom.set_attr(line, "r", row.to_string());
        });
        let line_style = dom
            .attr(line, "s")
            .filter(|_| dom.attr(line, "customFormat").is_some_and(|on| on != "0"))
            .map(String::from);
        let style = line_style.or_else(|| column_style(dom, sheet, column));
        find_or_insert(dom, line, "c", column, column_of, |dom, cell| {
            dom.set_attr(cell, "r", format!("{}{row}", column_name(column)));
            if let Some(style) = style {
                dom.set_attr(cell, "s", style);
            }
        })
    }

    /// Fonts from before Unicode, as far as cells with text use them.
    fn old_fonts(&self) -> Option<String> {
        let dom = &self.package.dom;
        let mut names = BTreeSet::new();
        for sheet in &self.sheets {
            for Placed { cell, .. } in all_cells(dom, sheet.root) {
                if dom.child(cell, "is").is_none() {
                    continue;
                }
                names.extend(self.styles.old_font(dom, cell));
            }
        }
        fonts::warning(names)
    }

    pub fn save(mut self) -> Result<Vec<u8>> {
        for sheet in self.sheets.clone() {
            self.match_table_headings(&sheet)?;
            let dom = &mut self.package.dom;
            for Placed { cell, .. } in all_cells(dom, sheet.root) {
                if dom.child(cell, "f").is_some() {
                    // Old results are wrong as soon as a row moves. Excel computes them again.
                    if let Some(value) = dom.child(cell, "v") {
                        dom.detach(value);
                    }
                    dom.remove_attr(cell, "t");
                } else if let Some(text) = dom.child(cell, "is") {
                    for piece in dom.find(text, &["t"]) {
                        let content = dom.text(piece);
                        if content.contains("_x") {
                            dom.set_text(piece, &escape(&content));
                        }
                    }
                }
            }
        }
        self.compute_on_open();
        self.select_first_sheet();
        self.package.prune();
        Ok(self.package.save())
    }

    fn compute_on_open(&mut self) {
        let dom = &mut self.package.dom;
        let settings = dom.child(self.root, "calcPr").unwrap_or_else(|| {
            let settings = dom.create(self.root, "calcPr");
            let before = [
                "definedNames",
                "externalReferences",
                "functionGroups",
                "sheets",
            ]
            .into_iter()
            .find_map(|name| dom.child(self.root, name))
            .expect("every workbook has sheets");
            dom.insert_after(settings, before);
            settings
        });
        dom.set_attr(settings, "fullCalcOnLoad", "1");
    }

    /// The file opens at its first visible sheet. Excel does not accept files without one.
    fn select_first_sheet(&mut self) {
        let dom = &mut self.package.dom;
        let index = self.sheets.iter().position(|sheet| !sheet.hidden);
        let index = index.unwrap_or_default();
        let Sheet { entry, root, .. } = self.sheets[index];
        dom.remove_attr(entry, "state");
        for view in dom.find(self.root, &["workbookView"]) {
            dom.set_attr(view, "activeTab", index.to_string());
        }
        for view in dom.find(root, &["sheetView"]) {
            dom.set_attr(view, "tabSelected", "1");
        }
    }

    /// Excel reports a broken file when the headings of a table differ from the names of its columns.
    fn match_table_headings(&mut self, sheet: &Sheet) -> Result<()> {
        for (_, table) in self.package.related_roots(&sheet.part, "table")? {
            let dom = &self.package.dom;
            let area = dom.attr(table, "ref").and_then(Area::parse);
            let (
                Some(Area {
                    columns: Some((first, _)),
                    rows: Some((top, _)),
                }),
                Some(columns),
            ) = (area, dom.child(table, "tableColumns"))
            else {
                continue;
            };
            if dom.attr(table, "headerRowCount") == Some("0") {
                continue;
            }
            let headings: BTreeMap<u32, Node> = rows(dom, sheet.root)
                .into_iter()
                .find(|&(row, _)| row == top)
                .map(|(_, row)| cells(dom, row).into_iter().collect())
                .unwrap_or_default();
            for (column, index) in dom.children(columns).into_iter().zip(first..) {
                let Some(&cell) = headings.get(&index) else {
                    continue;
                };
                let text = self.show(cell).replace('\n', "_x000a_");
                let dom = &mut self.package.dom;
                if !text.is_empty() && dom.attr(column, "name") != Some(&text) {
                    dom.set_attr(column, "name", text);
                }
            }
        }
        Ok(())
    }
}

/// Checks that this is an Excel file that can be handled, and returns its main element.
pub fn main_element(package: &mut Package, main: &str) -> Result<Node> {
    if main.ends_with(".bin") {
        return Err(TemplateError::new(
            "File ở dạng nhị phân (.xlsb). Hãy mở bằng Excel và lưu lại dạng \"Excel Workbook (.xlsx)\".",
        ));
    }
    let root = package.root(main)?;
    let dom = &package.dom;
    if dom.name(root) != "workbook" {
        return Err(TemplateError::new("Đây không phải file Excel."));
    }
    let strict =
        |(_, value): &(Box<str>, String)| value.contains("purl.oclc.org/ooxml/spreadsheetml");
    if dom.attributes(root).iter().any(strict) {
        return Err(TemplateError::new(
            "File được lưu ở dạng \"Strict Open XML\". Hãy mở bằng Excel và lưu lại dạng \"Excel Workbook (.xlsx)\".",
        ));
    }
    Ok(root)
}

/// The rows that exist in the file, with their numbers.
pub fn rows(dom: &Dom, sheet: Node) -> Vec<(u32, Node)> {
    let data = dom.child(sheet, "sheetData");
    let rows = data.map_or(Vec::new(), |data| dom.children_named(data, "row"));
    rows.into_iter()
        .filter_map(|row| Some((row_number(dom, row)?, row)))
        .collect()
}

/// The cells of a row that exist in the file, with their column numbers.
pub fn cells(dom: &Dom, row: Node) -> Vec<(u32, Node)> {
    dom.children_named(row, "c")
        .into_iter()
        .filter_map(|cell| Some((column_of(dom, cell)?, cell)))
        .collect()
}

/// A cell that exists in the file, and its place.
#[derive(Clone, Copy)]
pub struct Placed {
    pub column: u32,
    pub row: u32,
    pub cell: Node,
}

/// All cells of a sheet that exist in the file. Collected, so the sheet can be changed while going through them.
pub fn all_cells(dom: &Dom, sheet: Node) -> Vec<Placed> {
    let mut out = Vec::new();
    for (row, line) in rows(dom, sheet) {
        out.extend(
            cells(dom, line)
                .into_iter()
                .map(|(column, cell)| Placed { column, row, cell }),
        );
    }
    out
}

fn row_number(dom: &Dom, row: Node) -> Option<u32> {
    dom.attr(row, "r")?.parse().ok()
}

fn column_of(dom: &Dom, cell: Node) -> Option<u32> {
    Some(corner(dom.attr(cell, "r")?)?.column?.at)
}

fn find_or_insert(
    dom: &mut Dom,
    parent: Node,
    name: &str,
    number: u32,
    number_of: fn(&Dom, Node) -> Option<u32>,
    init: impl FnOnce(&mut Dom, Node),
) -> Node {
    let mut before = None;
    for element in dom.children_named(parent, name) {
        match number_of(dom, element).unwrap_or_default().cmp(&number) {
            std::cmp::Ordering::Less => before = Some(element),
            std::cmp::Ordering::Equal => return element,
            std::cmp::Ordering::Greater => break,
        }
    }
    let element = dom.create(parent, name);
    init(dom, element);
    match before {
        Some(before) => dom.insert_after(element, before),
        None => dom.prepend(parent, element),
    }
    element
}

fn column_style(dom: &Dom, sheet: Node, column: u32) -> Option<String> {
    let settings = column_settings(dom, sheet, column)?;
    dom.attr(settings, "style").map(Into::into)
}

/// The element with the width and look of a column.
fn column_settings(dom: &Dom, sheet: Node, column: u32) -> Option<Node> {
    let columns = dom.child(sheet, "cols")?;
    let number = |element, name| dom.attr(element, name)?.parse::<u32>().ok();
    dom.children(columns).into_iter().find(|&element| {
        number(element, "min").is_some_and(|min| min <= column)
            && number(element, "max").is_some_and(|max| column <= max)
    })
}

/// Width of a column, in characters.
pub fn column_width(dom: &Dom, sheet: Node, column: u32) -> f64 {
    let number = |element, name: &str| dom.attr(element, name)?.parse::<f64>().ok();
    column_settings(dom, sheet, column)
        .and_then(|settings| number(settings, "width"))
        .or_else(|| number(dom.child(sheet, "sheetFormatPr")?, "defaultColWidth"))
        .unwrap_or(9.0)
}
