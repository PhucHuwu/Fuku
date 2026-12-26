//! Writes test cases into an Excel file of the company: its cover, its summary, and one sheet for every screen that
//! looks like those of the sample.
//!
//! The file is an old set of tests or an empty form. Its tests only show how groups and cases look.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fmt::Write as _,
    sync::LazyLock,
};

use regex::Regex;
use serde::Serialize;

use super::{
    arrange::{PlacedRow, arrange},
    build::tab_name,
    formula::{Area, MAX_ROW, Reference, Token, copy_to, edit, tokens},
    layout::{Layout, Plan, SheetPlan, same_name},
    text::{clear, replace_range, set_number, text_of_cell},
    workbook::{Sheet, Workbook, cells, column_width, rows},
};
use crate::{
    docx::house::{
        Columns, Facts, Field, Role,
        roles::{self, Says},
    },
    model::{Result, TemplateError, loose},
    ooxml::dom::{Dom, Node},
};

/// Numbers of the repeats in the plan.
const SCREENS: usize = 1;
const LINES: usize = 2;
const CHANGES: usize = 3;
/// Names of columns stand among the first rows.
const DEEPEST_HEAD: usize = 40;
/// Excel folds no deeper.
const DEEPEST_LEVEL: u32 = 7;

/// What a column of a sheet with tests is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Column {
    /// Counts the tests.
    Number,
    Id,
    Title,
    Steps,
    Expected,
    Data,
    Before,
    About,
    Priority,
    Sort,
    Group,
    Note,
}

/// A test. Texts that are not known are empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Case {
    pub id: String,
    pub title: String,
    pub steps: String,
    pub data: String,
    pub expected: String,
    pub before: String,
    /// Ids of requirements.
    pub about: String,
    pub priority: String,
    pub sort: String,
    /// Everything else that is known about it.
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// Its depth, from 1, and its name.
    Group(usize, String),
    Case(Box<Case>),
}

/// The tests of one screen or function. They get a sheet of their own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub name: String,
    /// What the ids of its tests begin with.
    pub code: String,
    pub lines: Vec<Line>,
}

/// A sheet with something else, such as data that all tests use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub name: String,
    /// Whether a row names the columns, and its cells.
    pub rows: Vec<(bool, Vec<String>)>,
}

/// How a row for a group looks in the sample.
#[derive(Clone, Debug, Default)]
struct GroupLook {
    level: u32,
    styles: BTreeMap<u32, String>,
    /// The column with its name, and the last one that the name may reach into.
    from: u32,
    to: u32,
}

/// What the sample shows about sheets with tests.
struct Form {
    /// Its place among the sheets.
    sheet: usize,
    columns: BTreeMap<u32, Column>,
    /// The first row below the names of the columns, and the last one in use.
    first: u32,
    last: u32,
    head: u32,
    /// The test that all others are to look like.
    case: u32,
    case_level: u32,
    /// How groups look, from the outermost one, by how deep they lie in each other.
    groups: BTreeMap<usize, Vec<GroupLook>>,
    /// Looks of a name of a column and of a longer text.
    name: Option<String>,
    text: Option<String>,
}

/// A sheet with one row for each screen.
struct Summary {
    sheet: usize,
    first: u32,
    last: u32,
    /// The row that the others are to look like.
    row: u32,
    /// Columns that hold the name of the sheet.
    tabs: Vec<u32>,
}

/// Something on a cover that says what the document is.
struct Spot {
    cell: Node,
    says: Says,
    old: String,
    /// The part of the text to be replaced.
    from: usize,
    to: usize,
}

/// The table on the cover that tells what has changed.
struct Log {
    sheet: usize,
    columns: Columns,
    /// The columns of the sheet that these are in.
    places: Vec<u32>,
    first: u32,
    last: u32,
}

/// An Excel file of the company.
pub struct Casebook {
    book: Workbook,
    form: Form,
    summaries: Vec<Summary>,
    /// Sheets with old tests. They give way to the new ones.
    old: BTreeSet<usize>,
    spots: Vec<Spot>,
    log: Option<Log>,
}

/// Facts and parts of a history that the file has a place for.
#[derive(Clone, Debug, Default)]
pub struct Needs {
    pub roles: BTreeSet<Role>,
    pub history: BTreeSet<Field>,
}

const NAMES: [(Option<Column>, &str); 12] = [
    (None, r"\b(?:lỗi|bug|defect|ảnh|thực tế|actual)\b"),
    (
        Some(Column::Expected),
        r"mong đợi|kỳ vọng|mong muốn|expected",
    ),
    (Some(Column::Before), r"điều kiện|pre-?condition"),
    (Some(Column::Id), r"\b(?:mã|id|code)\b"),
    (
        Some(Column::About),
        r"yêu cầu|requirement|use case|user story|tham chiếu",
    ),
    (Some(Column::Priority), r"ưu tiên|mức độ|priority|severity"),
    (Some(Column::Data), r"dữ liệu|\bdata\b|\binput\b"),
    (Some(Column::Note), r"ghi chú|\bnotes?\b|\bremarks?\b"),
    (None, r"kết quả|trạng thái|người|ngày|status|result|tester"),
    (
        Some(Column::Steps),
        r"bước|thao tác|\bsteps?\b|\bactions?\b",
    ),
    (
        Some(Column::Title),
        r"mục đích|mục tiêu|tiêu đề|mô tả|nội dung|tình huống|trường hợp|kịch bản|tên|test case|title|summary|description|scenario|purpose|objective",
    ),
    (Some(Column::Sort), r"loại|\btype\b"),
];

/// Whether a column with this name counts the rows.
fn is_number(name: &str) -> bool {
    matches!(name, "stt" | "tt" | "số tt" | "no" | "no." | "#")
}

impl Column {
    fn of(name: &str) -> Option<Self> {
        static ALL: LazyLock<Vec<(Option<Column>, Regex)>> = LazyLock::new(|| {
            NAMES
                .map(|(column, words)| (column, Regex::new(words).unwrap()))
                .into()
        });
        static GROUP: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"nhóm|chức năng|màn hình|module|feature|function|screen").unwrap()
        });
        let name = loose(&name.replace('\n', " "));
        if is_number(&name) {
            return Some(Self::Number);
        }
        let found = ALL.iter().find(|(_, words)| words.is_match(&name));
        match found {
            Some((column, _)) => *column,
            None => GROUP.is_match(&name).then_some(Self::Group),
        }
    }
}

impl Case {
    /// What to write in a column. Facts without a column of their own go where a tester still sees them.
    fn text(&self, column: Column, form: &Form, path: &[String]) -> String {
        let has = |column| form.columns.values().any(|known| *known == column);
        let mut lines = Vec::new();
        match column {
            Column::Number => {}
            Column::Id => return self.id.clone(),
            Column::Title => return self.title.clone(),
            Column::Data => return self.data.clone(),
            Column::Before => return self.before.clone(),
            Column::About => return self.about.clone(),
            Column::Priority => return self.priority.clone(),
            Column::Sort => return self.sort.clone(),
            Column::Expected => return self.expected.clone(),
            Column::Group => return path.join(" > "),
            Column::Steps => {
                if !has(Column::Before) && !self.before.is_empty() {
                    lines.push(format!("Điều kiện: {}", self.before));
                }
                lines.push(self.steps.clone());
                if !has(Column::Data) && !self.data.is_empty() {
                    lines.push(format!("Dữ liệu: {}", self.data));
                }
            }
            Column::Note => {
                if !has(Column::About) && !self.about.is_empty() {
                    lines.push(self.about.clone());
                }
                lines.push(self.note.clone());
            }
        }
        lines.retain(|line| !line.is_empty());
        lines.join("\n")
    }
}

/// The ids of requirements that the tests of a screen are about.
fn requirements(screen: &Screen) -> String {
    let mut found: Vec<&str> = Vec::new();
    for line in &screen.lines {
        let Line::Case(case) = line else { continue };
        for id in case.about.split([',', ';', '\n']).map(str::trim) {
            if !id.is_empty() && !found.contains(&id) {
                found.push(id);
            }
        }
    }
    found.join(", ")
}

/// All screens in one, with their names above their tests.
fn join(screens: &[&Screen]) -> Screen {
    let mut all = Screen::default();
    let names: Vec<&str> = screens.iter().map(|screen| &*screen.name).collect();
    all.name = names.join(", ");
    for screen in screens {
        all.lines.push(Line::Group(1, screen.name.clone()));
        all.lines.extend(screen.lines.iter().map(|line| match line {
            Line::Group(depth, name) => Line::Group(depth + 1, name.clone()),
            case @ Line::Case(_) => case.clone(),
        }));
    }
    all
}

/// The merged areas of a sheet.
fn merges(dom: &Dom, sheet: Node) -> Vec<Area> {
    let areas = dom.find(sheet, &["mergeCell"]).into_iter();
    areas
        .filter_map(|merge| dom.attr(merge, "ref").and_then(Area::parse))
        .collect()
}

/// All cells of a sheet by their row and column.
type Table = BTreeMap<u32, BTreeMap<u32, Node>>;

fn table(dom: &Dom, sheet: Node) -> Table {
    let lines = rows(dom, sheet).into_iter();
    lines
        .map(|(row, node)| (row, cells(dom, node).into_iter().collect()))
        .collect()
}

fn formula(dom: &Dom, cell: Node) -> Option<String> {
    dom.child(cell, "f").map(|formula| dom.text(formula))
}

/// The text of a cell without a formula.
fn said(book: &Workbook, cell: Node) -> String {
    let dom = &book.package.dom;
    if formula(dom, cell).is_some() {
        return String::new();
    }
    book.show(cell)
}

fn styles(dom: &Dom, line: &BTreeMap<u32, Node>) -> BTreeMap<u32, String> {
    let style = |(column, cell): (&u32, &Node)| Some((*column, dom.attr(*cell, "s")?.to_string()));
    line.iter().filter_map(style).collect()
}

fn level(dom: &Dom, row: Node) -> u32 {
    let level = dom.attr(row, "outlineLevel");
    level.and_then(|level| level.parse().ok()).unwrap_or(0)
}

impl Form {
    fn find(book: &Workbook, sheet: usize) -> Option<Self> {
        let dom = &book.package.dom;
        let root = book.sheets[sheet].root;
        let table = table(dom, root);
        let merges = merges(dom, root);
        let (head, first, columns) = table.iter().take(DEEPEST_HEAD).find_map(|(row, line)| {
            let mut columns = BTreeMap::new();
            for (column, cell) in line {
                let found = Column::of(&said(book, *cell));
                if let Some(found) =
                    found.filter(|found| !columns.values().any(|known| known == found))
                {
                    columns.insert(*column, found);
                }
            }
            let has = |column| columns.values().any(|known| *known == column);
            let is = has(Column::Steps)
                && has(Column::Expected)
                && (has(Column::Title) || has(Column::Id));
            let reaches = merges.iter().filter(|area| area.all_rows().0 == *row);
            let last = reaches.map(|area| area.all_rows().1).max().unwrap_or(*row);
            is.then_some((*row, last + 1, columns))
        })?;
        let mut form = Self {
            sheet,
            columns,
            first,
            last: first,
            head,
            case: 0,
            case_level: 0,
            groups: BTreeMap::new(),
            name: None,
            text: None,
        };
        form.learn(book, &table, &merges);
        let look = |row: u32| {
            let cell = table.get(&row)?.get(&form.at(Column::Steps)?)?;
            dom.attr(*cell, "s").map(String::from)
        };
        (form.name, form.text) = (look(form.head), look(form.case));
        Some(form)
    }

    fn at(&self, column: Column) -> Option<u32> {
        let found = self.columns.iter().find(|(_, known)| **known == column);
        found.map(|(at, _)| *at)
    }

    /// Finds out how groups and tests look.
    fn learn(&mut self, book: &Workbook, table: &Table, merges: &[Area]) {
        let dom = &book.package.dom;
        let nodes: HashMap<u32, Node> = rows(dom, book.sheets[self.sheet].root)
            .into_iter()
            .collect();
        let widest = table[&self.head].keys().copied().max().unwrap_or(1);
        let mut cases: Vec<(u32, u32)> = Vec::new();
        let mut above: Vec<(u32, u32)> = Vec::new();
        let mut looks: HashMap<u32, GroupLook> = HashMap::new();
        let mut order: Vec<Option<String>> = Vec::new();
        let folds = nodes
            .iter()
            .any(|(row, node)| *row >= self.first && level(dom, *node) > 0);
        for (&row, line) in table.range(self.first..) {
            self.last = self.last.max(row);
            let text = |column: Column| {
                let cell = self.at(column).and_then(|at| line.get(&at));
                cell.is_some_and(|cell| !said(book, *cell).trim().is_empty())
            };
            if text(Column::Steps) || text(Column::Expected) {
                let depth = level(dom, nodes[&row]);
                if folds {
                    above.retain(|(_, level)| *level < depth);
                }
                cases.push((row, depth));
                let chain: Vec<GroupLook> =
                    above.iter().map(|(row, _)| looks[row].clone()).collect();
                if !chain.is_empty() {
                    self.groups.entry(chain.len()).or_insert(chain);
                }
                continue;
            }
            let id = self.at(Column::Id);
            let filled = line
                .iter()
                .filter(|(_, cell)| !said(book, **cell).trim().is_empty());
            let filled: Vec<u32> = filled.map(|(column, _)| *column).collect();
            // A name can stand in the first column, where the tests have their ids.
            let Some(&from) = filled.iter().find(|at| Some(**at) != id).or(filled.first()) else {
                continue;
            };
            let merged = merges
                .iter()
                .find(|area| area.contains(from, row))
                .and_then(|area| area.columns);
            let look = GroupLook {
                level: level(dom, nodes[&row]),
                styles: styles(dom, line),
                from,
                to: merged.map_or(widest, |(_, to)| to),
            };
            let depth = if folds {
                look.level
            } else {
                // Without folding, groups that look the same are equally deep.
                let own = look.styles.get(&from).cloned();
                let at = order.iter().position(|known| *known == own);
                at.unwrap_or_else(|| {
                    order.push(own);
                    order.len() - 1
                }) as u32
            };
            above.retain(|(_, level)| *level < depth);
            above.push((row, depth));
            looks.insert(row, look);
        }
        // Most tests look like this in most columns.
        let mut usual: HashMap<(u32, String), usize> = HashMap::new();
        for (row, _) in &cases {
            for look in styles(dom, &table[row]) {
                *usual.entry(look).or_default() += 1;
            }
        }
        let tall = |row: u32| {
            let mut areas = merges.iter().filter(|area| {
                let (from, to) = area.all_rows();
                from <= row && row <= to && from < to
            });
            areas.next().is_some()
        };
        let rank = |(row, _): &&(u32, u32)| {
            let common = styles(dom, &table[row]).into_iter();
            let common: usize = common.map(|look| usual[&look]).sum();
            (!tall(*row), common, std::cmp::Reverse(*row))
        };
        if let Some((row, level)) = cases.iter().max_by_key(rank) {
            (self.case, self.case_level) = (*row, *level);
        } else {
            self.case = self.first;
        }
    }

    /// How a group looks when the deepest ones of its sheet lie `most` deep.
    fn group(&self, depth: usize, most: usize) -> GroupLook {
        let fitting = self.groups.range(most..).next();
        let fitting = fitting.or_else(|| self.groups.iter().next_back());
        let Some((_, chain)) = fitting else {
            return GroupLook::default();
        };
        let at = depth.clamp(1, chain.len());
        let look = chain[at - 1].clone();
        GroupLook {
            level: look.level + (depth - at) as u32,
            ..look
        }
    }

    /// Whether the sample folds its groups.
    fn folds(&self) -> bool {
        let mut looks = self.groups.values().flatten();
        self.case_level > 0 || looks.any(|look| look.level > 0)
    }
}

/// The sheets that a formula reads. The empty text stands for its own.
fn read_by(formula: &str) -> Vec<String> {
    let tokens = tokens(formula).into_iter();
    tokens
        .filter_map(|token| match token {
            Token::Reference(Reference { sheet, .. }) => Some(sheet.unwrap_or_default()),
            _ => None,
        })
        .collect()
}

impl Summary {
    /// The sheets that have rows about the sheets with tests, with formulas or with their names.
    fn find(book: &Workbook, old: &BTreeSet<usize>) -> Vec<Self> {
        let dom = &book.package.dom;
        let is_old = |name: &str| {
            let mut sheets = old.iter().map(|at| &book.sheets[*at].name);
            sheets.any(|known| same_name(known, name))
        };
        let others = (0..book.sheets.len()).filter(|at| !old.contains(at));
        let summary = |sheet: usize| {
            let table = table(dom, book.sheets[sheet].root);
            // A history of changes names them, too, but lists changes.
            let lists = Log::find(book, sheet).is_none();
            // How many broken formulas each row has.
            let mut found: Vec<(u32, usize)> = Vec::new();
            for (&row, line) in &table {
                let formulas = line.values().filter_map(|cell| formula(dom, *cell));
                let formulas: Vec<String> = formulas.collect();
                let broken = formulas.iter().filter(|text| text.contains("#REF!"));
                let broken = broken.count();
                let reads = |text: &String| read_by(text).iter().any(|name| is_old(name));
                let named =
                    lists && line.len() > 1 && line.values().any(|cell| is_old(&said(book, *cell)));
                if formulas.iter().any(reads) || broken > 1 || named {
                    found.push((row, broken));
                }
            }
            let row = found.iter().min_by_key(|(row, broken)| (*broken, *row))?.0;
            let named = table[&row].iter();
            let named = named.filter(|(_, cell)| is_old(&said(book, **cell)));
            Some(Self {
                sheet,
                first: found.first()?.0,
                last: found.last()?.0,
                row,
                tabs: named.map(|(column, _)| *column).collect(),
            })
        };
        others.filter_map(summary).collect()
    }
}

/// The text of a cell without the signs around a placeholder and the colon after a label.
fn label(text: &str) -> String {
    let signs = |char: char| matches!(char, '<' | '>' | '[' | ']' | '«' | '»' | ':' | ' ' | '\n');
    loose(text.trim_matches(signs))
}

fn matches(text: &str, words: &'static LazyLock<Regex>) -> bool {
    words.is_match(&label(text))
}

static PERSON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:họ (?:và )?tên|tên|(?:full )?name)\b").unwrap());
static POSITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:chức vụ|chức danh|position|job title)\b").unwrap());
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:ngày|date)\b").unwrap());

fn is_label(text: &str) -> bool {
    Role::of(&label(text)).is_some()
        || matches(text, &PERSON)
        || matches(text, &POSITION)
        || matches(text, &DAY)
}

/// Finds the facts on a sheet above a row.
fn spots(book: &Workbook, sheet: usize, end: u32, cover: bool) -> Vec<Spot> {
    let dom = &book.package.dom;
    let root = book.sheets[sheet].root;
    let merges = merges(dom, root);
    let table = table(dom, root);
    // Cells below a merged one do not show.
    let shows = |column: u32, row: u32| {
        let area = merges.iter().find(|area| area.contains(column, row));
        area.is_none_or(|area| area.columns.unzip().0 == Some(column) && area.all_rows().0 == row)
    };
    let mut found = Vec::new();
    let mut person: Option<(Role, u32)> = None;
    let names_below = |row: u32| {
        let near = table
            .range(row + 1..row + 4)
            .flat_map(|(_, line)| line.values());
        near.into_iter()
            .any(|cell| matches(&said(book, *cell), &PERSON))
    };
    for (&row, line) in &table {
        if row >= end {
            break;
        }
        let line: Vec<(Node, String)> = line
            .iter()
            .filter(|(column, _)| shows(**column, row))
            .map(|(_, cell)| (*cell, book.show(*cell)))
            .filter(|(_, text)| text.trim() != ":")
            .collect();
        let whole = |cell: Node, old: &str, says: Says| Spot {
            cell,
            says,
            old: old.into(),
            from: 0,
            to: old.len(),
        };
        let mut done = 0;
        for (at, (cell, text)) in line.iter().enumerate() {
            if at < done || text.trim().is_empty() {
                continue;
            }
            // The cell beside a label is for its value. It can stand further right when there are empty cells.
            let next = line[at + 1..]
                .iter()
                .position(|(_, text)| !text.trim().is_empty())
                .map(|step| at + 1 + step);
            let ends = |at: &usize| {
                let text = &line[*at].1;
                is_label(text) && !(roles::is_blank(text) && Role::of(&label(text)).is_some())
            };
            let beside = match next {
                Some(next) if !ends(&next) => Some(next),
                Some(next) => (next > at + 1).then_some(at + 1),
                None => (at + 1 < line.len()).then_some(at + 1),
            };
            // A label further right belongs to a table, unless a pair of label and value stands before it.
            let begins = at == done;
            let empty = line[done..at]
                .iter()
                .all(|(_, text)| text.trim().is_empty());
            if !begins && !empty {
                continue;
            }
            let role = Role::of(&label(text));
            let says = match (role, person) {
                (Some(role), _) if role.is_person() && names_below(row) => {
                    person = Some((role, row));
                    continue;
                }
                (_, Some((owner, _))) if matches(text, &PERSON) => Some(Says::This(owner)),
                (_, Some((owner, _))) if matches(text, &DAY) && !owner.signs_later() => {
                    Some(Says::This(Role::Date))
                }
                (_, Some(_)) if matches(text, &DAY) || matches(text, &POSITION) => {
                    Some(Says::Later)
                }
                (Some(role), _) => Some(Says::This(role)),
                _ => None,
            };
            if let Some(says) = says {
                let holds = |at: &usize| !line[*at].1.trim().is_empty();
                // A placeholder with nothing beside it is replaced itself.
                let beside = beside.filter(|at| holds(at) || !roles::is_blank(text));
                let at = match beside {
                    Some(beside) => beside,
                    None if roles::is_blank(text) => at,
                    None => continue,
                };
                let (cell, old) = &line[at];
                found.push(whole(*cell, old, says));
                done = at + 1;
                continue;
            }
            let units = roles::units(&[text.as_str()], None).remove(0);
            let mut labelled = false;
            for (says, place) in units.into_iter().filter_map(|unit| unit.found) {
                labelled = true;
                found.push(Spot {
                    cell: *cell,
                    says,
                    old: text[place.clone()].into(),
                    from: place.start,
                    to: place.end,
                });
            }
            if labelled || !cover || person.is_some() {
                continue;
            }
            let trimmed = text.trim();
            let role = if roles::is_project(trimmed) {
                Role::Project
            } else if roles::is_title(trimmed) && !roles::is_company(trimmed) {
                Role::Title
            } else {
                continue;
            };
            found.push(whole(*cell, text, Says::This(role)));
        }
    }
    found
}

impl Log {
    fn find(book: &Workbook, sheet: usize) -> Option<Self> {
        let dom = &book.package.dom;
        let table = table(dom, book.sheets[sheet].root);
        table.iter().find_map(|(&row, line)| {
            let named = line
                .iter()
                .map(|(column, cell)| (*column, said(book, *cell)));
            let named: Vec<(u32, String)> =
                named.filter(|(_, name)| !name.trim().is_empty()).collect();
            let (places, names): (Vec<u32>, Vec<String>) = named.into_iter().unzip();
            let columns = Columns::of(&names)?;
            let used = |row: &u32| places.iter().any(|at| table[row].contains_key(at));
            let below = (row + 1..).take_while(|row| table.contains_key(row) && used(row));
            Some(Self {
                sheet,
                columns,
                last: below.last().unwrap_or(row + 1),
                places,
                first: row + 1,
            })
        })
    }
}

/// Writes a text into a cell that looks as before.
fn write(book: &mut Workbook, cell: Node, text: &str) {
    let look = book.styles.of(&book.package.dom, cell);
    let dom = &mut book.package.dom;
    clear(dom, cell);
    if text.is_empty() {
        return;
    }
    if let Some(number) = look.format.read(text) {
        set_number(dom, cell, number);
        return;
    }
    let holder = text_of_cell(dom, cell);
    replace_range(dom, holder, 0, 0, text);
    if text.contains('\n') {
        book.styles.wrap(&mut book.package.dom, cell);
    }
}

/// Labels above the names of the columns, and what stands beside them.
#[derive(Clone, Copy, PartialEq)]
enum About {
    Name,
    Code,
    Requirements,
    /// Who ran the old tests, and when.
    Run,
}

impl About {
    fn of(text: &str) -> Option<Self> {
        static CODE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:mã (?:trường hợp|test|ca kiểm thử|chức năng|màn hình|module)|(?:test case|function|module|screen) (?:id|code))").unwrap()
        });
        static NAME: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:tên )?(?:màn hình|chức năng|module|tính năng)|^(?:function|screen|feature|module)(?: name)?$").unwrap()
        });
        static REQUIREMENTS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:mã )?(?:yêu cầu|requirements?|use cases?)\b").unwrap()
        });
        static RUN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:người|ngày|tester|(?:test )?date|(?:tested|executed) (?:by|on))\b")
                .unwrap()
        });
        let text = label(text);
        let all: [(&Regex, Self); 4] = [
            (&CODE, Self::Code),
            (&NAME, Self::Name),
            (&REQUIREMENTS, Self::Requirements),
            (&RUN, Self::Run),
        ];
        let found = all.iter().find(|(words, _)| words.is_match(&text));
        found.map(|(_, about)| *about)
    }
}

impl Casebook {
    pub fn open(data: &[u8]) -> Result<Self> {
        let book = Workbook::open(data)?;
        let forms: Vec<Form> = (0..book.sheets.len())
            .filter_map(|sheet| Form::find(&book, sheet))
            .collect();
        let old: BTreeSet<usize> = forms.iter().map(|form| form.sheet).collect();
        // The one that shows most counts, and one that everybody can see.
        let best = forms.into_iter().max_by_key(|form| {
            let depths = form.groups.keys().next_back().copied().unwrap_or_default();
            let visible = !book.sheets[form.sheet].hidden;
            (visible, form.columns.len(), depths, form.last)
        });
        let Some(form) = best else {
            return Err(TemplateError::new(
                "Không thấy sheet nào có bảng test case. Bảng cần có các cột như mã, mục đích, các bước thực hiện và kết quả mong đợi.",
            ));
        };
        let summaries = Summary::find(&book, &old);
        let kept =
            |at: &usize| !old.contains(at) && summaries.iter().all(|summary| summary.sheet != *at);
        let kept: Vec<usize> = (0..book.sheets.len()).filter(kept).collect();
        let log = kept.iter().find_map(|at| Log::find(&book, *at));
        let mut found: Vec<Spot> = Vec::new();
        for at in kept {
            let end = log.as_ref().filter(|log| log.sheet == at);
            let end = end.map_or(u32::MAX, |log| log.first - 1);
            found.extend(spots(&book, at, end, at == 0));
        }
        // A file without a cover tells above its tests what it is about.
        found.extend(spots(&book, form.sheet, form.head, form.sheet == 0));
        Ok(Self {
            book,
            form,
            summaries,
            old,
            spots: found,
            log,
        })
    }

    pub fn needs(&self) -> Needs {
        let roles = self.spots.iter().filter_map(|spot| match spot.says {
            Says::This(role) => Some(role),
            Says::Later => None,
        });
        Needs {
            roles: roles.collect(),
            history: self
                .log
                .as_ref()
                .map(|log| log.columns.fields())
                .unwrap_or_default(),
        }
    }

    /// The names of its columns for tests that Fuku fills.
    pub fn columns(&self) -> Vec<String> {
        let head = table(
            &self.book.package.dom,
            self.book.sheets[self.form.sheet].root,
        );
        let head = head.get(&self.form.head);
        let cell = |column: &u32| head.and_then(|head| head.get(column));
        let cells = self.form.columns.keys().filter_map(cell);
        cells
            .map(|cell| self.book.show(*cell).replace('\n', " "))
            .collect()
    }

    /// What the tests say that the file has no place for.
    pub fn lost(&self, screens: &[Screen]) -> Vec<Column> {
        let has = |column| self.form.at(column).is_some();
        let lines = screens.iter().flat_map(|screen| &screen.lines);
        let cases: Vec<&Case> = lines
            .filter_map(|line| match line {
                Line::Case(case) => Some(&**case),
                Line::Group(..) => None,
            })
            .collect();
        let said = |part: fn(&Case) -> &String| cases.iter().any(|case| !part(case).is_empty());
        let mut lost = Vec::new();
        for (column, said) in [
            (Column::Id, said(|case| &case.id)),
            (Column::Priority, said(|case| &case.priority)),
            (Column::Sort, said(|case| &case.sort)),
            (
                Column::About,
                said(|case| &case.about) && !has(Column::Note),
            ),
            (Column::Note, said(|case| &case.note)),
        ] {
            if said && !has(column) {
                lost.push(column);
            }
        }
        lost
    }

    pub fn write(mut self, screens: &[Screen], extras: &[Extra], facts: &Facts) -> Result<Vec<u8>> {
        if screens.iter().all(|screen| screen.lines.is_empty()) {
            return Err(TemplateError::new(
                "Tài liệu chưa có test case nào để đưa vào file mẫu.",
            ));
        }
        let screens: Vec<&Screen> = screens
            .iter()
            .filter(|screen| !screen.lines.is_empty())
            .collect();
        // Without a list of sheets, one sheet holds all tests.
        let alone = self.old.len() == 1 && self.summaries.is_empty();
        let joined = (alone && screens.len() > 1).then(|| join(&screens));
        let screens = joined.as_ref().map_or(screens, |joined| vec![joined]);
        self.fill_cover(facts);
        self.unify_summary();
        let (plan, places) = self.plan(&screens, facts, alone);
        let placed = arrange(&mut self.book, &plan, &|reference, place| {
            plan.translate(reference, place)
        })?;
        for (at, screen) in screens.iter().enumerate() {
            self.fill_screen(places.screens[at], &placed[places.screens[at]], screen);
        }
        let names: Vec<String> = places
            .screens
            .iter()
            .map(|at| plan.sheets[*at].name.clone())
            .collect();
        for (at, index) in places.summaries {
            let tabs = std::mem::take(&mut self.summaries[index].tabs);
            self.fill_summary(at, &placed[at], &screens, (&tabs, &names));
        }
        if let Some(at) = places.log {
            self.fill_log(&placed[at], facts);
        }
        let mut taken: HashSet<String> = plan
            .sheets
            .iter()
            .map(|sheet| sheet.name.to_lowercase())
            .collect();
        for extra in extras.iter().filter(|extra| !extra.rows.is_empty()) {
            let name = tab_name(&extra.name, &mut taken);
            self.add_sheet(name, extra)?;
        }
        self.book.save()
    }

    fn fill_cover(&mut self, facts: &Facts) {
        // Later parts of a cell first, so that the earlier ones keep their places.
        let mut spots = std::mem::take(&mut self.spots);
        spots.sort_by_key(|spot| std::cmp::Reverse(spot.from));
        for Spot {
            cell,
            says,
            old,
            from,
            to,
            ..
        } in spots
        {
            let value = match says {
                Says::This(role) => facts.values.get(&role).map(String::as_str),
                Says::Later => None,
            };
            let Some(new) = roles::written(says, &old, value, facts.today) else {
                continue;
            };
            let text = self.book.show(cell);
            if from == 0 && to == text.len() {
                write(&mut self.book, cell, &new);
            } else {
                let dom = &mut self.book.package.dom;
                let holder = text_of_cell(dom, cell);
                replace_range(dom, holder, from, to, &new);
            }
        }
    }

    /// The row of the summary that all others come from has to be about the sheet that all others come from.
    fn unify_summary(&mut self) {
        let names: Vec<String> = self
            .old
            .iter()
            .map(|at| self.book.sheets[*at].name.clone())
            .collect();
        let pattern = self.book.sheets[self.form.sheet].name.clone();
        let dom = &mut self.book.package.dom;
        let mut line = Vec::new();
        for summary in &self.summaries {
            let mut table = table(dom, self.book.sheets[summary.sheet].root);
            line.extend(table.remove(&summary.row).unwrap_or_default().into_values());
        }
        for cell in line {
            let Some(formula) = dom.child(cell, "f") else {
                continue;
            };
            let text = edit(&dom.text(formula), |mut reference| {
                if let Some(sheet) = &mut reference.sheet
                    && names.iter().any(|name| same_name(name, sheet))
                {
                    sheet.clone_from(&pattern);
                }
                Some(reference)
            });
            dom.set_text(formula, &text);
        }
    }

    fn plan(&self, screens: &[&Screen], facts: &Facts, alone: bool) -> (Plan, Places) {
        let mut taken: HashSet<String> = (0..self.book.sheets.len())
            .filter(|at| !self.old.contains(at))
            .map(|at| self.book.sheets[at].name.to_lowercase())
            .collect();
        let mut plan = Plan::default();
        let mut places = Places::default();
        let form = &self.form;
        let begin = self.old.first().copied().unwrap_or_default();
        for (at, sheet) in self.book.sheets.iter().enumerate() {
            if at == begin {
                for (index, screen) in screens.iter().enumerate() {
                    let mut layout = Layout::default();
                    let mut drop = |from: u32, to: u32| {
                        if from <= to {
                            layout.repeat(0, from, to, Vec::new());
                        }
                    };
                    drop(form.first, form.case - 1);
                    drop(form.case + 1, form.last.max(form.case + 1).min(MAX_ROW));
                    let lines = vec![Layout::default(); screen.lines.len()];
                    layout.repeat(LINES, form.case, form.case, lines);
                    places.screens.push(plan.sheets.len());
                    plan.sheets.push(SheetPlan {
                        source: self.book.sheets[form.sheet].name.clone(),
                        name: if alone {
                            self.book.sheets[form.sheet].name.clone()
                        } else {
                            tab_name(&screen.name, &mut taken)
                        },
                        path: vec![(SCREENS, index)],
                        layout,
                    });
                }
            }
            if self.old.contains(&at) {
                continue;
            }
            let mut layout = Layout::default();
            let of_sheet = self.summaries.iter().enumerate();
            if let Some((index, summary)) = of_sheet.clone().find(|(_, one)| one.sheet == at) {
                places.summaries.push((plan.sheets.len(), index));
                if summary.first < summary.row {
                    layout.repeat(0, summary.first, summary.row - 1, Vec::new());
                }
                layout.repeat(
                    SCREENS,
                    summary.row,
                    summary.row,
                    vec![Layout::default(); screens.len()],
                );
                if summary.row < summary.last {
                    layout.repeat(0, summary.row + 1, summary.last, Vec::new());
                }
            }
            if let Some(log) = self.log.as_ref().filter(|log| log.sheet == at) {
                places.log = Some(plan.sheets.len());
                let room = (log.last - log.first + 1) as usize;
                if facts.changes.len() > room {
                    let more = facts.changes.len() - room + 1;
                    layout.repeat(CHANGES, log.last, log.last, vec![Layout::default(); more]);
                }
            }
            plan.sheets.push(SheetPlan {
                source: sheet.name.clone(),
                name: sheet.name.clone(),
                path: Vec::new(),
                layout,
            });
        }
        (plan, places)
    }

    fn fill_screen(&mut self, at: usize, placed: &[PlacedRow], screen: &Screen) {
        let Sheet { root, .. } = self.book.sheets[at];
        self.fill_head(root, screen);
        let start = self.form.first;
        let folds = self.form.folds();
        let depths = screen.lines.iter().map(|line| match line {
            Line::Group(depth, _) => *depth,
            Line::Case(_) => 0,
        });
        let most = depths.max().unwrap_or_default();
        let mut count = 0;
        let mut path: Vec<String> = Vec::new();
        let mut inside = 0;
        let mut deepest = 0;
        let mut merged = Vec::new();
        let rows = placed.iter().filter(|row| row.row >= start);
        for (line, PlacedRow { row, node, .. }) in screen.lines.iter().zip(rows) {
            let dom = &mut self.book.package.dom;
            for name in ["ht", "customHeight", "hidden", "collapsed", "outlineLevel"] {
                dom.remove_attr(*node, name);
            }
            let own: BTreeMap<u32, Node> = cells(dom, *node).into_iter().collect();
            let depth = match line {
                Line::Group(depth, name) => {
                    let depth = (*depth).max(1);
                    path.truncate(depth - 1);
                    path.push(name.clone());
                    let look = self.form.group(depth, most);
                    inside = look.level + 1;
                    self.fill_group(root, *row, &own, &look, name);
                    if look.from < look.to {
                        merged.push(Area {
                            columns: Some((look.from, look.to)),
                            rows: Some((*row, *row)),
                        });
                    }
                    look.level
                }
                Line::Case(case) => {
                    count += 1;
                    self.fill_case(root, *row, &own, case, (&path, count));
                    if path.is_empty() { 0 } else { inside }
                }
            };
            let depth = depth.min(DEEPEST_LEVEL);
            if folds && depth > 0 {
                deepest = deepest.max(depth);
                let dom = &mut self.book.package.dom;
                dom.set_attr(*node, "outlineLevel", depth.to_string());
            }
        }
        let end = placed.iter().map(|row| row.row).max().unwrap_or(start);
        self.count_all(root, end);
        let dom = &mut self.book.package.dom;
        if let Some(format) = dom.child(root, "sheetFormatPr") {
            if deepest > 0 {
                dom.set_attr(format, "outlineLevelRow", deepest.to_string());
            }
            dom.remove_attr(format, "customHeight");
        }
        merge(dom, root, &merged);
    }

    /// Formulas above the tests count all of them, and those that somebody adds below.
    fn count_all(&mut self, root: Node, last: u32) {
        const MORE: u32 = 500;
        let dom = &mut self.book.package.dom;
        let above: Vec<Node> = table(dom, root)
            .range(..self.form.head)
            .flat_map(|(_, line)| line.values().copied())
            .collect();
        for cell in above {
            let Some(formula) = dom.child(cell, "f") else {
                continue;
            };
            let first = self.form.first;
            let text = edit(&dom.text(formula), |mut reference| {
                let own = reference.sheet.is_none();
                let begins = reference.from.and_then(|corner| corner.row);
                let end = reference.to.as_mut().and_then(|corner| corner.row.as_mut());
                if let Some(end) = end.filter(|_| own && begins.is_some_and(|row| row.at >= first))
                {
                    end.at = (last + MORE).min(MAX_ROW);
                }
                Some(reference)
            });
            dom.set_text(formula, &text);
        }
    }

    /// The name and the code of a screen above its tests.
    fn fill_head(&mut self, root: Node, screen: &Screen) {
        let table = table(&self.book.package.dom, root);
        for (_, line) in table.range(..self.form.head) {
            let line: Vec<Node> = line.values().copied().collect();
            for (at, cell) in line.iter().enumerate() {
                let text = said(&self.book, *cell);
                let Some(about) = About::of(&text) else {
                    continue;
                };
                let value = match about {
                    About::Name => screen.name.clone(),
                    About::Code => screen.code.clone(),
                    About::Requirements => requirements(screen),
                    // The author of the tests stands there already.
                    About::Run if Role::of(&label(&text)).is_some() => continue,
                    About::Run => String::new(),
                };
                let beside = line[at + 1..].iter().find(|cell| {
                    let text = self.book.show(**cell);
                    text.trim() != ":"
                });
                let dom = &self.book.package.dom;
                if let Some(cell) = beside.filter(|cell| formula(dom, **cell).is_none()) {
                    write(&mut self.book, *cell, &value);
                }
                break;
            }
        }
    }

    fn fill_group(
        &mut self,
        root: Node,
        row: u32,
        own: &BTreeMap<u32, Node>,
        look: &GroupLook,
        name: &str,
    ) {
        let head: BTreeMap<u32, String>;
        let looks = if look.styles.is_empty() {
            // The sample has no groups. They stand out like the names of the columns.
            let dom = &self.book.package.dom;
            let line = table(dom, root).remove(&self.form.head).unwrap_or_default();
            head = styles(dom, &line);
            &head
        } else {
            &look.styles
        };
        for cell in own.values() {
            clear(&mut self.book.package.dom, *cell);
        }
        for (column, style) in looks {
            let cell = own.get(column).copied();
            let cell = cell.unwrap_or_else(|| self.book.cell_at(root, *column, row));
            self.book.package.dom.set_attr(cell, "s", style.clone());
        }
        let from = look.from.max(1);
        let cell = self.book.cell_at(root, from, row);
        write(&mut self.book, cell, name);
    }

    fn fill_case(
        &mut self,
        root: Node,
        row: u32,
        own: &BTreeMap<u32, Node>,
        case: &Case,
        (path, number): (&[String], usize),
    ) {
        let known: Vec<(u32, String)> = self
            .form
            .columns
            .iter()
            .map(|(at, column)| {
                let text = match column {
                    Column::Number => number.to_string(),
                    column => case.text(*column, &self.form, path),
                };
                (*at, text)
            })
            .collect();
        for (column, cell) in own {
            let dom = &mut self.book.package.dom;
            // What came out in old runs belongs to these. A formula goes on to work.
            if formula(dom, *cell).is_none() && known.iter().all(|(at, _)| at != column) {
                clear(dom, *cell);
            }
        }
        for (column, text) in known {
            let cell = own.get(&column).copied();
            let cell = cell.unwrap_or_else(|| self.book.cell_at(root, column, row));
            write(&mut self.book, cell, &text);
        }
    }

    fn fill_summary(
        &mut self,
        at: usize,
        placed: &[PlacedRow],
        screens: &[&Screen],
        (tabs, sheets): (&[u32], &[String]),
    ) {
        let root = self.book.sheets[at].root;
        let names = self.names_above(root, placed);
        for (index, PlacedRow { node, .. }) in
            placed.iter().filter(|row| !row.path.is_empty()).enumerate()
        {
            let screen = screens[index];
            for (column, cell) in cells(&self.book.package.dom, *node) {
                if formula(&self.book.package.dom, cell).is_some() {
                    continue;
                }
                let name = names.get(&column).map_or("", |name| name);
                let text = match (name, About::of(name)) {
                    _ if tabs.contains(&column) => sheets[index].clone(),
                    (name, _) if is_number(name) => (index + 1).to_string(),
                    (_, Some(About::Name)) => screen.name.clone(),
                    (_, Some(About::Code)) => screen.code.clone(),
                    (_, Some(About::Requirements)) => requirements(screen),
                    _ => String::new(),
                };
                write(&mut self.book, cell, &text);
            }
        }
        self.repair_total(root, placed);
    }

    /// The names of the columns of the summary.
    fn names_above(&self, root: Node, placed: &[PlacedRow]) -> HashMap<u32, String> {
        let first = placed.iter().find(|row| !row.path.is_empty());
        let first = first.map_or(1, |row| row.row);
        let mut names = HashMap::new();
        for (_, line) in table(&self.book.package.dom, root).range(..first) {
            for (column, cell) in line {
                let name = loose(&said(&self.book, *cell));
                if !name.is_empty() {
                    names.insert(*column, name);
                }
            }
        }
        names
    }

    /// Numbers that somebody typed into the line with the totals are those of old tests.
    fn repair_total(&mut self, root: Node, placed: &[PlacedRow]) {
        let Some(last) = placed.iter().rfind(|row| !row.path.is_empty()) else {
            return;
        };
        let dom = &self.book.package.dom;
        let table = table(dom, root);
        let Some(total) = table.get(&(last.row + 1)) else {
            return;
        };
        let sum = total.iter().find_map(|(column, cell)| {
            let text = formula(dom, *cell)?;
            text.to_uppercase()
                .contains("SUM")
                .then_some((*column, text))
        });
        let Some((from, sum)) = sum else { return };
        let mut new = Vec::new();
        for (column, cell) in total {
            let typed = formula(dom, *cell).is_none() && dom.child(*cell, "v").is_some();
            let above = table[&last.row]
                .get(column)
                .and_then(|cell| formula(dom, *cell));
            let Some(above) = above.filter(|_| typed) else {
                continue;
            };
            // A share is worked out from the totals, everything else is added up.
            let text = if read_by(&above).iter().all(String::is_empty) {
                copy_to(&above, 1, 0)
            } else {
                copy_to(&sum, 0, i64::from(*column) - i64::from(from))
            };
            new.push((*cell, text));
        }
        let dom = &mut self.book.package.dom;
        for (cell, text) in new {
            clear(dom, cell);
            let formula = dom.create(cell, "f");
            dom.set_text(formula, &text);
            dom.append(cell, formula);
        }
    }

    fn fill_log(&mut self, placed: &[PlacedRow], facts: &Facts) {
        let log = self.log.take().expect("it has a place in the plan");
        let mut samples = Vec::new();
        let last = log.last as usize + facts.changes.len();
        for (index, PlacedRow { node, .. }) in placed
            .iter()
            .filter(|row| row.row >= log.first && (row.row as usize) <= last)
            .enumerate()
        {
            let own: BTreeMap<u32, Node> =
                cells(&self.book.package.dom, *node).into_iter().collect();
            let own: Vec<Option<Node>> = log.places.iter().map(|at| own.get(at).copied()).collect();
            if index == 0 {
                let show =
                    |cell: &Option<Node>| cell.map_or(String::new(), |cell| self.book.show(cell));
                samples = own.iter().map(show).collect();
            }
            let texts = if index < facts.changes.len() {
                log.columns.write(&facts.changes, index, &samples)
            } else {
                Vec::new()
            };
            for (at, cell) in own.into_iter().enumerate() {
                if let Some(cell) = cell {
                    write(&mut self.book, cell, texts.get(at).map_or("", |text| text));
                }
            }
        }
    }

    /// A plain sheet that looks like those with tests.
    fn add_sheet(&mut self, name: String, extra: &Extra) -> Result<()> {
        const SPACE: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let count = extra
            .rows
            .iter()
            .map(|(_, cells)| cells.len())
            .max()
            .unwrap_or(1);
        let mut xml = format!(r#"<worksheet xmlns="{SPACE}"><cols>"#);
        for column in 0..count {
            let letters = extra.rows.iter().filter_map(|(_, cells)| cells.get(column));
            let longest = letters
                .flat_map(|text| text.lines().map(|line| line.chars().count()))
                .max()
                .unwrap_or_default();
            let width = (longest + 3).clamp(8, 48);
            let _ = write!(
                xml,
                r#"<col min="{0}" max="{0}" width="{width}" customWidth="1"/>"#,
                column + 1
            );
        }
        xml.push_str("</cols><sheetData>");
        for (at, (_, cells)) in extra.rows.iter().enumerate() {
            let _ = write!(xml, r#"<row r="{}">"#, at + 1);
            for column in 0..cells.len() {
                let place = Area {
                    columns: Some((column as u32 + 1, column as u32 + 1)),
                    rows: Some((at as u32 + 1, at as u32 + 1)),
                };
                let _ = write!(xml, r#"<c r="{place}"/>"#);
            }
            xml.push_str("</row>");
        }
        xml.push_str("</sheetData></worksheet>");
        let book = &mut self.book;
        let kind = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
        let part = book
            .package
            .add_part("xl/worksheets/sheet1.xml", kind, xml.into_bytes());
        let link = book.package.relate(&book.main, "worksheet", &part);
        let root = book.package.root(&part)?;
        let dom = &mut book.package.dom;
        let like = book.sheets[0].entry;
        let entry = dom.copy(like);
        let ids = book
            .sheets
            .iter()
            .filter_map(|sheet| dom.attr(sheet.entry, "sheetId")?.parse::<u32>().ok());
        let id = ids.max().unwrap_or_default() + 1;
        let link_name = dom.link_name(entry).expect("every sheet has one");
        dom.set_attr(entry, &link_name, link);
        dom.set_attr(entry, "sheetId", id.to_string());
        dom.set_attr(entry, "name", name.clone());
        dom.remove_attr(entry, "state");
        let last = book.sheets.last().expect("there is one").entry;
        dom.insert_after(entry, last);
        book.sheets.push(Sheet {
            name,
            part,
            entry,
            root,
            hidden: false,
        });
        let nodes = table(&book.package.dom, root);
        for ((head, texts), line) in extra.rows.iter().zip(nodes.into_values()) {
            for (text, cell) in texts.iter().zip(line.into_values()) {
                let style = if *head {
                    &self.form.name
                } else {
                    &self.form.text
                };
                if let Some(style) = style {
                    self.book.package.dom.set_attr(cell, "s", style.clone());
                }
                write(&mut self.book, cell, text);
            }
        }
        Ok(())
    }
}

/// Where the sheets went.
#[derive(Default)]
struct Places {
    screens: Vec<usize>,
    /// With which of them it is.
    summaries: Vec<(usize, usize)>,
    log: Option<usize>,
}

/// Merges areas that are not merged yet.
fn merge(dom: &mut Dom, sheet: Node, areas: &[Area]) {
    if areas.is_empty() {
        return;
    }
    let list = dom.child(sheet, "mergeCells").unwrap_or_else(|| {
        let list = dom.create(sheet, "mergeCells");
        // The order of these is fixed.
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
        ]
        .into_iter()
        .find_map(|name| dom.child(sheet, name))
        .expect("the sheet has rows");
        dom.insert_after(list, before);
        list
    });
    // Tests can have merged cells of their own, which came along with the row.
    let rows: HashSet<(u32, u32)> = areas.iter().map(Area::all_rows).collect();
    for old in dom.children(list) {
        let area = dom.attr(old, "ref").and_then(Area::parse);
        if area.is_some_and(|area| rows.contains(&area.all_rows())) {
            dom.detach(old);
        }
    }
    for area in areas {
        let element = dom.create(list, "mergeCell");
        dom.set_attr(element, "ref", area.to_string());
        dom.append(list, element);
    }
    let count = dom.children(list).len().to_string();
    dom.set_attr(list, "count", count);
}

/// A sheet as people see it before they write the file.
#[derive(Clone, Debug, Serialize)]
pub struct SheetShown {
    pub name: String,
    /// In letters.
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<CellShown>>,
    /// Rows that are not shown.
    pub more: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CellShown {
    pub text: String,
    /// Columns and rows that it takes.
    pub across: u32,
    pub down: u32,
    pub fill: Option<String>,
    pub bold: bool,
    /// Whether Excel works it out.
    pub counted: bool,
}

/// The first rows of all sheets that people can see.
pub fn show(data: &[u8], most: usize) -> Result<Vec<SheetShown>> {
    const WIDEST: u32 = 30;
    let book = Workbook::open(data)?;
    let dom = &book.package.dom;
    let visible = book.sheets.iter().filter(|sheet| !sheet.hidden);
    let sheet = |sheet: &Sheet| {
        let table = table(dom, sheet.root);
        let merges = merges(dom, sheet.root);
        let filled = |cell: &Node| formula(dom, *cell).is_some() || !book.show(*cell).is_empty();
        let used = table
            .values()
            .flat_map(|line| line.iter().filter(|(_, cell)| filled(cell)));
        let width = used
            .map(|(column, _)| *column)
            .max()
            .unwrap_or(1)
            .min(WIDEST);
        let last = table.iter().rfind(|(_, line)| line.values().any(filled));
        let last = last.map_or(0, |(row, _)| *row);
        let mut rows = Vec::new();
        for row in 1..=last.min(most as u32) {
            let mut line = Vec::new();
            for column in 1..=width {
                let area = merges.iter().find(|area| area.contains(column, row));
                let area = area.filter(|area| area.columns.is_some());
                let (left, right) = area
                    .and_then(|area| area.columns)
                    .unwrap_or((column, column));
                let (top, bottom) = area.map_or((row, row), Area::all_rows);
                if (left, top) != (column, row) {
                    continue;
                }
                let mut shown = CellShown {
                    across: right.min(width) - left + 1,
                    down: bottom.min(last) - top + 1,
                    ..CellShown::default()
                };
                if let Some(cell) = table.get(&row).and_then(|line| line.get(&column)) {
                    let look = book.styles.of(dom, *cell);
                    (shown.fill, shown.bold) = (look.fill, look.bold);
                    match formula(dom, *cell) {
                        Some(formula) => {
                            shown.counted = true;
                            shown.text = pointed(&book, &formula).unwrap_or_default();
                        }
                        None => shown.text = book.show(*cell),
                    }
                }
                line.push(shown);
            }
            rows.push(line);
        }
        SheetShown {
            name: sheet.name.clone(),
            widths: (1..=width)
                .map(|column| column_width(dom, sheet.root, column))
                .collect(),
            more: (last as usize).saturating_sub(most),
            rows,
        }
    };
    Ok(visible.map(sheet).collect())
}

/// What a formula says that only takes over a text, such as `='Đăng ký'!D2`.
fn pointed(book: &Workbook, formula: &str) -> Option<String> {
    let [Token::Reference(reference)] = &tokens(formula)[..] else {
        return None;
    };
    let name = reference.sheet.as_ref()?;
    let sheet = book
        .sheets
        .iter()
        .find(|sheet| same_name(&sheet.name, name))?;
    let from = reference.from?;
    let dom = &book.package.dom;
    let row = table(dom, sheet.root).remove(&from.row?.at)?;
    let cell = *row.get(&from.column?.at)?;
    self::formula(dom, cell).is_none().then(|| book.show(cell))
}
