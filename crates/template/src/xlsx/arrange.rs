//! Moves, copies and drops rows and sheets, together with everything that depends on their place.

use std::collections::HashSet;

use regex::Regex;

use super::{
    formula::{Area, MAX_ROW, Reference, edit, moved},
    layout::{Block, Layout, Path, Place, Plan, same_name},
    workbook::{Sheet, Workbook, cells, rows},
};
use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// Finds the new place of a reference, or None if nothing is left of it.
pub type Translate<'t> = dyn Fn(Reference, Place) -> Option<Reference> + 't;

/// A row in its new place.
pub struct PlacedRow {
    pub row: u32,
    pub node: Node,
    /// The copies of rows it is in.
    pub path: Path,
}

/// Gives a workbook the arrangement of a plan. Returns the rows of every sheet of the plan.
pub fn arrange(
    workbook: &mut Workbook,
    plan: &Plan,
    translate: &Translate,
) -> Result<Vec<Vec<PlacedRow>>> {
    let before = workbook.sheets.clone();
    workbook.sheets = place_sheets(workbook, plan)?;
    let renamed = rename_tables(&mut workbook.package, &before, &workbook.sheets)?;
    let mut placed = Vec::new();
    for (index, tables) in renamed.into_iter().enumerate() {
        let mut mover = Mover {
            package: &mut workbook.package,
            sheet: &workbook.sheets[index],
            index,
            layout: &plan.sheets[index].layout,
            translate,
            tables,
        };
        placed.push(mover.run()?);
    }
    move_names(workbook, &before, plan, translate);
    Ok(placed)
}

/// Puts the sheets in order. A sheet that is used more than once is copied.
fn place_sheets(workbook: &mut Workbook, plan: &Plan) -> Result<Vec<Sheet>> {
    let package = &mut workbook.package;
    let links = package.relationships(&workbook.main);
    let id = |dom: &Dom, sheet: &Sheet| dom.attr(sheet.entry, "sheetId")?.parse::<u32>().ok();
    let ids = workbook
        .sheets
        .iter()
        .filter_map(|sheet| id(&package.dom, sheet));
    let mut last_id = ids.max().unwrap_or_default();
    let mut out: Vec<Sheet> = Vec::new();
    for planned in &plan.sheets {
        let source = |sheet: &&Sheet| same_name(&sheet.name, &planned.source);
        let source = workbook.sheets.iter().find(source);
        let mut sheet = source.expect("only existing sheets are planned").clone();
        if out.iter().any(|other| other.entry == sheet.entry) {
            let link = links.iter().find(|link| link.target == sheet.part);
            let link = link.expect("the sheet was found by its relationship");
            sheet.part = package.copy_part(&sheet.part)?;
            sheet.root = package.root(&sheet.part)?;
            let link = package.copy_relationship(link, &sheet.part);
            let dom = &mut package.dom;
            sheet.entry = dom.copy(sheet.entry);
            let link_name = dom.link_name(sheet.entry);
            dom.set_attr(sheet.entry, &link_name.expect("it had one"), link);
            last_id += 1;
            dom.set_attr(sheet.entry, "sheetId", last_id.to_string());
        }
        sheet.name.clone_from(&planned.name);
        package.dom.set_attr(sheet.entry, "name", &*sheet.name);
        out.push(sheet);
    }
    let dom = &mut package.dom;
    let list = dom.child(workbook.root, "sheets");
    let list = list.expect("the sheets were read from it");
    for sheet in &workbook.sheets {
        dom.detach(sheet.entry);
    }
    for sheet in &out {
        dom.append(list, sheet.entry);
    }
    Ok(out)
}

/// Old names of tables, as they occur in formulas, and new ones.
type Renamed = Vec<(Regex, String)>;

/// Tables in copies of sheets need names of their own.
fn rename_tables(package: &mut Package, before: &[Sheet], after: &[Sheet]) -> Result<Vec<Renamed>> {
    let mut names = HashSet::new();
    let mut last_id = 0;
    for sheet in before {
        for (_, table) in package.related_roots(&sheet.part, "table")? {
            let attr = |name| package.dom.attr(table, name).unwrap_or_default();
            names.insert(attr("displayName").to_lowercase());
            last_id = last_id.max(attr("id").parse::<u32>().unwrap_or_default());
        }
    }
    let mut out = Vec::new();
    for sheet in after {
        let mut renamed = Vec::new();
        if before.iter().all(|other| other.part != sheet.part) {
            for (_, table) in package.related_roots(&sheet.part, "table")? {
                let dom = &mut package.dom;
                let old = dom
                    .attr(table, "displayName")
                    .unwrap_or_default()
                    .to_string();
                let new = (2..)
                    .map(|number| format!("{old}_{number}"))
                    .find(|name| names.insert(name.to_lowercase()))
                    .expect("there are more numbers than tables");
                last_id += 1;
                dom.set_attr(table, "id", last_id.to_string());
                dom.set_attr(table, "name", &*new);
                dom.set_attr(table, "displayName", &*new);
                let word = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(&old)));
                renamed.push((word.expect("escaped text is a valid expression"), new));
            }
        }
        out.push(renamed);
    }
    Ok(out)
}

/// Defined names, among them print areas and rows that are repeated on every page.
fn move_names(workbook: &mut Workbook, before: &[Sheet], plan: &Plan, translate: &Translate) {
    let dom = &mut workbook.package.dom;
    let Some(list) = dom.child(workbook.root, "definedNames") else {
        return;
    };
    for name in dom.children(list) {
        let home = dom
            .attr(name, "localSheetId")
            .and_then(|index| index.parse::<usize>().ok());
        let homes: Vec<usize> = match home {
            Some(home) => (0..plan.sheets.len())
                .filter(|&index| {
                    let source = |sheet: &Sheet| same_name(&sheet.name, &plan.sheets[index].source);
                    before.get(home).is_some_and(source)
                })
                .collect(),
            None => vec![0],
        };
        let text = dom.text(name);
        let built_in = dom
            .attr(name, "name")
            .is_some_and(|name| name.starts_with("_xlnm."));
        for &sheet in &homes {
            let place = Place {
                sheet,
                path: &[],
                row: None,
            };
            let text = edit(&text, |reference| translate(reference, place));
            if built_in && text.contains("#REF!") {
                continue;
            }
            let copy = dom.copy(name);
            dom.set_text(copy, &text);
            if home.is_some() {
                dom.set_attr(copy, "localSheetId", sheet.to_string());
            }
            dom.insert_before(copy, name);
        }
        dom.detach(name);
    }
    drop_empty(dom, list);
}

/// Moves what is on one sheet.
struct Mover<'m> {
    package: &'m mut Package,
    sheet: &'m Sheet,
    /// Index in the plan.
    index: usize,
    layout: &'m Layout,
    translate: &'m Translate<'m>,
    tables: Renamed,
}

impl Mover<'_> {
    fn run(&mut self) -> Result<Vec<PlacedRow>> {
        let placed = self.rows();
        self.merges();
        self.links();
        self.formats();
        self.sparklines();
        self.breaks();
        self.panes();
        self.filters()?;
        self.drawings()?;
        Ok(placed)
    }

    fn dom(&mut self) -> &mut Dom {
        &mut self.package.dom
    }

    fn find(&self, names: &[&str]) -> Vec<Node> {
        self.package.dom.find(self.sheet.root, names)
    }

    fn place<'p>(&self, path: &'p [(usize, usize)], row: Option<(u32, u32)>) -> Place<'p> {
        Place {
            sheet: self.index,
            path,
            row,
        }
    }

    /// The formula in its new place.
    fn rewrite(&self, formula: &str, place: Place) -> String {
        self.rename(edit(formula, |reference| {
            (self.translate)(reference, place)
        }))
    }

    fn rename(&self, formula: String) -> String {
        self.tables.iter().fold(formula, |formula, (old, new)| {
            old.replace_all(&formula, regex::NoExpand(new)).into_owned()
        })
    }

    fn rows(&mut self) -> Vec<PlacedRow> {
        let layout = self.layout;
        let root = self.sheet.root;
        let dom = self.dom();
        let mut placed = Vec::new();
        for (old, node) in rows(dom, root) {
            let blocks = layout.copies(old, old);
            // Copy first: the original gets changed along with the copies.
            let nodes: Vec<Node> = (0..blocks.len())
                .map(|copy| if copy == 0 { node } else { dom.copy(node) })
                .collect();
            if nodes.is_empty() {
                dom.detach(node);
            }
            for (Block { from, path, .. }, node) in blocks.into_iter().zip(nodes) {
                placed.push((
                    old,
                    PlacedRow {
                        row: from,
                        node,
                        path,
                    },
                ));
            }
        }
        placed.sort_by_key(|(_, placed)| placed.row);
        for (old, PlacedRow { row, node, path }) in &placed {
            let shift = i64::from(*row) - i64::from(*old);
            let dom = self.dom();
            dom.set_attr(*node, "r", row.to_string());
            if let Some(data) = dom.child(root, "sheetData") {
                dom.append(data, *node);
            }
            for (column, cell) in cells(&self.package.dom, *node) {
                let place = Area {
                    columns: Some((column, column)),
                    rows: Some((*row, *row)),
                };
                self.dom().set_attr(cell, "r", place.to_string());
                let Some(formula) = self.package.dom.child(cell, "f") else {
                    continue;
                };
                let text = self.package.dom.text(formula);
                let text = self.rewrite(&text, self.place(path, Some((*old, *row))));
                let dom = self.dom();
                dom.set_text(formula, &text);
                // The cells an array formula fills.
                if let Some(area) = dom.attr(formula, "ref").and_then(Area::parse)
                    && let Some((from, to)) = area.rows
                    && let (Some(from), Some(to)) =
                        (moved(from, shift, MAX_ROW), moved(to, shift, MAX_ROW))
                {
                    dom.set_attr(formula, "ref", area.with_rows(from, to).to_string());
                }
            }
        }
        placed.into_iter().map(|(_, placed)| placed).collect()
    }

    /// Copies an element along with the rows it belongs to. Returns the copies and their places.
    fn spread(&mut self, element: Node, area: Area) -> Vec<(Node, Area, Block)> {
        let (from, to) = area.all_rows();
        let blocks = self.layout.copies(from, to);
        let dom = self.dom();
        let mut out = Vec::new();
        for block in blocks {
            let copy = dom.copy(element);
            dom.insert_before(copy, element);
            out.push((copy, area.with_rows(block.from, block.to), block));
        }
        dom.detach(element);
        out
    }

    fn merges(&mut self) {
        let mut placed = Vec::new();
        for merge in self.find(&["mergeCell"]) {
            let Some(area) = self.dom().attr(merge, "ref").and_then(Area::parse) else {
                continue;
            };
            for (copy, area, _) in self.spread(merge, area) {
                if area.is_single() {
                    self.dom().detach(copy);
                } else {
                    self.dom().set_attr(copy, "ref", area.to_string());
                    placed.push((copy, area));
                }
            }
        }
        // Excel does not open files in which merged areas overlap. That happens when an area reaches into a repeat and
        // grows with it, so the higher one goes.
        let height = |area: &Area| area.all_rows().1 - area.all_rows().0;
        placed.sort_by_key(|(_, area)| area.all_rows());
        let mut near: Vec<(Node, Area)> = Vec::new();
        for (node, area) in placed {
            near.retain(|(_, other)| other.all_rows().1 >= area.all_rows().0);
            let lower = |other: &Area| other.overlaps(&area) && height(other) <= height(&area);
            if near.iter().any(|(_, other)| lower(other)) {
                self.dom().detach(node);
                continue;
            }
            near.retain(|&(other, ref old)| {
                let stays = !old.overlaps(&area);
                if !stays {
                    self.dom().detach(other);
                }
                stays
            });
            near.push((node, area));
        }
        self.tidy_lists(&["mergeCells"]);
    }

    fn links(&mut self) {
        for link in self.find(&["hyperlink"]) {
            let dom = self.dom();
            let Some(area) = dom.attr(link, "ref").and_then(Area::parse) else {
                continue;
            };
            // With an address, this is a place on that page.
            let inside = dom.link_name(link).is_none();
            let target = dom.attr(link, "location").filter(|_| inside);
            let target = target.map(String::from);
            let (from, _) = area.all_rows();
            for (copy, area, block) in self.spread(link, area) {
                self.dom().set_attr(copy, "ref", area.to_string());
                let Some(target) = &target else { continue };
                let row = Some((from, block.from));
                let target = self.rewrite(target, self.place(&block.path, row));
                if target.contains("#REF!") {
                    self.dom().detach(copy);
                } else {
                    self.dom().set_attr(copy, "location", target);
                }
            }
        }
        self.tidy_lists(&["hyperlinks"]);
    }

    /// Conditional formats, allowed values and other settings of whole areas.
    fn formats(&mut self) {
        for element in self.find(&[
            "conditionalFormatting",
            "dataValidation",
            "protectedRange",
            "ignoredError",
        ]) {
            let dom = &self.package.dom;
            // Newer kinds have an element instead of an attribute.
            let inner = dom.child(element, "sqref");
            let text = match inner {
                Some(inner) => dom.text(inner),
                None => dom.attr(element, "sqref").unwrap_or_default().to_string(),
            };
            let old: Vec<Area> = text.split_whitespace().filter_map(Area::parse).collect();
            let new: Vec<Area> = old
                .iter()
                .flat_map(|area| {
                    let (from, to) = area.all_rows();
                    let areas = self.layout.areas(from, to).into_iter();
                    areas.map(|(from, to)| area.with_rows(from, to))
                })
                .collect();
            let (Some(first), Some(start)) = (old.first(), new.first()) else {
                self.dom().detach(element);
                continue;
            };
            let shift = i64::from(start.all_rows().0) - i64::from(first.all_rows().0);
            let text = new
                .iter()
                .map(Area::to_string)
                .collect::<Vec<_>>()
                .join(" ");
            let dom = self.dom();
            match inner {
                Some(inner) => dom.set_text(inner, &text),
                None => dom.set_attr(element, "sqref", text),
            }
            for formula in dom.find(element, &["formula", "formula1", "formula2", "f"]) {
                let dom = &self.package.dom;
                if !dom.children(formula).is_empty() {
                    continue;
                }
                let text = edit(&dom.text(formula), |reference| self.shift(reference, shift));
                let text = self.rename(text);
                self.dom().set_text(formula, &text);
            }
        }
        self.tidy_lists(&[
            "dataValidations",
            "protectedRanges",
            "ignoredErrors",
            "conditionalFormattings",
        ]);
    }

    /// References in formats are relative to the first cell of the area, except for rows with "$".
    fn shift(&self, reference: Reference, by: i64) -> Option<Reference> {
        let place = self.place(&[], None);
        let corners = [reference.from, reference.to];
        let mut rows = corners
            .into_iter()
            .flatten()
            .filter_map(|corner| corner.row);
        if rows.all(|row| row.fixed) {
            return (self.translate)(reference, place);
        }
        let only_sheet = Reference {
            sheet: reference.sheet.clone(),
            from: None,
            to: None,
        };
        let mut out = (self.translate)(only_sheet, place)?;
        for (old, new) in corners.into_iter().zip([&mut out.from, &mut out.to]) {
            let Some(mut corner) = old else { continue };
            if let Some(row) = &mut corner.row {
                row.at = if row.fixed {
                    let alone = Reference {
                        sheet: reference.sheet.clone(),
                        from: old,
                        to: None,
                    };
                    (self.translate)(alone, place)?.from?.row?.at
                } else {
                    moved(row.at, by, MAX_ROW)?
                };
            }
            *new = Some(corner);
        }
        Some(out)
    }

    /// Tiny charts inside cells.
    fn sparklines(&mut self) {
        for sparkline in self.find(&["sparkline"]) {
            let dom = &self.package.dom;
            let place = dom.child(sparkline, "sqref").map(|place| dom.text(place));
            let Some(area) = place.as_deref().and_then(Area::parse) else {
                continue;
            };
            let (from, _) = area.all_rows();
            for (copy, area, block) in self.spread(sparkline, area) {
                let dom = &self.package.dom;
                let part = |name| dom.child(copy, name).map(|node| (node, dom.text(node)));
                if let Some((source, text)) = part("f") {
                    let row = Some((from, block.from));
                    let text = self.rewrite(&text, self.place(&block.path, row));
                    self.dom().set_text(source, &text);
                }
                if let Some(place) = self.dom().child(copy, "sqref") {
                    self.dom().set_text(place, &area.to_string());
                }
            }
        }
        self.tidy_lists(&["sparklines", "sparklineGroup", "sparklineGroups"]);
    }

    /// Page breaks. Each is stored with the row above it.
    fn breaks(&mut self) {
        let Some(&list) = self.find(&["rowBreaks"]).first() else {
            return;
        };
        for page_break in self.dom().children(list) {
            let row = self.dom().attr(page_break, "id").and_then(Area::parse);
            let Some(area) = row else { continue };
            for (copy, _, block) in self.spread(page_break, area) {
                self.dom().set_attr(copy, "id", block.to.to_string());
            }
        }
        let dom = self.dom();
        let count = dom.children(list).len().to_string();
        dom.set_attr(list, "manualBreakCount", count);
        self.tidy_lists(&["rowBreaks"]);
    }

    /// Rows that stay at the top when scrolling.
    fn panes(&mut self) {
        for pane in self.find(&["pane"]) {
            let layout = self.layout;
            let dom = self.dom();
            let rows = dom
                .attr(pane, "ySplit")
                .and_then(|rows| rows.parse::<u32>().ok());
            let Some(rows) = rows else { continue };
            let new = layout.last(rows);
            let first = dom.attr(pane, "topLeftCell").and_then(Area::parse);
            if let Some(cell) = first {
                dom.set_attr(
                    pane,
                    "topLeftCell",
                    cell.with_rows(new + 1, new + 1).to_string(),
                );
            }
            dom.set_attr(pane, "ySplit", new.to_string());
        }
    }

    fn filters(&mut self) -> Result<()> {
        let mut holders = self.find(&["autoFilter"]);
        for (_, table) in self.package.related_roots(&self.sheet.part, "table")? {
            holders.push(table);
            holders.extend(self.dom().find(table, &["autoFilter"]));
            let formulas = ["calculatedColumnFormula", "totalsRowFormula"];
            for formula in self.dom().find(table, &formulas) {
                let text = self.dom().text(formula);
                let text = self.rewrite(&text, self.place(&[], None));
                self.dom().set_text(formula, &text);
            }
        }
        for holder in holders {
            let Some(area) = self.dom().attr(holder, "ref").and_then(Area::parse) else {
                continue;
            };
            let (from, to) = area.all_rows();
            let (from, to) = (self.layout.first(from), self.layout.last(to));
            if from <= to {
                let area = area.with_rows(from, to).to_string();
                self.dom().set_attr(holder, "ref", area);
            } else if self.dom().is(holder, "autoFilter") {
                self.dom().detach(holder);
            }
        }
        Ok(())
    }

    /// Pictures and charts move with the cell under their upper left corner and keep their size.
    fn drawings(&mut self) -> Result<()> {
        for (part, drawing) in self.package.related_roots(&self.sheet.part, "drawing")? {
            for anchor in self.dom().children(drawing) {
                let layout = self.layout;
                let dom = self.dom();
                let corner = |dom: &Dom, name| {
                    let row = dom.path(anchor, &[name, "row"])?;
                    Some((row, dom.text(row).trim().parse::<u32>().ok()?))
                };
                let Some((node, old)) = corner(dom, "from") else {
                    continue;
                };
                // Here rows are counted from 0.
                let new = if layout.is_left(old + 1) {
                    layout.first(old + 1) - 1
                } else {
                    layout.last(old + 1).max(1) - 1
                };
                dom.set_text(node, &new.to_string());
                if let Some((node, end)) = corner(dom, "to") {
                    let end = u64::from(end) + u64::from(new);
                    dom.set_text(node, &end.saturating_sub(old.into()).to_string());
                }
            }
            for link in self.package.relationships(&part) {
                let Some(target) = link.target.strip_prefix('#') else {
                    continue;
                };
                let target = self.rewrite(target, self.place(&[], None));
                let dom = self.dom();
                if !target.contains("#REF!") {
                    dom.set_attr(link.element, "Target", format!("#{target}"));
                    continue;
                }
                for click in dom.find(drawing, &["hlinkClick", "hlinkHover"]) {
                    let id = dom.link_name(click).and_then(|name| dom.attr(click, &name));
                    if id == Some(&link.id) {
                        dom.detach(click);
                    }
                }
            }
            for kind in ["chart", "chartEx"] {
                for (_, chart) in self.package.related_roots(&part, kind)? {
                    for source in self.dom().find(chart, &["f"]) {
                        let text = self.dom().text(source);
                        let text = self.rewrite(&text, self.place(&[], None));
                        self.dom().set_text(source, &text);
                    }
                }
            }
        }
        Ok(())
    }

    /// Lists that lost all their elements are not allowed, and some lists say how many elements they have.
    fn tidy_lists(&mut self, names: &[&str]) {
        for list in self.find(names).into_iter().rev() {
            drop_empty(self.dom(), list);
        }
    }
}

/// Removes a list without elements, or updates its count. Removes extensions that only held this list.
fn drop_empty(dom: &mut Dom, list: Node) {
    let count = dom.children(list).len();
    if count > 0 {
        if dom.attr(list, "count").is_some() {
            dom.set_attr(list, "count", count.to_string());
        }
        return;
    }
    let parent = dom.parent(list);
    dom.detach(list);
    if let Some(parent) = parent.filter(|&parent| matches!(dom.name(parent), "ext" | "extLst")) {
        drop_empty(dom, parent);
    }
}
