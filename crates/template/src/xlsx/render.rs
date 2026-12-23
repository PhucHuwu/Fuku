//! Fills an Excel template.

use std::collections::HashSet;

use super::{
    arrange::{PlacedRow, arrange},
    build::{NUMBER, tab_name},
    clean::{clear_covered, merged},
    formula::{Area, edit_texts},
    layout::{Layout, Path, Plan, SheetPlan},
    outside,
    text::{clear, read_text, replace_range, set_boolean, set_number},
    workbook::{Placed, Sheet, Workbook, all_cells, cells, column_width},
};
use crate::{
    docx::render::{field_text, find_field},
    model::{Result, TemplateError, clean},
    ooxml::dom::{Dom, Node},
    tags::{TagKind, Tags},
    template::{Data, Manifest, SheetSpec, Template, Value, lookup},
};

/// More characters do not fit into a cell.
const LONGEST_TEXT: usize = 32_767;

pub fn render(template: &Template, data: &Data) -> Result<Vec<u8>> {
    let mut workbook = Workbook::open(&template.file)?;
    let filler = Filler {
        manifest: &template.manifest,
        tags: Tags::new(template.manifest.delimiters.clone()),
        blank: Data::new(),
    };
    let mut layouts = Vec::new();
    for sheet in &workbook.sheets {
        layouts.push(filler.take_repeats(&mut workbook.package.dom, sheet)?);
    }
    let mut copies = Vec::new();
    let sheets: Vec<(usize, Option<&SheetSpec>)> = workbook
        .sheets
        .iter()
        .map(|sheet| {
            let mut specs = template.manifest.sheets.iter();
            specs.find(|spec| spec.tab == sheet.name)
        })
        .enumerate()
        .collect();
    filler.copy_sheets(&sheets, 0, &[data], &Path::new(), &mut copies);
    let mut plan = Plan::default();
    let repeats = template.manifest.repeats.iter().enumerate();
    plan.restarts = repeats
        .filter(|(_, repeat)| repeat.restarts)
        .map(|(index, _)| index)
        .collect();
    let mut names = HashSet::new();
    for copy in &copies {
        let source = workbook.sheets[copy.sheet].name.clone();
        let name = match sheets[copy.sheet].1 {
            Some(spec) => filler.text(&spec.name, &copy.scopes)?,
            None => source.clone(),
        };
        plan.sheets.push(SheetPlan {
            source,
            name: tab_name(&name, &mut names),
            path: copy.path.clone(),
            layout: filler.layout(&layouts[copy.sheet], None, &copy.scopes),
        });
    }
    let placed = arrange(&mut workbook, &plan, &|reference, place| {
        plan.translate(reference, place)
    })?;
    for (index, rows) in placed.iter().enumerate() {
        filler.sheet(&mut workbook, index, rows, &copies[index].scopes)?;
    }
    workbook.save()
}

struct Filler<'t> {
    manifest: &'t Manifest,
    tags: Tags,
    /// Stands for the only instance of an empty list, so that tables keep a blank row.
    blank: Data,
}

/// A sheet of the template in the new document.
struct Copy<'d> {
    sheet: usize,
    scopes: Vec<&'d Data>,
    path: Path,
}

/// The rows of one copy of a repeat.
struct Instance<'p> {
    path: &'p [(usize, usize)],
    first: Node,
    from: u32,
    to: u32,
}

/// The rows of a repeat on one sheet.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Rows {
    /// Index in the manifest.
    repeat: usize,
    from: u32,
    to: u32,
}

impl Rows {
    fn contains(&self, other: &Rows) -> bool {
        self.from <= other.from && other.to <= self.to
    }
}

impl Filler<'_> {
    fn repeat(&self, name: &str) -> Result<usize> {
        let mut repeats = self.manifest.repeats.iter();
        repeats
            .position(|repeat| repeat.name == name)
            .ok_or_else(|| {
                TemplateError::new(format!(
                    "Template có phần lặp {} không nằm trong danh sách.",
                    self.tags.write(TagKind::Open, name, "")
                ))
            })
    }

    /// The content of every instance of a repeat.
    fn entries<'d>(&'d self, repeat: usize, scopes: &[&'d Data]) -> Vec<&'d Data> {
        let list = lookup(&self.manifest.repeats[repeat].name, scopes).map(Value::entries);
        match list {
            Some([]) | None => vec![&self.blank],
            Some(entries) => entries.iter().collect(),
        }
    }

    /// Finds the rows of all repeats and removes the tags around them.
    fn take_repeats(&self, dom: &mut Dom, sheet: &Sheet) -> Result<Vec<Rows>> {
        let problem = |repeat: usize, what: &str| {
            let name = &self.manifest.repeats[repeat].name;
            let tags = [TagKind::Open, TagKind::Close].map(|kind| self.tags.write(kind, name, ""));
            TemplateError::new(format!(
                "Trang tính \"{}\": {} {what}",
                sheet.name,
                tags.join(" và ")
            ))
        };
        let mut found: Vec<Rows> = Vec::new();
        let mut open: Vec<(usize, u32)> = Vec::new();
        for Placed { row, cell, .. } in all_cells(dom, sheet.root) {
            let Some(content) = dom.child(cell, "is") else {
                continue;
            };
            let tags = self.tags.read(&read_text(dom, content));
            for tag in tags.iter().filter(|tag| tag.kind != TagKind::Field) {
                let repeat = self.repeat(&tag.name)?;
                let started = open.iter().position(|&(other, _)| other == repeat);
                match (tag.kind, started) {
                    (TagKind::Open, None) => open.push((repeat, row)),
                    (TagKind::Close, Some(index)) => found.push(Rows {
                        repeat,
                        from: open.remove(index).1,
                        to: row,
                    }),
                    _ => return Err(problem(repeat, "phải đi thành cặp.")),
                }
            }
            for tag in tags.iter().rev().filter(|tag| tag.kind != TagKind::Field) {
                replace_range(dom, content, tag.start, tag.end, "");
            }
            if read_text(dom, content).is_empty() {
                clear(dom, cell);
            }
        }
        if let Some(&(repeat, _)) = open.first() {
            return Err(problem(repeat, "phải đi thành cặp."));
        }
        for rows in &found {
            let parent = self.parent(rows, &found);
            let clash = |other: &&Rows| {
                *other != rows
                    && self.parent(other, &found) == parent
                    && other.from <= rows.to
                    && rows.from <= other.to
            };
            if found.iter().any(|other| clash(&other)) {
                return Err(problem(rows.repeat, "chồng lên một phần lặp khác."));
            }
        }
        Ok(found)
    }

    /// The closest enclosing repeat on the same sheet.
    fn parent<'r>(&self, rows: &Rows, all: &'r [Rows]) -> Option<&'r Rows> {
        let scope = self.manifest.repeats[rows.repeat].scope.iter().rev();
        scope
            .filter_map(|name| self.repeat(name).ok())
            .find_map(|repeat| {
                all.iter()
                    .find(|other| other.repeat == repeat && other.contains(rows))
            })
    }

    /// Repeats rows as often as the content needs.
    fn layout(&self, all: &[Rows], parent: Option<&Rows>, scopes: &[&Data]) -> Layout {
        let mut layout = Layout::default();
        for rows in all.iter().filter(|rows| self.parent(rows, all) == parent) {
            let entries = self.entries(rows.repeat, scopes).into_iter();
            let copies = entries.map(|entry| {
                let scopes = [scopes, &[entry]].concat();
                self.layout(all, Some(rows), &scopes)
            });
            layout.repeat(rows.repeat, rows.from, rows.to, copies.collect());
        }
        layout
    }

    /// The repeats that copy a sheet, outermost first.
    fn chain(&self, spec: Option<&SheetSpec>) -> Vec<usize> {
        let innermost = spec.and_then(|spec| self.repeat(spec.repeat.as_ref()?).ok());
        let Some(innermost) = innermost else {
            return Vec::new();
        };
        let outer = self.manifest.repeats[innermost].scope.iter();
        let outer = outer.filter_map(|name| self.repeat(name).ok());
        outer.chain([innermost]).collect()
    }

    /// Repeats sheets as often as the content needs. `depth` is the number of repeats that are already dealt with.
    fn copy_sheets<'d>(
        &'d self,
        sheets: &[(usize, Option<&SheetSpec>)],
        depth: usize,
        scopes: &[&'d Data],
        path: &Path,
        out: &mut Vec<Copy<'d>>,
    ) {
        let repeat_of =
            |sheet: &(usize, Option<&SheetSpec>)| self.chain(sheet.1).get(depth).copied();
        for group in sheets.chunk_by(|a, b| repeat_of(a) == repeat_of(b)) {
            let Some(repeat) = repeat_of(&group[0]) else {
                out.extend(group.iter().map(|&(sheet, _)| Copy {
                    sheet,
                    scopes: scopes.to_vec(),
                    path: path.clone(),
                }));
                continue;
            };
            for (copy, entry) in self.entries(repeat, scopes).into_iter().enumerate() {
                let scopes = [scopes, &[entry]].concat();
                let path = [path.as_slice(), &[(repeat, copy)]].concat();
                self.copy_sheets(group, depth + 1, &scopes, &path, out);
            }
        }
    }

    /// Replaces the tags in a text.
    fn text(&self, text: &str, scopes: &[&Data]) -> Result<String> {
        let mut out = text.to_string();
        for tag in self.tags.read(text).into_iter().rev() {
            let field = find_field(self.manifest, &self.tags, &tag.name)?;
            out.replace_range(tag.start..tag.end, &field_text(field, &tag, scopes));
        }
        Ok(out)
    }

    fn formula(&self, dom: &mut Dom, formula: Node, scopes: &[&Data]) -> Result<()> {
        let old = dom.text(formula);
        let mut problem = None;
        let new = edit_texts(&old, |text| {
            self.text(text, scopes).unwrap_or_else(|error| {
                problem = Some(error);
                String::new()
            })
        });
        if new != old {
            dom.set_text(formula, &new);
        }
        problem.map_or(Ok(()), Err)
    }

    fn sheet(
        &self,
        workbook: &mut Workbook,
        index: usize,
        rows: &[PlacedRow],
        scopes: &[&Data],
    ) -> Result<()> {
        let sheet = workbook.sheets[index].clone();
        let merges = merged(&workbook.package.dom, sheet.root);
        for PlacedRow { row, node, path } in rows {
            let mut scopes = scopes.to_vec();
            for &(repeat, copy) in path {
                scopes.push(self.entries(repeat, &scopes)[copy]);
            }
            let mut filled = Vec::new();
            for (column, cell) in cells(&workbook.package.dom, *node) {
                if self.cell(workbook, cell, &scopes)? {
                    filled.push((column, cell));
                }
            }
            let here = merges.iter().filter(|area| {
                let (from, to) = area.all_rows();
                (from..=to).contains(row)
            });
            let here: Vec<Area> = here.copied().collect();
            fit_row(workbook, &sheet, *node, *row, &filled, &here);
        }
        self.outside(workbook, &sheet, scopes)?;
        self.merge_equal(workbook, &sheet, rows);
        Ok(())
    }

    /// Fills a cell. Says whether there was something to fill in.
    fn cell(&self, workbook: &mut Workbook, cell: Node, scopes: &[&Data]) -> Result<bool> {
        let Workbook {
            package, styles, ..
        } = workbook;
        let dom = &mut package.dom;
        if let Some(formula) = dom.child(cell, "f") {
            self.formula(dom, formula, scopes)?;
            return Ok(false);
        }
        let Some(content) = dom.child(cell, "is") else {
            return Ok(false);
        };
        let text = read_text(dom, content);
        let found = self.tags.read(&text);
        if found.is_empty() {
            return Ok(false);
        }
        let format = styles.of(dom, cell).format;
        if self
            .tags
            .only(&text)
            .is_some_and(|tag| tag.variant == NUMBER)
        {
            let value = self.text(&text, scopes)?;
            if let Some(number) = format.read(&value) {
                set_number(dom, cell, number);
                return Ok(true);
            }
            if let Some(value) = format.read_boolean(&value) {
                set_boolean(dom, cell, value);
                return Ok(true);
            }
        }
        for tag in found.into_iter().rev() {
            let field = find_field(self.manifest, &self.tags, &tag.name)?;
            let value = field_text(field, &tag, scopes);
            replace_range(dom, content, tag.start, tag.end, &value);
        }
        let text = read_text(dom, content);
        if text.encode_utf16().count() > LONGEST_TEXT {
            return Err(TemplateError::new(format!(
                "Nội dung bắt đầu bằng \"{}\" quá dài: mỗi ô Excel chỉ chứa được 32.767 ký tự.",
                crate::model::shorten(&text, 60)
            )));
        }
        if text.is_empty() {
            clear(dom, cell);
        } else if text.contains('\n') {
            styles.wrap(dom, cell);
        }
        Ok(true)
    }

    fn outside(&self, workbook: &mut Workbook, sheet: &Sheet, scopes: &[&Data]) -> Result<()> {
        let package = &mut workbook.package;
        for text in outside::texts(package, sheet)?.into_iter().rev() {
            for tag in self.tags.read(&text.text).into_iter().rev() {
                let field = find_field(self.manifest, &self.tags, &tag.name)?;
                let value = field_text(field, &tag, scopes);
                text.replace(&mut package.dom, tag.start, tag.end, &value);
            }
        }
        for (node, name) in outside::attributes(package, sheet)? {
            let old = package.dom.attr(node, name).unwrap_or_default().to_string();
            let new = self.text(&old, scopes)?;
            if new != old {
                package.dom.set_attr(node, name, new);
            }
        }
        for formula in outside::formulas(&package.dom, sheet.root) {
            self.formula(&mut package.dom, formula, scopes)?;
        }
        Ok(())
    }

    /// Merges cells of neighbouring instances when the lower one is empty or has the same value, provided that the
    /// merged columns to the left of it are merged as well.
    fn merge_equal(&self, workbook: &mut Workbook, sheet: &Sheet, rows: &[PlacedRow]) {
        let mut areas: Vec<Area> = Vec::new();
        for (repeat, spec) in self.manifest.repeats.iter().enumerate() {
            if spec.merged.is_empty() {
                continue;
            }
            let mut instances: Vec<Instance> = Vec::new();
            for placed in rows {
                let depth = placed.path.iter().position(|&(other, _)| other == repeat);
                let Some(depth) = depth else { continue };
                let path = &placed.path[..=depth];
                match instances.last_mut() {
                    Some(last) if last.path == path => last.to = placed.row,
                    _ => instances.push(Instance {
                        path,
                        first: placed.node,
                        from: placed.row,
                        to: placed.row,
                    }),
                }
            }
            let follows = |index: usize| {
                let [before, own] = [&instances[index - 1], &instances[index]];
                before.path[..before.path.len() - 1] == own.path[..own.path.len() - 1]
                    && before.to + 1 == own.from
            };
            let mut joined: Vec<bool> = (0..instances.len())
                .map(|index| index > 0 && follows(index))
                .collect();
            let mut found: Vec<Area> = Vec::new();
            for columns in spec.merged.iter().filter_map(|text| Area::parse(text)) {
                let Some((left, _)) = columns.columns else {
                    continue;
                };
                let mut first = 0;
                let mut value = String::new();
                for index in 0..=instances.len() {
                    let own = instances.get(index).map(|instance| {
                        let cells = cells(&workbook.package.dom, instance.first);
                        let mut cells = cells.into_iter().filter(|&(column, _)| column == left);
                        let text = cells.next().map(|(_, cell)| workbook.show(cell));
                        clean(&text.unwrap_or_default())
                    });
                    if let Some(own) = &own
                        && joined[index]
                        && !value.is_empty()
                        && (own.is_empty() || *own == value)
                    {
                        continue;
                    }
                    if index > first + 1 {
                        found.push(columns.at_rows(instances[first].from, instances[index - 1].to));
                    }
                    if let Some(own) = own {
                        joined[index] = false;
                        (first, value) = (index, own);
                    }
                }
            }
            // Excel does not open files in which merged areas overlap.
            areas.retain(|area| !found.iter().any(|new| new.overlaps(area)));
            areas.extend(found);
        }
        merge(&mut workbook.package.dom, sheet.root, &areas);
    }
}

/// Makes a row as high as its new content needs. Excel does that by itself, but only for cells that are not merged,
/// and only if the row has no height of its own.
fn fit_row(
    workbook: &mut Workbook,
    sheet: &Sheet,
    line: Node,
    row: u32,
    filled: &[(u32, Node)],
    merges: &[Area],
) {
    /// Excel does not make rows higher.
    const HIGHEST: f64 = 409.0;
    /// Height of a line, compared to the size of its letters.
    const LINE: f64 = 1.36;
    let (mut alone, mut across) = (None, None);
    for &(column, cell) in filled {
        let dom = &workbook.package.dom;
        let look = workbook.styles.of(dom, cell);
        if !look.wraps {
            continue;
        }
        let area = merges.iter().find(|area| area.contains(column, row));
        let (left, right) = match area {
            Some(area) if area.all_rows() != (row, row) => continue,
            Some(area) => area.columns.unwrap_or((column, column)),
            None => (column, column),
        };
        let width: f64 = (left..=right)
            .map(|column| column_width(dom, sheet.root, column))
            .sum();
        // Larger letters are wider.
        let width = (width * workbook.styles.normal_size / look.size).max(1.0);
        let lines = |line: &str| (line.chars().count() as f64 * 1.05 / width).ceil().max(1.0);
        let lines: f64 = workbook.show(cell).split('\n').map(lines).sum();
        let height = (lines * LINE * look.size).min(HIGHEST);
        let highest = if area.is_some() {
            &mut across
        } else {
            &mut alone
        };
        *highest = Some(highest.map_or(height, |other: f64| other.max(height)));
    }
    let one_line = LINE * workbook.styles.normal_size;
    let dom = &mut workbook.package.dom;
    let old = dom.attr(line, "ht").and_then(|height| height.parse().ok());
    match (alone, across) {
        (_, Some(across)) if across > alone.or(old).unwrap_or(one_line) => {
            dom.set_attr(line, "ht", format!("{across:.2}"));
            dom.set_attr(line, "customHeight", "1");
        }
        (Some(_), _) => {
            dom.remove_attr(line, "ht");
            dom.remove_attr(line, "customHeight");
        }
        _ => {}
    }
}

/// Merges cells. Only the first one of every area keeps its content.
fn merge(dom: &mut Dom, sheet: Node, areas: &[Area]) {
    if areas.is_empty() {
        return;
    }
    clear_covered(dom, sheet, areas);
    let list = dom.child(sheet, "mergeCells").unwrap_or_else(|| {
        let before = [
            "customSheetViews",
            "dataConsolidate",
            "sortState",
            "autoFilter",
            "scenarios",
            "protectedRanges",
            "sheetProtection",
            "sheetCalcPr",
            "sheetData",
        ];
        let before = before.iter().find_map(|name| dom.child(sheet, name));
        let list = dom.create(sheet, "mergeCells");
        dom.insert_after(list, before.expect("merged cells are among other cells"));
        list
    });
    let old = dom.children(list).into_iter().zip(merged(dom, sheet));
    let covered = |old: &Area| areas.iter().any(|area| area.overlaps(old));
    for (merge, _) in old.filter(|(_, old)| covered(old)).collect::<Vec<_>>() {
        dom.detach(merge);
    }
    for area in areas {
        let element = dom.create(list, "mergeCell");
        dom.set_attr(element, "ref", area.to_string());
        dom.append(list, element);
    }
    let count = dom.children(list).len().to_string();
    dom.set_attr(list, "count", count);
}
