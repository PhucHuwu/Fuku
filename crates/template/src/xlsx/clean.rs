//! Reduces an Excel file to its simplest form. Real files carry shared texts and formulas, comments, filters and old
//! results, which are hard to move along with rows or leak old content into the template.

use std::collections::{BTreeMap, HashMap};

use regex::Regex;

use super::{
    formula::{Area, column_name, copy_to},
    text::{clear, unescape},
    workbook::{Placed, all_cells, cells, rows},
};
use crate::{
    model::{Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        drawing::forget_descriptions,
        package::{Package, Relationship},
    },
};

const WORKBOOK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";

pub struct Cleaner<'p> {
    package: &'p mut Package,
    main: &'p str,
    root: Node,
    relationships: Vec<Relationship>,
    /// Content of the texts that cells share.
    texts: Vec<Vec<Node>>,
    comments: bool,
    controls: bool,
    macros: bool,
    /// A formula without a result: the file was not saved by Excel.
    no_results: bool,
}

impl<'p> Cleaner<'p> {
    /// Cleans what the whole file shares.
    pub fn new(package: &'p mut Package, main: &'p str, root: Node) -> Result<Self> {
        let relationships = package.relationships(main);
        for rel in &relationships {
            match rel.kind.as_str() {
                "pivotCacheDefinition" | "connections" => {
                    return Err(TemplateError::new(
                        "File có bảng Pivot hoặc kết nối tới dữ liệu ngoài nên chưa dùng làm mẫu được. Hãy sao chép phần đó rồi dán lại dạng giá trị (Paste Values), xoá bảng Pivot hoặc kết nối cũ và lưu lại.",
                    ));
                }
                "calcChain"
                | "customXml"
                | "revisionHeaders"
                | "usernames"
                | "person"
                | "volatileDependencies" => package.forget(rel),
                _ => {}
            }
        }
        package.forget_properties()?;
        let macros = package.make_plain(main, WORKBOOK);
        let texts = shared_texts(package, main)?;
        let dom = &mut package.dom;
        // Among them the folder where the file was saved last, and the name of the person who reserved it.
        drop_children(
            dom,
            root,
            &[
                "AlternateContent",
                "revisionPtr",
                "fileSharing",
                "customWorkbookViews",
                "webPublishing",
                "webPublishObjects",
                "fileRecoveryPr",
                "smartTagPr",
                "smartTagTypes",
                "oleSize",
            ],
        );
        if let Some(properties) = dom.child(root, "workbookPr") {
            dom.remove_attr(properties, "codeName");
        }
        for view in dom.find(root, &["workbookView"]) {
            dom.remove_attr(view, "activeTab");
            dom.remove_attr(view, "firstSheet");
        }
        Ok(Self {
            package,
            main,
            root,
            relationships,
            texts,
            comments: false,
            controls: false,
            macros,
            no_results: false,
        })
    }

    pub fn dom(&self) -> &Dom {
        &self.package.dom
    }

    pub fn sheet_part(&self, id: &str) -> Option<String> {
        let rel = self.relationships.iter().find(|rel| rel.id == id)?;
        self.package.has(&rel.target).then(|| rel.target.clone())
    }

    /// Cleans one sheet and returns its root element.
    pub fn sheet(&mut self, part: &str) -> Result<Node> {
        let root = self.package.root(part)?;
        let objects = self.dom().has(root, &["oleObjects", "controls"]);
        self.controls |= objects;
        for rel in self.package.relationships(part) {
            match rel.kind.as_str() {
                "comments" | "threadedComment" => {
                    self.comments = true;
                    self.package.forget(&rel);
                }
                "table" => {
                    let table = self.package.root(&rel.target)?;
                    self.table(table, root)?;
                }
                "drawing" => self.drawing(&rel.target)?,
                "slicer" | "timeline" => {
                    return Err(TemplateError::new(
                        "File có nút lọc Slicer hoặc Timeline nên chưa dùng làm mẫu được. Hãy xoá các nút đó rồi lưu lại.",
                    ));
                }
                _ => {}
            }
        }
        let dom = &mut self.package.dom;
        drop_ids(dom, root);
        // The old drawing holds comments and buttons.
        drop_children(
            dom,
            root,
            &[
                "dimension",
                "customSheetViews",
                "scenarios",
                "sortState",
                "dataConsolidate",
                "customProperties",
                "cellWatches",
                "smartTags",
                "legacyDrawing",
                "oleObjects",
                "controls",
                "AlternateContent",
                "webPublishItems",
            ],
        );
        if let Some(properties) = dom.child(root, "sheetPr") {
            dom.remove_attr(properties, "codeName");
            dom.remove_attr(properties, "filterMode");
        }
        if let Some(setup) = dom.child(root, "pageSetup") {
            // Settings of one printer.
            if let Some(link) = dom.link_name(setup) {
                dom.remove_attr(setup, &link);
            }
        }
        for view in dom.find(root, &["sheetView"]) {
            reset_view(dom, view);
        }
        number_cells(dom, root);
        self.values(root);
        let dom = &mut self.package.dom;
        unshare_formulas(dom, root);
        clear_covered(dom, root, &merged(dom, root));
        for filter in dom.children_named(root, "autoFilter") {
            show_all(dom, filter, root);
        }
        for link in dom.find(root, &["hyperlink"]) {
            // The text the cell had when the link was made.
            dom.remove_attr(link, "display");
        }
        Ok(root)
    }

    fn values(&mut self, sheet: Node) {
        let dom = &mut self.package.dom;
        for Placed { cell, .. } in all_cells(dom, sheet) {
            let value = dom.child(cell, "v").map(|value| dom.text(value));
            if let Some(text) = dom.child(cell, "is") {
                clean_text(dom, text);
            }
            if dom.child(cell, "f").is_some() {
                self.no_results |= value.is_none();
                continue;
            }
            let kind = dom.attr(cell, "t").unwrap_or_default().to_string();
            let content = match kind.as_str() {
                "s" => {
                    let index = value.and_then(|value| value.trim().parse::<usize>().ok());
                    let shared = index.and_then(|index| self.texts.get(index));
                    let shared = shared.map_or(Vec::new(), Clone::clone);
                    shared.into_iter().map(|node| dom.copy(node)).collect()
                }
                "str" | "d" => {
                    let content = dom.create(cell, "t");
                    dom.set_text(content, &unescape(&value.unwrap_or_default()));
                    vec![content]
                }
                _ => continue,
            };
            clear(dom, cell);
            if content.iter().all(|&node| dom.text(node).is_empty()) {
                continue;
            }
            let text = dom.create(cell, "is");
            dom.append(cell, text);
            for node in content {
                dom.append(text, node);
            }
            dom.set_attr(cell, "t", "inlineStr");
        }
    }

    fn table(&mut self, table: Node, sheet: Node) -> Result<()> {
        let dom = &mut self.package.dom;
        if dom.attr(table, "tableType") == Some("queryTable") {
            return Err(TemplateError::new(
                "File có bảng lấy dữ liệu từ nguồn ngoài nên chưa dùng làm mẫu được. Hãy chuyển bảng đó thành vùng ô thường (Convert to Range) và lưu lại.",
            ));
        }
        drop_children(dom, table, &["sortState"]);
        drop_ids(dom, table);
        for filter in dom.children_named(table, "autoFilter") {
            show_all(dom, filter, sheet);
        }
        Ok(())
    }

    fn drawing(&mut self, part: &str) -> Result<()> {
        if !self.package.has(part) {
            return Ok(());
        }
        let root = self.package.root(part)?;
        let dom = &mut self.package.dom;
        for alternate in dom.find(root, &["AlternateContent"]) {
            if dom.child(alternate, "Choice").is_some() {
                drop_children(dom, alternate, &["Fallback"]);
            }
            // Buttons and checkboxes. Their other half was in the old drawing.
            if dom.has(alternate, &["compatExt"]) {
                dom.detach(alternate);
                self.controls = true;
            }
        }
        forget_descriptions(dom, root);
        for rel in self.package.relationships(part) {
            // Charts keep a copy of the values they show.
            let copies: &[&str] = match rel.kind.as_str() {
                "chart" => &["strCache", "numCache", "multiLvlStrCache", "dlblRangeCache"],
                "chartEx" => &["lvl"],
                _ => continue,
            };
            if self.package.has(&rel.target) {
                let chart = self.package.root(&rel.target)?;
                let dom = &mut self.package.dom;
                for copy in dom.find(chart, copies) {
                    dom.detach(copy);
                }
            }
        }
        Ok(())
    }

    /// Cleans what depends on all sheets. Returns what the user should know.
    pub fn finish(mut self) -> Result<Vec<String>> {
        for rel in &self.relationships {
            if rel.kind == "sharedStrings" {
                self.package.forget(rel);
            }
        }
        let mut warnings = Vec::new();
        warnings.extend(self.other_files()?);
        for (found, warning) in [
            (
                self.macros,
                "File có macro. Tài liệu tạo ra sẽ không có macro.",
            ),
            (
                self.comments,
                "File có ghi chú (comment). Ghi chú không được đưa vào template.",
            ),
            (
                self.controls,
                "File có nút bấm, ô chọn hoặc đối tượng nhúng. Chúng không được đưa vào template.",
            ),
            (
                self.no_results,
                "Có công thức chưa có kết quả. Hãy mở file bằng Excel, lưu lại rồi dùng bản đó làm mẫu.",
            ),
        ] {
            if found {
                warnings.push(warning.into());
            }
        }
        Ok(warnings)
    }

    /// Formulas that read other files. Most files only have forgotten remains of them, which can go.
    fn other_files(&mut self) -> Result<Option<String>> {
        let other_file = Regex::new(r"\[(\d+)\]").unwrap();
        let mut links = Vec::new();
        for rel in self.package.relationships(self.main) {
            if rel.kind == "externalLink" && self.package.has(&rel.target) {
                links.push(rel.target);
            }
        }
        if links.is_empty() {
            return Ok(None);
        }
        let names = self
            .package
            .dom
            .child(self.root, "definedNames")
            .map_or(Vec::new(), |names| self.package.dom.children(names));
        let outside: Vec<(Node, String)> = names
            .into_iter()
            .filter(|&name| other_file.is_match(&self.package.dom.text(name)))
            .map(|name| {
                let text = self.package.dom.attr(name, "name").unwrap_or_default();
                (name, text.to_string())
            })
            .collect();
        let mut used = false;
        for part in self.package.xml_names() {
            let formulas = ["/worksheets/", "/charts/"]
                .iter()
                .any(|folder| part.contains(folder));
            if !formulas || part.ends_with(".rels") {
                continue;
            }
            let root = self.package.root(&part)?;
            let dom = &self.package.dom;
            used |= dom
                .find(root, &["f", "formula", "formula1", "formula2"])
                .into_iter()
                .map(|formula| dom.text(formula))
                .any(|formula| {
                    other_file.is_match(&formula)
                        || outside
                            .iter()
                            .any(|(_, name)| formula.contains(name.as_str()))
                });
        }
        if !used {
            for (name, _) in outside {
                self.package.dom.detach(name);
            }
            let root = self.root;
            drop_children(&mut self.package.dom, root, &["externalReferences"]);
            return Ok(None);
        }
        let mut files = Vec::new();
        for link in links {
            let root = self.package.root(&link)?;
            for data in self.package.dom.find(root, &["sheetDataSet"]) {
                self.package.dom.detach(data);
            }
            let targets = self.package.relationships(&link).into_iter();
            files.extend(targets.map(|rel| {
                let name = rel.target.rsplit(['/', '\\']).next();
                name.unwrap_or_default().replace("%20", " ")
            }));
        }
        Ok(Some(format!(
            "File có công thức lấy dữ liệu từ file khác ({}). Tài liệu mới vẫn sẽ đọc từ file đó.",
            files.join(", ")
        )))
    }
}

fn shared_texts(package: &mut Package, main: &str) -> Result<Vec<Vec<Node>>> {
    let Some(part) = package.related(main, "sharedStrings") else {
        return Ok(Vec::new());
    };
    let root = package.root(&part)?;
    let dom = &mut package.dom;
    let mut texts = Vec::new();
    for text in dom.children_named(root, "si") {
        clean_text(dom, text);
        texts.push(dom.children(text));
    }
    Ok(texts)
}

/// Ids that help several people to work on a file at the same time. Copies of a sheet would have the same ones.
fn drop_ids(dom: &mut Dom, root: Node) {
    for node in dom.descend(root, |name| name == "sheetData") {
        let names = dom.attributes(node).iter().map(|(name, _)| name);
        let ids: Vec<String> = names
            .filter(|name| name.ends_with(":uid"))
            .map(|name| name.to_string())
            .collect();
        ids.iter().for_each(|id| dom.remove_attr(node, id));
    }
}

/// Drops pronunciation hints and decodes characters that Excel writes in its own way.
fn clean_text(dom: &mut Dom, text: Node) {
    drop_children(dom, text, &["rPh", "phoneticPr"]);
    for piece in dom.find(text, &["t"]) {
        let content = dom.text(piece);
        if content.contains("_x") {
            dom.set_text(piece, &unescape(&content));
        }
    }
}

/// Some programs leave out the places of rows and cells when nothing is skipped.
fn number_cells(dom: &mut Dom, sheet: Node) {
    let Some(data) = dom.child(sheet, "sheetData") else {
        return;
    };
    let mut row = 0;
    for line in dom.children_named(data, "row") {
        row = match dom.attr(line, "r").and_then(|row| row.parse().ok()) {
            Some(row) => row,
            None => {
                dom.set_attr(line, "r", (row + 1).to_string());
                row + 1
            }
        };
        dom.remove_attr(line, "spans");
        let mut column = 0;
        for cell in dom.children_named(line, "c") {
            let place = dom.attr(cell, "r").and_then(Area::parse);
            column = match place.and_then(|area| area.columns) {
                Some((column, _)) => column,
                None => {
                    dom.set_attr(cell, "r", format!("{}{row}", column_name(column + 1)));
                    column + 1
                }
            };
        }
    }
}

/// Formulas that were filled down are stored once. Write them out, so that each cell stands on its own.
fn unshare_formulas(dom: &mut Dom, sheet: Node) {
    let formulas = all_cells(dom, sheet).into_iter().filter_map(|placed| {
        let formula = dom.child(placed.cell, "f")?;
        Some((placed.row, placed.column, formula))
    });
    let found: Vec<(u32, u32, Node)> = formulas.collect();
    let mut originals: HashMap<String, (u32, u32, String)> = HashMap::new();
    for shared in [false, true] {
        for &(row, column, formula) in &found {
            let kind = dom.attr(formula, "t").unwrap_or_default();
            if kind == "dataTable" {
                dom.detach(formula);
                continue;
            }
            let text = dom.text(formula);
            if kind != "shared" || text.is_empty() != shared {
                continue;
            }
            let id = dom.attr(formula, "si").unwrap_or_default().to_string();
            if shared {
                match originals.get(&id) {
                    Some((from_row, from_column, text)) => {
                        let by = |to: u32, from: &u32| i64::from(to) - i64::from(*from);
                        let text = copy_to(text, by(row, from_row), by(column, from_column));
                        dom.set_text(formula, &text);
                    }
                    None => dom.detach(formula),
                }
            } else {
                originals.insert(id, (row, column, text));
            }
        }
    }
    for (_, _, formula) in found {
        if dom.attr(formula, "t") == Some("shared") {
            for attribute in ["t", "si", "ref"] {
                dom.remove_attr(formula, attribute);
            }
        }
    }
}

/// Clears the cells of merged areas except for the first one. Some programs leave content there that nobody can see.
pub fn clear_covered(dom: &mut Dom, sheet: Node, areas: &[Area]) {
    let lines: BTreeMap<u32, Node> = rows(dom, sheet).into_iter().collect();
    for area in areas {
        let (Some((left, right)), Some((top, bottom))) = (area.columns, area.rows) else {
            continue;
        };
        for (&row, &line) in lines.range(top..=bottom) {
            for (column, cell) in cells(dom, line) {
                if (left..=right).contains(&column) && (column, row) != (left, top) {
                    clear(dom, cell);
                }
            }
        }
    }
}

pub fn merged(dom: &Dom, sheet: Node) -> Vec<Area> {
    let list = dom.child(sheet, "mergeCells");
    let merges = list.map_or(Vec::new(), |list| dom.children(list));
    merges
        .into_iter()
        .filter_map(|merge| Area::parse(dom.attr(merge, "ref")?))
        .collect()
}

/// Removes the choices of a filter but keeps its buttons.
fn show_all(dom: &mut Dom, filter: Node, sheet: Node) {
    let area = dom.attr(filter, "ref").and_then(Area::parse);
    let active = dom.child(filter, "filterColumn").is_some();
    drop_children(dom, filter, &["filterColumn", "sortState"]);
    let Some((top, bottom)) = area.and_then(|area| area.rows).filter(|_| active) else {
        return;
    };
    for (row, line) in rows(dom, sheet) {
        if (top..=bottom).contains(&row) {
            dom.remove_attr(line, "hidden");
        }
    }
}

/// Opens at the top, without a selection.
fn reset_view(dom: &mut Dom, view: Node) {
    for attribute in ["tabSelected", "topLeftCell"] {
        dom.remove_attr(view, attribute);
    }
    drop_children(dom, view, &["selection", "pivotSelection"]);
    for pane in dom.children_named(view, "pane") {
        // A split without frozen rows or columns is only a way to look at the sheet.
        if !dom
            .attr(pane, "state")
            .unwrap_or_default()
            .starts_with("frozen")
        {
            dom.detach(pane);
            continue;
        }
        let split = |name| {
            dom.attr(pane, name)
                .and_then(|size| size.parse::<u32>().ok())
        };
        let (columns, rows) = (split("xSplit").unwrap_or(0), split("ySplit").unwrap_or(0));
        dom.set_attr(
            pane,
            "topLeftCell",
            format!("{}{}", column_name(columns + 1), rows + 1),
        );
    }
}

fn drop_children(dom: &mut Dom, parent: Node, names: &[&str]) {
    for child in dom.children(parent) {
        if names.contains(&dom.name(child)) {
            dom.detach(child);
        }
    }
}
