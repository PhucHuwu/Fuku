//! Where the rows and sheets of a workbook go when some are dropped and others repeated.

use super::formula::{Line, MAX_ROW, Reference};

/// The copies around a row or sheet, outermost first: which repeat, and which of its copies.
pub type Path = Vec<(usize, usize)>;

/// New arrangement of the rows of one sheet. Rows that are not mentioned keep their order.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// In order and without overlaps.
    changes: Vec<Change>,
}

#[derive(Clone, Debug)]
struct Change {
    from: u32,
    to: u32,
    repeat: usize,
    /// None when the rows are dropped.
    copies: Vec<Layout>,
    /// Where each copy starts, counted from the first one. One more than there are copies.
    starts: Vec<u32>,
}

impl Layout {
    pub fn without(rows: impl IntoIterator<Item = (u32, u32)>) -> Self {
        let mut layout = Self::default();
        for (from, to) in rows {
            layout.add(from, to, 0, Vec::new());
        }
        layout
    }

    /// Replaces the rows by copies, each with an arrangement of its own.
    pub fn repeat(&mut self, repeat: usize, from: u32, to: u32, copies: Vec<Layout>) {
        self.add(from, to, repeat, copies);
    }

    fn add(&mut self, from: u32, to: u32, repeat: usize, copies: Vec<Layout>) {
        let mut starts = vec![0];
        for copy in &copies {
            starts.push(starts[starts.len() - 1] + copy.height(to - from + 1));
        }
        let index = self.changes.partition_point(|change| change.from < from);
        let change = Change {
            from,
            to,
            repeat,
            copies,
            starts,
        };
        self.changes.insert(index, change);
    }

    fn height(&self, rows: u32) -> u32 {
        let change =
            |height, change: &Change| height + change.height() - (change.to - change.from + 1);
        self.changes.iter().fold(rows, change)
    }

    /// The new place of a row. For a dropped row: where the next remaining row is, and false.
    fn locate(&self, row: u32, pick: &mut dyn FnMut(&Change) -> usize) -> (u32, bool) {
        self.locate_from(1, row, pick)
    }

    fn locate_from(
        &self,
        start: u32,
        row: u32,
        pick: &mut dyn FnMut(&Change) -> usize,
    ) -> (u32, bool) {
        // Next row of the old and of the new arrangement.
        let (mut old, mut new) = (start, start);
        for change in &self.changes {
            if row < change.from {
                break;
            }
            new += change.from - old;
            if row <= change.to {
                if change.copies.is_empty() {
                    return (new, false);
                }
                let copy = pick(change);
                let (at, left) = change.copies[copy].locate_from(change.from, row, pick);
                return (new + change.starts[copy] + at - change.from, left);
            }
            new += change.height();
            old = change.to + 1;
        }
        (new + row - old, true)
    }

    /// First place of a row. A dropped row gives the next one that is left.
    pub fn first(&self, row: u32) -> u32 {
        self.locate(row, &mut |_| 0).0
    }

    /// Last place of a row. A dropped row gives the one before, which can be 0.
    pub fn last(&self, row: u32) -> u32 {
        let (at, left) = self.locate(row, &mut |change| change.copies.len() - 1);
        at - u32::from(!left)
    }

    pub fn is_left(&self, row: u32) -> bool {
        self.locate(row, &mut |_| 0).1
    }

    /// Every copy of a block of rows. A block that contains more than one repeat instance grows with the repeat.
    pub fn copies(&self, from: u32, to: u32) -> Vec<Block> {
        let mut out = Vec::new();
        self.collect_copies(1, 0, from, to, &mut Path::new(), &mut out);
        out
    }

    /// `start` is the first row this arrangement is about, `shift` how far that row has moved down,
    /// which is less than nothing below rows that were dropped.
    fn collect_copies(
        &self,
        start: u32,
        shift: i64,
        from: u32,
        to: u32,
        path: &mut Path,
        out: &mut Vec<Block>,
    ) {
        let around =
            |change: &&Change| !change.copies.is_empty() && change.from <= from && to <= change.to;
        if let Some(change) = self.changes.iter().find(around) {
            let (at, _) = self.locate_from(start, change.from, &mut |_| 0);
            for (index, (copy, begin)) in change.copies.iter().zip(&change.starts).enumerate() {
                let shift = shift + i64::from(at + begin) - i64::from(change.from);
                path.push((change.repeat, index));
                copy.collect_copies(change.from, shift, from, to, path, out);
                path.pop();
            }
            return;
        }
        let (first, _) = self.locate_from(start, from, &mut |_| 0);
        let (last, left) = self.locate_from(start, to, &mut |change| change.copies.len() - 1);
        let last = i64::from(last) - i64::from(!left);
        if i64::from(first) <= last {
            let place = |row: i64| u32::try_from(shift + row).expect("rows stay on the sheet");
            out.push(Block {
                from: place(first.into()),
                to: place(last).min(MAX_ROW),
                path: path.clone(),
            });
        }
    }

    /// All rows a block ends up in.
    pub fn areas(&self, from: u32, to: u32) -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = Vec::new();
        for block in self.copies(from, to) {
            match out.last_mut() {
                Some((_, end)) if *end + 1 == block.from => *end = block.to,
                _ => out.push((block.from, block.to)),
            }
        }
        out
    }

    /// The repeats that contain a row, outermost first.
    fn repeats_at(&self, row: u32) -> Vec<usize> {
        let mut out = Vec::new();
        self.locate(row, &mut |change| {
            out.push(change.repeat);
            0
        });
        out
    }

    /// Where a copy of `row` starts, counted from the first copy of the same repeat.
    fn offset(&self, row: Option<u32>, path: &[(usize, usize)], depth: usize) -> u32 {
        let mut level = self;
        for (index, &(repeat, copy)) in path.iter().enumerate() {
            let around = |change: &&Change| {
                change.repeat == repeat
                    && !change.copies.is_empty()
                    && row.is_none_or(|row| change.from <= row && row <= change.to)
            };
            let Some(change) = level.changes.iter().find(around) else {
                return 0;
            };
            if index == depth {
                return change.starts[copy];
            }
            level = &change.copies[copy];
        }
        0
    }
}

impl Change {
    fn height(&self) -> u32 {
        self.starts[self.starts.len() - 1]
    }
}

/// A copy of some rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub from: u32,
    pub to: u32,
    pub path: Path,
}

/// New arrangement of a workbook.
#[derive(Debug, Default)]
pub struct Plan {
    pub sheets: Vec<SheetPlan>,
    /// Repeats with running numbers that start again in every copy.
    pub restarts: Vec<usize>,
}

#[derive(Debug)]
pub struct SheetPlan {
    /// Name before the change.
    pub source: String,
    pub name: String,
    /// The copies of sheets it is in.
    pub path: Path,
    pub layout: Layout,
}

/// The place of a formula.
#[derive(Clone, Copy, Debug)]
pub struct Place<'p> {
    /// Index in `Plan::sheets`.
    pub sheet: usize,
    /// The copies of rows it is in.
    pub path: &'p [(usize, usize)],
    /// Row before and after the change, unless the formula belongs to the whole sheet.
    pub row: Option<(u32, u32)>,
}

impl Plan {
    /// The reference as it has to be written in the new arrangement, unless nothing is left of its target.
    ///
    /// Inside a repeat, references follow the copy they are in, like formulas that are filled down. Ranges such as
    /// `B$5:B9` run from the start of the list to the current row.
    pub fn translate(&self, mut reference: Reference, place: Place) -> Option<Reference> {
        let own = self.sheets.get(place.sheet)?;
        // Copies around the formula that have not been used to pick a sheet.
        let mut path = place.path;
        let sheet = match &reference.sheet {
            None => own,
            Some(name) if same_name(&own.source, name) => {
                reference.sheet = Some(own.name.clone());
                own
            }
            Some(name) if name.contains(':') => {
                let (first, last) = name.split_once(':')?;
                let is = |name| move |sheet: &&SheetPlan| same_name(&sheet.source, name);
                let first = self.sheets.iter().find(is(first))?;
                let last = self.sheets.iter().rfind(is(last))?;
                reference.sheet = Some(format!("{}:{}", first.name, last.name));
                return Some(reference);
            }
            Some(name) => {
                let (sheet, by_row) = self.find_sheet(name, place)?;
                if by_row {
                    path = &path[1..];
                }
                reference.sheet = Some(sheet.name.clone());
                sheet
            }
        };
        let Some(from) = reference
            .from
            .as_mut()
            .and_then(|corner| corner.row.as_mut())
        else {
            return Some(reference);
        };
        let to = reference.to.as_mut().and_then(|corner| corner.row.as_mut());
        if to.is_none() && !sheet.layout.is_left(from.at) {
            return None;
        }
        let rows = (from.at, to.as_ref().map_or(from.at, |to| to.at));
        let finder = RowFinder {
            own,
            sheet,
            place,
            path,
            rows,
            running: to.as_ref().is_some_and(|to| to.fixed != from.fixed),
            restarts: &self.restarts,
        };
        from.at = finder.find(*from, false)?;
        if let Some(to) = to {
            to.at = finder.find(*to, true)?;
            if from.at > to.at {
                return None;
            }
        }
        Some(reference)
    }

    /// Another sheet that a formula means, and whether the row of the formula decided that.
    fn find_sheet(&self, name: &str, place: Place) -> Option<(&SheetPlan, bool)> {
        let found: Vec<&SheetPlan> = self
            .sheets
            .iter()
            .filter(|sheet| same_name(&sheet.source, name))
            .collect();
        // A copy that belongs to the same instances as the formula.
        let own = self.sheets[place.sheet].path.iter().chain(place.path);
        let own: Vec<_> = own.collect();
        let shared =
            |sheet: &SheetPlan| sheet.path.iter().filter(|copy| own.contains(copy)).count();
        let most = found.iter().map(|sheet| shared(sheet)).max()?;
        if most > 0 || found.len() == 1 {
            let sheet = found.into_iter().find(|sheet| shared(sheet) == most)?;
            return Some((sheet, false));
        }
        match place.path.first() {
            // In a list with one row per sheet, each row points to its own sheet.
            Some(&(_, copy)) => Some((*found.get(copy)?, true)),
            None => Some((found[0], false)),
        }
    }
}

/// Finds the new number of the first or last row of a reference.
struct RowFinder<'p> {
    /// The sheet with the formula and the sheet the reference is about.
    own: &'p SheetPlan,
    sheet: &'p SheetPlan,
    place: Place<'p>,
    /// Copies around the formula that can still be used to pick a row.
    path: &'p [(usize, usize)],
    rows: (u32, u32),
    /// The reference is a range with one fixed end.
    running: bool,
    restarts: &'p [usize],
}

impl RowFinder<'_> {
    fn find(&self, line: Line, last: bool) -> Option<u32> {
        let layout = &self.sheet.layout;
        let around = layout.repeats_at(line.at);
        // Copies that the formula is in but the row is not.
        let mut others = self
            .path
            .iter()
            .filter(|copy| !around.contains(&copy.0) && !self.sheet.path.contains(copy));
        let (mut parallel, mut missing) = (false, false);
        let (at, left) = layout.locate(line.at, &mut |change| {
            let count = change.copies.len();
            let edge = if last { count - 1 } else { 0 };
            let same = |(repeat, _): &&(usize, usize)| *repeat == change.repeat;
            let by_row = self.path.iter().find(same);
            if let Some(&(_, copy)) = by_row.or_else(|| self.own.path.iter().find(same)) {
                let one_row = change.from == change.to;
                let list = if by_row.is_some() && line.fixed {
                    one_row || (self.running && !self.restarts.contains(&change.repeat))
                } else {
                    false
                };
                let covered = self.rows.0 <= change.from && change.to <= self.rows.1;
                let whole = covered && !one_row && !self.running;
                return if list || whole {
                    edge
                } else {
                    copy.min(count - 1)
                };
            }
            if line.fixed {
                return edge;
            }
            // Two lists side by side: the third row of one points to the third row of the other.
            let Some(&(_, copy)) = others.next() else {
                return edge;
            };
            parallel = true;
            missing |= copy >= count;
            copy.min(count - 1)
        });
        if missing {
            return None;
        }
        let mut at = at - u32::from(last && !left);
        if !line.fixed && !parallel {
            let row = self.place.row.map(|(old, _)| old);
            let depth = |copy: &(usize, usize)| {
                let mut path = self.place.path.iter();
                path.position(|other| other == copy)
                    .expect("it was taken from there")
            };
            let offsets =
                others.map(|copy| self.own.layout.offset(row, self.place.path, depth(copy)));
            at += offsets.sum::<u32>();
        }
        Some(at)
            .filter(|&at| at <= MAX_ROW || self.rows.1 == MAX_ROW)
            .map(|at| at.min(MAX_ROW))
    }
}

/// Excel ignores case in sheet names.
pub fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::super::formula::edit;
    use super::*;

    const GROUP: usize = 0;
    const CASE: usize = 1;
    const LINE: usize = 2;
    const MODULE: usize = 3;

    /// Rows 5–6 are a group (heading and case); row 6 is repeated inside. Three groups with 2, 1 and 3 cases.
    fn groups() -> Layout {
        let group = |cases| {
            let mut copy = Layout::default();
            copy.repeat(CASE, 6, 6, vec![Layout::default(); cases]);
            copy
        };
        let mut layout = Layout::default();
        layout.repeat(GROUP, 5, 6, [2, 1, 3].map(group).to_vec());
        layout
    }

    fn plan() -> Plan {
        let mut report = Layout::default();
        report.repeat(LINE, 4, 4, vec![Layout::default(); 3]);
        let sheet = |name: &str, layout| SheetPlan {
            source: name.into(),
            name: format!("{name} mới"),
            path: Path::new(),
            layout,
        };
        let module = |copy: usize, name: &str, cases| {
            let mut layout = Layout::default();
            layout.repeat(CASE, 6, 6, vec![Layout::default(); cases]);
            SheetPlan {
                source: name.into(),
                name: format!("{name} {copy}"),
                path: vec![(MODULE, copy)],
                layout,
            }
        };
        Plan {
            restarts: Vec::new(),
            sheets: vec![
                sheet("TC", groups()),
                sheet("Report", report),
                module(0, "Module", 2),
                module(0, "Kết quả", 1),
                module(1, "Module", 3),
                module(1, "Kết quả", 1),
            ],
        }
    }

    #[test]
    fn follows_rows() {
        let layout = groups();
        let places = |row| (layout.first(row), layout.last(row));
        assert_eq!(
            [places(4), places(5), places(6), places(7), places(500)],
            [(4, 4), (5, 10), (6, 13), (14, 14), (507, 507)]
        );
        assert_eq!(layout.areas(5, 5), [(5, 5), (8, 8), (10, 10)]);
        assert_eq!(layout.areas(6, 6), [(6, 7), (9, 9), (11, 13)]);
        assert_eq!(layout.areas(5, 6), [(5, 13)]);
        assert_eq!(layout.areas(2, 6), [(2, 13)]);
        let blocks: Vec<_> = layout
            .copies(5, 6)
            .into_iter()
            .map(|block| (block.from, block.to, block.path))
            .collect();
        let path = |copy| vec![(GROUP, copy)];
        assert_eq!(
            blocks,
            [(5, 7, path(0)), (8, 9, path(1)), (10, 13, path(2))]
        );

        let short = Layout::without([(2, 3), (9, 9)]);
        assert_eq!((short.first(2), short.last(2), short.last(3)), (2, 1, 1));
        assert_eq!(
            (
                short.first(9),
                short.last(9),
                short.is_left(9),
                short.first(10)
            ),
            (7, 6, false, 7)
        );
        assert_eq!(short.areas(2, 3), []);
        assert_eq!(short.areas(1, 9), [(1, 6)]);
        assert_eq!(Layout::without([(1, 2)]).last(2), 0);
    }

    #[test]
    fn follows_repeated_sheets() {
        let plan = plan();
        let write = |formula: &str, sheet, path: &[(usize, usize)]| {
            edit(formula, |reference| {
                let row = None;
                plan.translate(reference, Place { sheet, path, row })
            })
        };
        // The second line of the report is about the second module.
        assert_eq!(write("Module!B3", 1, &[(LINE, 1)]), "'Module 1'!B3");
        assert_eq!(
            write("COUNTA(Module!B6:B6)+A4", 1, &[(LINE, 1)]),
            "COUNTA('Module 1'!B6:B8)+A5"
        );
        assert_eq!(write("Module!B3", 1, &[(LINE, 2)]), "#REF!");
        assert_eq!(write("Module!B3", 1, &[]), "'Module 0'!B3");
        assert_eq!(
            write("SUM(Module:Module!B3)", 1, &[]),
            "SUM('Module 0:Module 1'!B3)"
        );
        // Inside a repeated sheet, and between sheets that are repeated together.
        assert_eq!(
            write("COUNTA(B6:B6)+B7+Module!B7", 4, &[]),
            "COUNTA(B6:B8)+B9+'Module 1'!B9"
        );
        assert_eq!(write("A5+1", 4, &[(CASE, 2)]), "A7+1");
        assert_eq!(write("Module!B7", 5, &[]), "'Module 1'!B9");
    }

    #[test]
    fn links_places_of_the_same_repeat() {
        // Row 4 lists the modules, rows 10–12 describe them, and each has a sheet of its own.
        let mut layout = Layout::default();
        layout.repeat(MODULE, 4, 4, vec![Layout::default(); 3]);
        layout.repeat(MODULE, 10, 12, vec![Layout::default(); 3]);
        let sheet = |name: &str, path, layout| SheetPlan {
            source: if name == "All" { name } else { "Module" }.into(),
            name: name.into(),
            path,
            layout,
        };
        let module = |copy| vec![(MODULE, copy)];
        let plan = Plan {
            restarts: Vec::new(),
            sheets: vec![
                sheet("M_a", module(0), Layout::default()),
                sheet("M_b", module(1), Layout::default()),
                sheet("M_c", module(2), Layout::default()),
                sheet("All", Path::new(), layout),
            ],
        };
        let write = |formula: &str, sheet, path: &[(usize, usize)], row| {
            let row = Some((row, 0));
            edit(formula, |reference| {
                plan.translate(reference, Place { sheet, path, row })
            })
        };
        assert_eq!(write("Module!B3&B11&A2", 3, &module(2), 4), "M_c!B3&B19&A4");
        assert_eq!(
            write("B4&B11&Module!B3&A9", 3, &module(1), 12),
            "B5&B16&M_b!B3&A14"
        );
        assert_eq!(
            write("All!B4&All!B11&All!B$4", 1, &[], 1),
            "All!B5&All!B16&All!B$5"
        );
    }

    #[test]
    fn rewrites_formulas() {
        let mut plan = plan();
        let write_in = |plan: &Plan, formula: &str, sheet, path: &[(usize, usize)]| {
            edit(formula, |reference| {
                let row = None;
                plan.translate(reference, Place { sheet, path, row })
            })
        };
        // In the second case of the third group.
        let case = [(GROUP, 2), (CASE, 1)];
        // Running numbers go through all groups, unless they start again in every group.
        let running = "MAX(A$4:A5)+COUNTA(B$6:B6)+SUM(C$5:C6)+SUM(C6:C$6)";
        assert_eq!(
            write_in(&plan, running, 0, &case),
            "MAX(A$4:A11)+COUNTA(B$6:B12)+SUM(C$5:C12)+SUM(C12:C$13)"
        );
        plan.restarts.push(GROUP);
        assert_eq!(
            write_in(&plan, running, 0, &case),
            "MAX(A$4:A11)+COUNTA(B$11:B12)+SUM(C$10:C12)+SUM(C12:C$13)"
        );
        assert_eq!(
            write_in(&plan, "SUM(C$5:C6)", 0, &[(GROUP, 1), (CASE, 0)]),
            "SUM(C$8:C9)"
        );
        let write =
            |formula: &str, sheet, path: &[(usize, usize)]| write_in(&plan, formula, sheet, path);
        // Outside of repeats: ranges grow, cells point to the first copy.
        assert_eq!(
            write("COUNTIF(F5:F6,1)+F6+F7+B:B", 0, &[]),
            "COUNTIF(F5:F13,1)+F6+F14+B:B"
        );
        assert_eq!(
            write("COUNTIF(TC!F5:F500,1)", 1, &[]),
            "COUNTIF('TC mới'!F5:F507,1)"
        );
        assert_eq!(write("B6&B5&$B$5&$B$2", 0, &case), "B12&B11&$B$10&$B$2");
        assert_eq!(
            write("F6/SUM(F$5:F$6)/SUM(F$6:F$6)", 0, &case),
            "F12/SUM(F$5:F$13)/SUM(F$11:F$13)"
        );
        // In the third line of the report: the second group of the list has one case.
        assert_eq!(write("A4+1+$A$3", 1, &[(LINE, 2)]), "A6+1+$A$3");
        assert_eq!(write("A3+1", 1, &[(LINE, 2)]), "A5+1");
        assert_eq!(
            write("COUNTIF(TC!F6:F6,1)", 1, &[(LINE, 1)]),
            "COUNTIF('TC mới'!F9:F9,1)"
        );
        assert_eq!(
            write("COUNTIF(TC!F$5:F$6,1)", 1, &[(LINE, 1)]),
            "COUNTIF('TC mới'!F$5:F$13,1)"
        );
        // Running totals: the start stays, the end follows.
        assert_eq!(write("SUM(C$4:C4)", 1, &[(LINE, 2)]), "SUM(C$4:C6)");
        // More lines than groups, and a sheet that does not exist any more.
        assert_eq!(write("TC!F6+TC!F$6", 1, &[(LINE, 3)]), "#REF!+'TC mới'!F$6");
        assert_eq!(
            write("Khác!A1+SUM(TC:Report!A1)", 1, &[]),
            "#REF!+SUM('TC mới:Report mới'!A1)"
        );
        assert_eq!(
            write("SUM(A1:A1048576)+SUM(1:1048576)", 0, &[]),
            "SUM(A1:A1048576)+SUM(1:1048576)"
        );
    }
}
