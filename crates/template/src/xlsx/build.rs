//! Builds an Excel template from a sample and its checked labels. The formatting of the sample is kept.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::{
    arrange::arrange,
    clean::merged,
    formula::{Area, Corner, Line, MAX_ROW, Reference, Token, edit_texts, moved, tokens},
    layout::{Layout, Path, Place, Plan, SheetPlan, same_name},
    outside,
    read::{XlsxFile, place_of},
    text::{read_text, replace_range, text_of_cell},
    workbook::{Placed, Workbook, all_cells, cells, rows},
};
use crate::{
    compile::{Compiled, Range},
    labels::Issue,
    model::{Item, Kind, Outline, Paragraph, Result, paragraphs},
    ooxml::dom::Node,
    segments::{Everywhere, Segment, Segments},
    tags::{TagKind, Tags, UPPER},
    template::{Manifest, SheetSpec, Template},
};

/// Variant of a field that becomes a number or date when its value looks like one in the format of the cell.
pub const NUMBER: &str = "so";

pub fn build(sample: &[u8], compiled: &Compiled) -> Result<(Template, Vec<Issue>)> {
    let XlsxFile { workbook, outline } = XlsxFile::open(sample)?;
    let mut texts = String::new();
    for paragraph in outline
        .parts
        .iter()
        .flat_map(|part| paragraphs(&part.items))
    {
        for text in [Some(&paragraph.text), paragraph.formula.as_ref()] {
            texts.extend(text.into_iter().flat_map(|text| [text, "\n"]));
        }
    }
    let everywhere = compiled.fields.iter();
    let everywhere =
        everywhere.filter_map(|field| Some((field.name.as_str(), field.everywhere.as_deref()?)));
    let mut builder = Builder {
        tags: Tags::for_sample(&texts)?,
        everywhere: Everywhere::new(everywhere),
        names: workbook
            .sheets
            .iter()
            .map(|sheet| sheet.name.clone())
            .collect(),
        repeats: row_repeats(compiled),
        dropped: dropped(compiled),
        issues: Vec::new(),
        workbook,
        compiled,
    };
    let manifest = builder.run(&outline)?;
    let template = Template {
        file: builder.workbook.save()?,
        manifest,
    };
    Ok((template, builder.issues))
}

struct Builder<'c, 'a> {
    workbook: Workbook,
    compiled: &'c Compiled<'a>,
    tags: Tags,
    everywhere: Everywhere,
    /// Names of the sheets in the sample.
    names: Vec<String>,
    /// Repeats over rows, outer ones before inner ones.
    repeats: Vec<RowRepeat>,
    dropped: Dropped,
    issues: Vec<Issue>,
}

/// A repeat over rows of one sheet, in row numbers.
struct RowRepeat {
    /// Index in `Compiled::repeats`.
    index: usize,
    sheet: usize,
    region: (u32, u32),
    example: (u32, u32),
}

/// What is not part of the template.
#[derive(Default)]
struct Dropped {
    sheets: HashSet<usize>,
    rows: BTreeSet<(usize, u32)>,
}

fn row_repeats(compiled: &Compiled) -> Vec<RowRepeat> {
    let mut out = Vec::new();
    for (index, repeat) in compiled.repeats.iter().enumerate() {
        if let Item::Row(_) = repeat.example.first() {
            let (sheet, region) = rows_of(&repeat.region);
            let (_, example) = rows_of(&repeat.example);
            out.push(RowRepeat {
                index,
                sheet,
                region,
                example,
            });
        }
    }
    out
}

fn dropped(compiled: &Compiled) -> Dropped {
    let mut out = Dropped::default();
    let mut drop = |item: &Item| {
        let (sheet, place) = place_of(item.id());
        match item {
            Item::Table(_) => drop(out.sheets.insert(sheet)),
            Item::Row(_) => {
                let row = place.parse().expect("ids of rows end with a number");
                out.rows.insert((sheet, row));
            }
            Item::Paragraph(_) => {}
        }
    };
    for repeat in &compiled.repeats {
        let example = repeat.example.from..=repeat.example.to;
        let others =
            (repeat.region.from..=repeat.region.to).filter(|index| !example.contains(index));
        others.for_each(|index| drop(&repeat.region.siblings[index]));
    }
    compiled
        .removed
        .iter()
        .flat_map(Range::items)
        .for_each(drop);
    out
}

fn rows_of(range: &Range) -> (usize, (u32, u32)) {
    let row = |item: &Item| {
        let (sheet, row) = place_of(item.id());
        (sheet, row.parse().expect("ids of rows end with a number"))
    };
    let (sheet, from) = row(range.first());
    (sheet, (from, row(range.last()).1))
}

fn within(range: (u32, u32), row: u32) -> bool {
    (range.0..=range.1).contains(&row)
}

impl Builder<'_, '_> {
    fn run(&mut self, outline: &Outline) -> Result<Manifest> {
        let compiled = self.compiled;
        let mut manifest = Manifest::new(compiled, Kind::Xlsx, self.tags.delimiters.clone());
        for paragraph in outline
            .parts
            .iter()
            .flat_map(|part| paragraphs(&part.items))
        {
            if let Some(segments) = compiled.segments.get(paragraph.id.as_str())
                && segments.has_field()
            {
                self.fill_cell(paragraph, segments);
            }
        }
        for sheet in 0..self.names.len() {
            self.fill_outside(sheet)?;
            self.drop_drawings(sheet)?;
        }
        self.find_crossing_merges();
        let plan = self.plan(&mut manifest);
        for (index, columns) in self.merged_columns() {
            if let Some(spec) = manifest.repeat(&compiled.repeats[index].name) {
                spec.merged.extend(columns);
            }
        }
        for repeat in &self.repeats {
            if let Some(spec) = manifest.repeat(&compiled.repeats[repeat.index].name) {
                spec.restarts |= self.restarts(repeat);
            }
        }
        // Tags are inserted at the very start and end, so inner repeats go first.
        for index in (0..self.repeats.len()).rev() {
            self.wrap_rows(index);
        }
        let references = References {
            plan: &plan,
            names: &self.names,
            repeats: &self.repeats,
            stand_ins: self.stand_ins(),
        };
        arrange(&mut self.workbook, &plan, &|reference, place| {
            references.translate(reference, place)
        })?;
        Ok(manifest)
    }

    fn tag(&self, segment: &Segment, variant: &str) -> String {
        match segment {
            Segment::Text(text) => text.clone(),
            Segment::Field { name, upper: true } => self.tags.write(TagKind::Field, name, UPPER),
            Segment::Field { name, .. } => self.tags.write(TagKind::Field, name, variant),
        }
    }

    fn with_tags(&self, segments: &[Segment]) -> String {
        segments
            .iter()
            .map(|segment| self.tag(segment, ""))
            .collect()
    }

    fn fill_cell(&mut self, paragraph: &Paragraph, segments: &Segments) {
        let (sheet, place) = place_of(&paragraph.id);
        let Some(Area {
            columns: Some((column, _)),
            rows: Some((row, _)),
        }) = Area::parse(place)
        else {
            return;
        };
        let root = self.workbook.sheets[sheet].root;
        let cell = self.workbook.cell_at(root, column, row);
        let dom = &self.workbook.package.dom;
        if let Some(content) = dom.child(cell, "is") {
            let found = segments.read(&paragraph.text);
            let found = found.expect("labels were checked against the same text");
            for value in found.into_iter().rev() {
                let text = self.tag(&segments.list[value.segment], "");
                let dom = &mut self.workbook.package.dom;
                replace_range(dom, content, value.start, value.end, &text);
            }
        } else {
            // Numbers, dates, formulas and blank cells.
            let words = matches!(dom.attr(cell, "t"), Some("str" | "e"));
            let whole = segments.only_field().is_some();
            let variant = if whole && !words { NUMBER } else { "" };
            let list = segments.list.iter();
            let text: String = list.map(|segment| self.tag(segment, variant)).collect();
            let dom = &mut self.workbook.package.dom;
            let content = text_of_cell(dom, cell);
            replace_range(dom, content, 0, 0, &text);
        }
        // Links to web pages and files belong to the old value.
        let dom = &mut self.workbook.package.dom;
        for link in dom.find(root, &["hyperlink"]) {
            let area = dom.attr(link, "ref").and_then(Area::parse);
            if dom.link_name(link).is_some() && area.is_some_and(|area| area.contains(column, row))
            {
                dom.detach(link);
            }
        }
    }

    /// Headers, footers, text boxes and charts, and texts that are not visible right away.
    fn fill_outside(&mut self, index: usize) -> Result<()> {
        let sheet = self.workbook.sheets[index].clone();
        let removed: HashSet<&str> = {
            let items = self.compiled.removed.iter().flat_map(Range::items);
            items.map(Item::id).collect()
        };
        for text in outside::texts(&mut self.workbook.package, &sheet)?
            .into_iter()
            .rev()
        {
            let id = format!("s{}!{}", index + 1, text.name);
            let segments = self.compiled.segments.get(id.as_str());
            if removed.contains(id.as_str()) {
                text.replace(&mut self.workbook.package.dom, 0, text.text.len(), "");
            } else if let Some(segments) = segments.filter(|segments| segments.has_field()) {
                let found = segments.read(&text.text);
                let found = found.expect("labels were checked against the same text");
                for value in found.into_iter().rev() {
                    let tag = self.tag(&segments.list[value.segment], "");
                    let dom = &mut self.workbook.package.dom;
                    text.replace(dom, value.start, value.end, &tag);
                }
            }
        }
        for (node, name) in outside::attributes(&mut self.workbook.package, &sheet)? {
            let dom = &self.workbook.package.dom;
            let parts = self
                .everywhere
                .split(dom.attr(node, name).unwrap_or_default());
            if parts.iter().any(Segment::is_field) {
                let text = self.with_tags(&parts);
                self.workbook.package.dom.set_attr(node, name, text);
            }
        }
        for formula in outside::formulas(&self.workbook.package.dom, sheet.root) {
            let old = self.workbook.package.dom.text(formula);
            let new = edit_texts(&old, |text| self.with_tags(&self.everywhere.split(text)));
            if new != old {
                self.workbook.package.dom.set_text(formula, &new);
            }
        }
        Ok(())
    }

    /// Pictures next to repeated rows belong to the old content.
    fn drop_drawings(&mut self, index: usize) -> Result<()> {
        let part = self.workbook.sheets[index].part.clone();
        let mut found = BTreeSet::new();
        for (_, drawing) in self.workbook.package.related_roots(&part, "drawing")? {
            let dom = &mut self.workbook.package.dom;
            for anchor in dom.children(drawing) {
                let row = dom.path(anchor, &["from", "row"]).map(|row| dom.text(row));
                let Some(row) = row.and_then(|row| row.trim().parse::<u32>().ok()) else {
                    continue;
                };
                // Here rows are counted from 0.
                let row = row + 1;
                let repeated =
                    |repeat: &RowRepeat| repeat.sheet == index && within(repeat.region, row);
                if self.repeats.iter().any(repeated) || self.dropped.rows.contains(&(index, row)) {
                    dom.detach(anchor);
                    found.insert(row);
                }
            }
        }
        if !found.is_empty() && !self.dropped.sheets.contains(&index) {
            let list: Vec<String> = found.iter().take(8).map(u32::to_string).collect();
            let more = if found.len() > 8 { "…" } else { "" };
            let message = format!(
                "Hình ở dòng {}{more} của trang tính \"{}\" nằm trong phần lặp hoặc phần bỏ đi nên không có trong template.",
                list.join(", "),
                self.names[index]
            );
            self.issues
                .push(Issue::warning(Some(&format!("s{}", index + 1)), message));
        }
        Ok(())
    }

    /// The sheets and rows that stay, and the names of the sheets.
    fn plan(&self, manifest: &mut Manifest) -> Plan {
        let mut plan = Plan::default();
        let mut taken = HashSet::new();
        for (index, source) in self.names.iter().enumerate() {
            if self.dropped.sheets.contains(&index) {
                continue;
            }
            let segments = self
                .compiled
                .segments
                .get(format!("s{}!tab", index + 1).as_str());
            let name = segments.map_or(source.clone(), |segments| self.with_tags(&segments.list));
            let field = segments.and_then(|segments| self.compiled.field(segments.names().next()?));
            // Whoever opens the template should see what the name will be.
            let fits = tab_name(&name, &mut HashSet::new()) == name;
            let visible = field.filter(|_| !fits).map_or(&name, |field| &field.label);
            let tab = tab_name(visible, &mut taken);
            let inside = |range: &Range| {
                let ends = [range.first(), range.last()].map(|item| place_of(item.id()).0);
                matches!(range.first(), Item::Table(_)) && (ends[0]..=ends[1]).contains(&index)
            };
            let repeats = self.compiled.repeats.iter();
            let repeat = repeats.rev().find(|repeat| inside(&repeat.example));
            manifest.sheets.push(SheetSpec {
                tab: tab.clone(),
                name,
                repeat: repeat.map(|repeat| repeat.name.clone()),
            });
            let rows = self
                .dropped
                .rows
                .iter()
                .filter(|(sheet, _)| *sheet == index);
            plan.sheets.push(SheetPlan {
                source: source.clone(),
                name: tab,
                path: Path::new(),
                layout: Layout::without(ranges(rows.map(|&(_, row)| row))),
            });
        }
        plan
    }

    /// Merged cells that reach into a repeat but end in the middle of it: probably the repeat starts or ends elsewhere.
    fn find_crossing_merges(&mut self) {
        for repeat in &self.repeats {
            let (first, last) = repeat.region;
            let crosses = |area: &Area| {
                let (top, bottom) = area.all_rows();
                let from_above = top < first && (first..last).contains(&bottom);
                let from_below = bottom > last && (first + 1..=last).contains(&top);
                from_above || from_below
            };
            let sheet = self.workbook.sheets[repeat.sheet].root;
            let areas = merged(&self.workbook.package.dom, sheet);
            if let Some(area) = areas.iter().find(|area| crosses(area)) {
                let sheet = repeat.sheet + 1;
                let message = format!(
                    "Ô gộp {area} ở trang tính \"{}\" nằm vắt qua mép của phần lặp \"{}\" (s{sheet}!{first}–s{sheet}!{last}). Hãy kiểm tra lại dòng đầu và dòng cuối của phần lặp.",
                    self.names[repeat.sheet], self.compiled.repeats[repeat.index].name
                );
                let id = format!("s{sheet}!{first}");
                self.issues.push(Issue::warning(Some(&id), message));
            }
        }
    }

    /// Cells merged across several instances of a repeat, e.g. one screen for three test cases. New documents merge
    /// them again when neighbours have the same value.
    fn merged_columns(&self) -> Vec<(usize, Vec<String>)> {
        let mut out: Vec<(usize, Vec<String>)> = Vec::new();
        for (index, sheet) in self.workbook.sheets.iter().enumerate() {
            for area in merged(&self.workbook.package.dom, sheet.root) {
                let (top, bottom) = area.all_rows();
                let around = |repeat: &&RowRepeat| {
                    repeat.sheet == index
                        && within(repeat.region, top)
                        && within(repeat.region, bottom)
                };
                let Some(repeat) = self.repeats.iter().rev().find(around) else {
                    continue;
                };
                let (from, to) = repeat.example;
                let inside = from <= top && bottom <= to;
                let overlaps = top <= to && from <= bottom;
                if top == bottom || inside || !(overlaps || bottom - top > to - from) {
                    continue;
                }
                let columns = Area { rows: None, ..area }.to_string();
                match out.iter_mut().find(|(index, _)| *index == repeat.index) {
                    Some((_, list)) if list.contains(&columns) => {}
                    Some((_, list)) => list.push(columns),
                    None => out.push((repeat.index, vec![columns])),
                }
            }
        }
        for (_, list) in &mut out {
            list.sort_by_key(|columns| Area::parse(columns).and_then(|area| area.columns));
        }
        out
    }

    /// Whether running numbers such as `MAX(A$9:A9)+1` start again in every instance of a repeat. One instance alone
    /// cannot tell, but the formulas of the others can.
    fn restarts(&self, repeat: &RowRepeat) -> bool {
        let sheet = &self.workbook.sheets[repeat.sheet];
        let dom = &self.workbook.package.dom;
        // The fixed ends of ranges, by column and place in the formula.
        let mut starts: HashMap<(u32, usize), Vec<(bool, u32)>> = HashMap::new();
        for Placed { column, row, cell } in all_cells(dom, sheet.root) {
            let Some(formula) = dom.child(cell, "f").filter(|_| within(repeat.region, row)) else {
                continue;
            };
            let inside = within(repeat.example, row);
            for (index, token) in tokens(&dom.text(formula)).into_iter().enumerate() {
                if let Token::Reference(Reference {
                    from:
                        Some(Corner {
                            row: Some(from), ..
                        }),
                    to: Some(Corner { row: Some(to), .. }),
                    ..
                }) = token
                    && from.fixed != to.fixed
                {
                    let fixed = if from.fixed { from } else { to };
                    let starts = starts.entry((column, index)).or_default();
                    starts.push((inside, fixed.at));
                }
            }
        }
        // An end within the example, in formulas elsewhere: the numbers go on.
        let mut votes = 0;
        for starts in starts.into_values() {
            let own = |(inside, at): &(bool, u32)| *inside && within(repeat.example, *at);
            if starts.iter().any(own) {
                for (_, at) in starts.into_iter().filter(|(inside, _)| !inside) {
                    votes += if within(repeat.example, at) { -1 } else { 1 };
                }
            }
        }
        votes > 0
    }

    /// Puts the tags of a repeat into the first and last row of its example.
    fn wrap_rows(&mut self, index: usize) {
        let RowRepeat {
            index,
            sheet,
            example: (from, to),
            ..
        } = self.repeats[index];
        let left = |row: &u32| !self.dropped.rows.contains(&(sheet, *row));
        let (Some(first), Some(last)) = ((from..=to).find(left), (from..=to).rfind(left)) else {
            return;
        };
        let name = &self.compiled.repeats[index].name;
        for (kind, row) in [(TagKind::Open, first), (TagKind::Close, last)] {
            let tag = self.tags.write(kind, name, "");
            let cell = self.free_cell(sheet, row, kind == TagKind::Open);
            let dom = &mut self.workbook.package.dom;
            let content = text_of_cell(dom, cell);
            let at = if kind == TagKind::Open {
                0
            } else {
                read_text(dom, content).len()
            };
            replace_range(dom, content, at, at, &tag);
        }
    }

    /// The first or last cell of a row that can hold a tag: visible, and neither a formula nor a number.
    fn free_cell(&mut self, sheet: usize, row: u32, first: bool) -> Node {
        let root = self.workbook.sheets[sheet].root;
        let dom = &self.workbook.package.dom;
        let line = rows(dom, root)
            .into_iter()
            .find(|&(number, _)| number == row);
        let line = line.map_or(Vec::new(), |(_, line)| cells(dom, line));
        let filled = |cell: Node| !dom.children(cell).is_empty();
        let used = || {
            line.iter()
                .filter(|(_, cell)| filled(*cell))
                .map(|&(column, _)| column)
        };
        let (left, right) = (used().min().unwrap_or(1), used().max().unwrap_or(1));
        let merged = merged(dom, root);
        let free = |column: &u32| {
            let cell = line.iter().find(|(other, _)| other == column);
            let covered = |area: &Area| {
                let corner =
                    area.columns.map(|(left, _)| left) == Some(*column) && area.all_rows().0 == row;
                area.contains(*column, row) && !corner
            };
            cell.is_none_or(|&(_, cell)| dom.child(cell, "is").is_some() || !filled(cell))
                && !merged.iter().any(covered)
        };
        let column = if first {
            (left..=right).find(free)
        } else {
            (left..=right).rfind(free)
        };
        let column = column.unwrap_or(right + 1);
        self.workbook.cell_at(root, column, row)
    }

    /// For every sheet of the sample: the sheet in the template that has its content.
    fn stand_ins(&self) -> Vec<Option<usize>> {
        let kept: Vec<usize> = (0..self.names.len())
            .filter(|index| !self.dropped.sheets.contains(index))
            .collect();
        let stand_in = |mut index: usize| {
            for repeat in &self.compiled.repeats {
                let ends =
                    |range: &Range| [range.first(), range.last()].map(|item| place_of(item.id()).0);
                let ([start, end], [from, to]) = (ends(&repeat.region), ends(&repeat.example));
                let sheets = matches!(repeat.example.first(), Item::Table(_));
                if sheets && (start..=end).contains(&index) && !(from..=to).contains(&index) {
                    index = from + (index - start) % (to - from + 1);
                }
            }
            kept.iter().position(|&other| other == index)
        };
        (0..self.names.len()).map(stand_in).collect()
    }
}

/// Joins neighbouring numbers: 3, 4, 5, 9 → (3, 5), (9, 9).
fn ranges(numbers: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for number in numbers {
        match out.last_mut() {
            Some((_, end)) if *end + 1 == number => *end = number,
            _ => out.push((number, number)),
        }
    }
    out
}

/// A name that Excel accepts for a sheet and that no other sheet has.
pub fn tab_name(text: &str, taken: &mut HashSet<String>) -> String {
    const LONGEST: usize = 31;
    let allowed = |char: char| {
        if matches!(char, '[' | ']' | ':' | '*' | '?' | '/' | '\\') || char.is_control() {
            ' '
        } else {
            char
        }
    };
    let text: String = text.chars().map(allowed).collect();
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.trim_matches(['\'', ' ']);
    let words = if words.is_empty() { "Trang" } else { words };
    // Excel keeps this name for itself.
    taken.insert("history".into());
    let cut = |length: usize| {
        let mut out = String::new();
        for char in words.chars() {
            if out.encode_utf16().count() + char.len_utf16() > length {
                // Better a word less than half a word.
                let end = out
                    .rfind(' ')
                    .filter(|end| char != ' ' && end * 2 > out.len());
                out.truncate(end.unwrap_or(out.len()));
                break;
            }
            out.push(char);
        }
        out.trim_end_matches(['\'', ' ']).to_string()
    };
    let numbered = (2..).map(|number| {
        let number = format!(" ({number})");
        cut(LONGEST - number.len()) + &number
    });
    std::iter::once(cut(LONGEST))
        .chain(numbered)
        .find(|name| taken.insert(name.to_lowercase()))
        .expect("there are more numbers than sheets")
}

/// Finds the new places of references once the other instances of repeats are gone.
struct References<'r> {
    plan: &'r Plan,
    /// Names of the sheets in the sample.
    names: &'r [String],
    repeats: &'r [RowRepeat],
    /// For every sheet of the sample: index in the plan.
    stand_ins: Vec<Option<usize>>,
}

impl References<'_> {
    fn translate(&self, mut reference: Reference, place: Place) -> Option<Reference> {
        let find = |name: &str| {
            let index = self.names.iter().position(|other| same_name(other, name))?;
            Some(&self.plan.sheets[self.stand_ins[index]?])
        };
        let sheet = match &reference.sheet {
            None => self.plan.sheets.get(place.sheet)?,
            Some(name) => match name.split_once(':') {
                Some((first, last)) => {
                    let names = [find(first)?, find(last)?].map(|sheet| sheet.name.as_str());
                    reference.sheet = Some(names.join(":"));
                    return Some(reference);
                }
                None => {
                    let sheet = find(name)?;
                    reference.sheet = Some(sheet.name.clone());
                    sheet
                }
            },
        };
        fn row(corner: Option<&mut Corner>) -> Option<&mut Line> {
            corner?.row.as_mut()
        }
        let Some(from) = row(reference.from.as_mut()) else {
            return Some(reference);
        };
        let layout = &sheet.layout;
        if let Some(to) = row(reference.to.as_mut()) {
            let (first, last) = (layout.first(from.at), layout.last(to.at));
            if first <= last {
                (from.at, to.at) = (first, if to.at == MAX_ROW { MAX_ROW } else { last });
                return Some(reference);
            }
            to.at = self.stand_in(sheet, *to, place)?;
        } else if layout.is_left(from.at) {
            from.at = layout.first(from.at);
            return Some(reference);
        }
        from.at = self.stand_in(sheet, *from, place)?;
        Some(reference)
    }

    /// The row of the template that takes the place of a dropped one.
    fn stand_in(&self, sheet: &SheetPlan, line: Line, place: Place) -> Option<u32> {
        let index = self.names.iter().position(|name| *name == sheet.source)?;
        let repeats = || self.repeats.iter().filter(|repeat| repeat.sheet == index);
        if let Some((old, new)) = place.row
            && !line.fixed
            && self.plan.sheets[place.sheet].source == sheet.source
            && repeats().any(|repeat| within(repeat.region, old) && within(repeat.region, line.at))
        {
            // For a formula in the example, the row above stays the row above.
            return moved(new, i64::from(line.at) - i64::from(old), MAX_ROW);
        }
        let mut row = line.at;
        for RowRepeat {
            region, example, ..
        } in repeats()
        {
            if within(*region, row) && !within(*example, row) {
                row = example.0 + (row - region.0) % (example.1 - example.0 + 1);
            }
        }
        sheet.layout.is_left(row).then(|| sheet.layout.first(row))
    }
}
