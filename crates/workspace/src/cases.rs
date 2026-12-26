//! What a document holds that other programs keep one by one: test cases, and work such as user stories.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    checks::{ID, kind},
    grid::{Cell, Grid},
    markdown::{Block, Span, plain},
};

/// A test as it stands in a table.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Case {
    pub id: String,
    /// The sheet or the chapter that it stands in.
    pub group: String,
    /// The groups of rows around it, from the outer one on.
    pub path: Vec<String>,
    pub title: String,
    /// What it tests, mostly ids of requirements.
    pub about: String,
    /// What has to be true before it starts.
    pub before: String,
    pub steps: Vec<Step>,
    pub priority: String,
    pub sort: String,
    /// Columns with other names, and what they say.
    pub more: Vec<(String, String)>,
    /// The heading above it, also when `group` comes from a column.
    pub chapter: String,
    /// Its steps as they are written.
    pub told: Step,
}

impl Case {
    /// Where it belongs, from the chapter to the innermost group.
    pub(crate) fn places(&self) -> Vec<String> {
        let chapter = Some(&self.group).filter(|name| !name.is_empty());
        chapter.into_iter().chain(&self.path).cloned().collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Step {
    pub action: String,
    pub data: String,
    pub expected: String,
}

impl Step {
    /// Goes on with what stands in the next row.
    fn add(&mut self, next: &Self) {
        let pairs = [
            (&mut self.action, &next.action),
            (&mut self.data, &next.data),
            (&mut self.expected, &next.expected),
        ];
        for (text, more) in pairs {
            if !text.is_empty() && !more.is_empty() {
                text.push('\n');
            }
            text.push_str(more);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    Epic,
    Story,
    Bug,
}

/// Something to build or to repair: a user story, a requirement or a bug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    /// An epic may have none.
    pub id: String,
    pub work: Work,
    pub title: String,
    /// The epic that it belongs to: its title or its id.
    pub within: String,
    pub priority: String,
    pub body: Vec<Block>,
    pub criteria: Vec<Criterion>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Criterion {
    pub id: String,
    pub text: String,
}

/// What a column of a table is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Number,
    Id,
    Group,
    Title,
    About,
    Before,
    Steps,
    Data,
    Expected,
    Priority,
    Sort,
    /// What came out when it was run. That belongs to a run, not to the test.
    Result,
    Other,
}

const NUMBERS: [&str; 9] = [
    "stt",
    "tt",
    "số",
    "#",
    "no",
    "no.",
    "bước số",
    "step #",
    "step no",
];

/// Parts of the names of columns, separated by commas. The first line that fits counts.
const COLUMNS: [(Column, &str); 10] = [
    (Column::Expected, "mong đợi,kỳ vọng,mong muốn,expected"),
    (Column::Before, "điều kiện,precondition,pre-condition"),
    (
        Column::About,
        "yêu cầu,requirement,use case,user story,tham chiếu,reference",
    ),
    (Column::Priority, "ưu tiên,mức độ,priority,severity"),
    (Column::Data, "dữ liệu,giá trị,data,input"),
    (
        Column::Result,
        "kết quả,trạng thái,thực tế,người,ngày,status,result,actual,tester",
    ),
    (
        Column::Steps,
        "bước,thao tác,hành động,thực hiện,step,action",
    ),
    (Column::Sort, "loại,kỹ thuật,type"),
    (
        Column::Group,
        "nhóm,chức năng,màn hình,module,feature,suite,section,folder",
    ),
    (
        Column::Title,
        "tiêu đề,tên,mô tả,nội dung,mục đích,mục tiêu,kịch bản,tình huống,trường hợp,test case,title,summary,name,description,scenario",
    ),
];

fn column(name: &str) -> Column {
    let name = name.trim().to_lowercase();
    let fits = |(_, parts): &&(Column, &str)| parts.split(',').any(|part| name.contains(part));
    let found = COLUMNS.iter().find(fits);
    let found = found.map_or(Column::Other, |(column, _)| *column);
    let mut words = name.split(|char: char| !char.is_alphanumeric());
    if NUMBERS.contains(&&*name) {
        Column::Number
    } else if found != Column::About && words.any(|word| ["mã", "id", "code"].contains(&word)) {
        Column::Id
    } else {
        found
    }
}

/// Only the first column of a kind counts.
fn columns(head: &[Cell]) -> Vec<Column> {
    let mut found = Vec::new();
    for cell in head {
        let column = column(&plain(cell));
        let known = found.contains(&column);
        found.push(if known { Column::Other } else { column });
    }
    found
}

/// `Không có` and the like, where a cell must not be empty.
fn is_nothing(text: &str) -> bool {
    const WORDS: [&str; 5] = ["không", "không có", "không áp dụng", "n/a", "none"];
    let text = text.trim().trim_end_matches('.').to_lowercase();
    WORDS.contains(&&*text) || !text.contains(char::is_alphanumeric)
}

/// `1.`, `Bước 2:` or a dash at the start of a line.
static MARK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:bước|step)\s*\d+\s*[.):–-]?|\d+\s*[.)]|[-•*+–])\s+").unwrap()
});

/// The things in a cell that holds a list: with numbers, with dashes, or one on each line.
fn listed(text: &str) -> Vec<String> {
    let lines = text.lines().map(str::trim);
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    if let [line] = lines[..]
        && let Some(parts) = numbered(line)
    {
        return parts;
    }
    let marked = lines.iter().any(|line| MARK.is_match(line));
    let mut found: Vec<String> = Vec::new();
    for line in lines {
        let words = MARK.replace(line, "").trim().to_string();
        match found.last_mut() {
            // Goes on with the line above.
            Some(last) if marked && !MARK.is_match(line) => {
                last.push('\n');
                last.push_str(&words);
            }
            _ => found.push(words),
        }
    }
    found.retain(|words| !words.is_empty());
    found
}

/// The parts of `1. Mở trang 2. Bấm Lưu`.
fn numbered(line: &str) -> Option<Vec<String>> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)(\d+)[.)]\s+").unwrap());
    let mut starts: Vec<(usize, usize)> = Vec::new();
    for found in NUMBER.captures_iter(line) {
        if found[1].parse() == Ok(starts.len() + 1) {
            let mark = found.get(0)?;
            starts.push((mark.start(), mark.end()));
        }
    }
    if starts.len() < 2 || starts[0].0 > 0 {
        return None;
    }
    let ends = starts.iter().skip(1).map(|(start, _)| *start);
    let parts = starts.iter().zip(ends.chain([line.len()]));
    let parts = parts.map(|((_, from), to)| line[*from..to].trim().to_string());
    Some(parts.collect())
}

/// The step that uses the data of a test, as far as its words tell.
fn using(steps: &[Step]) -> usize {
    const WORDS: [&[&str]; 2] = [
        &["nhập", "điền", "gõ", "enter", "input", "type", "fill"],
        &["quét", "dán", "tải", "xác thực", "scan", "paste", "upload"],
    ];
    let uses = |step: &Step, words: &[&str]| {
        let text = step.action.to_lowercase().replace("đăng nhập", "");
        words.iter().any(|word| text.contains(word))
    };
    let first = |words: &&[&str]| steps.iter().position(|step| uses(step, words));
    WORDS.iter().find_map(first).unwrap_or(0)
}

/// Steps with the data that they use, and what is expected of them.
fn steps(actions: &str, data: &str, expected: &str) -> Vec<Step> {
    let step = |action| Step {
        action,
        ..Step::default()
    };
    let mut steps: Vec<Step> = listed(actions).into_iter().map(step).collect();
    if steps.is_empty() {
        steps.push(Step::default());
    }
    let count = steps.len();
    // One part for each step, or one text for all of them.
    let parted = |text| Some(listed(text)).filter(|parts| count > 1 && parts.len() == count);
    if let Some(parts) = parted(expected) {
        for (step, part) in steps.iter_mut().zip(parts) {
            step.expected = part;
        }
    } else {
        steps[count - 1].expected = expected.trim().into();
    }
    if let Some(parts) = parted(data) {
        for (step, part) in steps.iter_mut().zip(parts) {
            step.data = part;
        }
    } else if !is_nothing(data) {
        let at = using(&steps);
        steps[at].data = data.trim().into();
    }
    steps
}

/// A table with what its columns are for.
struct Rows<'a> {
    head: &'a [Cell],
    columns: Vec<Column>,
    /// Those below the names of the columns, each with the names of the groups around it.
    rows: Vec<(Vec<String>, &'a [Cell])>,
}

impl<'a> Rows<'a> {
    fn new(rows: &'a [Vec<Cell>]) -> Option<Self> {
        let grid = Grid::of(rows);
        let head = grid.head()?;
        Some(Self {
            columns: columns(head),
            head,
            rows: grid.grouped(),
        })
    }

    fn at(&self, column: Column) -> Option<usize> {
        self.columns.iter().position(|other| *other == column)
    }

    fn cell(&self, row: &[Cell], column: Column) -> String {
        text(row, self.at(column))
    }

    /// The names of the columns in small letters.
    fn names(&self) -> Vec<String> {
        let names = self.head.iter();
        names
            .map(|cell| plain(cell).trim().to_lowercase())
            .collect()
    }

    fn case(&self, row: &[Cell], chapter: &str) -> Case {
        let cell = |column| self.cell(row, column);
        let others = (0..row.len()).filter(|at| self.columns.get(*at) == Some(&Column::Other));
        let others = others.map(|at| (text(self.head, Some(at)), text(row, Some(at))));
        Case {
            id: cell(Column::Id),
            group: chapter.into(),
            path: Vec::new(),
            title: cell(Column::Title),
            about: cell(Column::About),
            before: Some(cell(Column::Before))
                .filter(|text| !is_nothing(text))
                .unwrap_or_default(),
            steps: steps(
                &cell(Column::Steps),
                &cell(Column::Data),
                &cell(Column::Expected),
            ),
            priority: cell(Column::Priority),
            sort: cell(Column::Sort),
            more: others.filter(|(_, text)| !is_nothing(text)).collect(),
            chapter: chapter.into(),
            told: Step {
                action: cell(Column::Steps),
                data: Some(cell(Column::Data))
                    .filter(|text| !is_nothing(text))
                    .unwrap_or_default(),
                expected: cell(Column::Expected),
            },
        }
    }
}

fn text(row: &[Cell], at: Option<usize>) -> String {
    let cell = at.and_then(|at| row.get(at));
    cell.map_or(String::new(), |cell| plain(cell).trim().into())
}

/// A test in a table of its own has the names in the first column. Turns it round.
fn turned(rows: &[Vec<Cell>]) -> Option<Vec<Vec<Cell>>> {
    let pairs = rows.iter().map(|row| match &row[..] {
        [name, text] => Some((name.clone(), text.clone())),
        _ => None,
    });
    let pairs: Vec<(Cell, Cell)> = pairs.collect::<Option<_>>()?;
    let (names, texts): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
    let columns = columns(&names);
    let known = columns.iter().filter(|column| **column != Column::Other);
    let whole = columns.contains(&Column::Expected) && known.count() > 2;
    whole.then(|| vec![names, texts])
}

/// All tests in a document.
pub(crate) fn tests(blocks: &[Block]) -> Vec<Case> {
    let mut found: Vec<Case> = Vec::new();
    let mut chapter = String::new();
    // Depth of the heading of the last test, when it has a section of its own.
    let mut own: Option<usize> = None;
    for block in blocks {
        match block {
            Block::Heading(level, spans) => {
                own = own.filter(|depth| level > depth);
                if own.is_some() {
                    continue;
                }
                let words = plain(spans);
                if let Some((id, name)) = stated(&words).filter(|(id, _)| is_test(id)) {
                    own = Some(*level);
                    found.push(Case {
                        id: id.into(),
                        title: name.into(),
                        group: chapter.clone(),
                        chapter: chapter.clone(),
                        ..Case::default()
                    });
                } else {
                    chapter = words.trim().into();
                }
            }
            Block::Table(rows) => {
                let upright = turned(rows);
                let Some(rows) = Rows::new(upright.as_ref().unwrap_or(rows))
                    .filter(|rows| rows.at(Column::Expected).is_some())
                else {
                    continue;
                };
                let single = upright.is_some() || rows.at(Column::Id).is_none();
                match found.last_mut().filter(|_| own.is_some() && single) {
                    Some(last) => complete(last, &rows),
                    None => read_tests(&rows, &chapter, &mut found),
                }
            }
            _ => {}
        }
    }
    // Rows without an id next to tests that have one are data for them.
    let named = found.iter().any(|case| !case.id.is_empty());
    found.retain(|case| !named || !case.id.is_empty());
    // Bugs also tell what was expected.
    found.retain(|case| work(&case.id) != Work::Bug);
    found
}

/// Whether a block is a table of tests.
pub(crate) fn of_tests(block: &Block) -> bool {
    let Block::Table(rows) = block else {
        return false;
    };
    Rows::new(rows).is_some_and(|rows| rows.at(Column::Expected).is_some())
}

fn fill(own: &mut String, other: String) {
    if own.is_empty() {
        *own = other;
    }
}

/// Adds what a table in the section of a test says about it.
fn complete(case: &mut Case, rows: &Rows) {
    for (_, row) in &rows.rows {
        let said = rows.case(row, "");
        fill(&mut case.title, said.title);
        fill(&mut case.about, said.about);
        fill(&mut case.before, said.before);
        fill(&mut case.priority, said.priority);
        fill(&mut case.sort, said.sort);
        case.told.add(&said.told);
        case.steps.extend(said.steps);
        case.more.extend(said.more);
    }
}

fn read_tests(rows: &Rows, chapter: &str, found: &mut Vec<Case>) {
    let groups = rows.rows.iter();
    let groups = groups.map(|(_, row)| rows.cell(row, Column::Group));
    let groups: Vec<String> = groups.collect();
    let grouped = groups.windows(2).any(|pair| pair[0] != pair[1]);
    let start = found.len();
    for ((path, row), group) in rows.rows.iter().zip(groups) {
        let mut case = rows.case(row, chapter);
        case.path = path.clone();
        if case.about.is_empty() {
            case.about = about(path);
        }
        // One test can take several rows, with a step in each.
        let goes_on = |last: &&mut Case| {
            if case.id.is_empty() {
                case.title.is_empty() && !last.id.is_empty()
            } else {
                case.id == last.id
            }
        };
        if let Some(last) = found[start..].last_mut().filter(goes_on) {
            last.told.add(&case.told);
            let new = case.steps.into_iter();
            last.steps
                .extend(new.filter(|step| *step != Step::default()));
            continue;
        }
        if grouped {
            case.group = group;
        }
        if case.id.is_empty() && rows.at(Column::Steps).is_none() {
            // Test data: what a row is about stands in columns of its own.
            let names = case.more.drain(..).map(|(_, text)| text);
            let names = names.chain([case.title]).filter(|name| !name.is_empty());
            case.title = names.collect::<Vec<_>>().join(" – ");
        }
        if case.title.is_empty() {
            let first = case.steps[0].action.lines().next();
            case.title = first.unwrap_or_default().into();
        }
        if !case.id.is_empty() || !case.title.is_empty() {
            found.push(case);
        }
    }
}

/// The ids in the names of groups.
fn about(path: &[String]) -> String {
    let mut found: Vec<&str> = Vec::new();
    for id in path.iter().flat_map(|name| ID.find_iter(name)) {
        if !found.contains(&id.as_str()) {
            found.push(id.as_str());
        }
    }
    found.join(", ")
}

fn is_test(id: &str) -> bool {
    kind(id).starts_with("TC")
}

fn is_criterion(id: &str) -> bool {
    family(id) == "AC"
}

/// US for US01, REQ for REQ_LOGIN_01.
pub(crate) fn family(id: &str) -> &str {
    let kind = kind(id);
    kind.split(['-', '_', '.']).next().unwrap_or(kind)
}

fn work(id: &str) -> Work {
    match family(id) {
        "EP" | "EPIC" => Work::Epic,
        "BUG" | "DEF" | "LOI" => Work::Bug,
        _ => Work::Story,
    }
}

/// The id at the start of a heading, and what follows it.
fn stated(words: &str) -> Option<(&str, &str)> {
    const BEFORE: [&str; 7] = [
        "",
        "epic",
        "user story",
        "story",
        "use case",
        "yêu cầu",
        "chức năng",
    ];
    let found = ID.find(words)?;
    let before = words[..found.start()].to_lowercase();
    let before = before.trim_matches(|char: char| !char.is_alphabetic());
    let after = &words[found.end()..];
    let after = after.trim_start_matches(|char: char| !char.is_alphanumeric());
    BEFORE
        .contains(&before)
        .then_some((found.as_str(), after.trim_end()))
}

/// The name of an epic without an id, such as `Epic 2: Đặt lịch`.
fn epic(words: &str) -> Option<&str> {
    static EPIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^[\s\d.]*epic\b[\s\d.]*[:–-]*\s*(\S.*?)\s*$").unwrap());
    let found = EPIC.captures(words)?;
    found.get(1).map(|name| name.as_str())
}

fn is_criteria(name: &str) -> bool {
    const WORDS: [&str; 4] = [
        "acceptance",
        "tiêu chí",
        "điều kiện chấp nhận",
        "nghiệm thu",
    ];
    let name = name.to_lowercase();
    WORDS.iter().any(|word| name.contains(word))
}

/// A heading or a short line that tells what follows it.
fn label(block: &Block) -> Option<String> {
    const LONGEST: usize = 60;
    let spans = match block {
        Block::Heading(_, spans) => return Some(plain(spans)),
        Block::Paragraph(spans) => spans,
        _ => return None,
    };
    let words = plain(spans).trim().to_string();
    let mut parts = spans.iter().filter(|span| !span.text.trim().is_empty());
    let marked = parts.all(|span| span.bold) || words.ends_with(':');
    let short = !words.is_empty() && words.chars().count() < LONGEST;
    (marked && short).then_some(words)
}

/// Everything with an id that is not a test, and the epics.
pub(crate) fn items(blocks: &[Block]) -> Vec<Item> {
    let mut found: Vec<Item> = Vec::new();
    let mut listed: Vec<Item> = Vec::new();
    // The epic around, with the depth of its heading.
    let mut around: Option<(usize, String)> = None;
    // Where the item is whose section goes on, with the depth of its heading.
    let mut open: Option<(usize, usize)> = None;
    for block in blocks {
        if let Block::Heading(level, _) = block {
            open = open.filter(|(depth, _)| depth < level);
        }
        let inside = open.filter(|(_, at)| found[*at].work != Work::Epic);
        if let (Block::Heading(level, spans), None) = (block, inside) {
            let words = plain(spans);
            let named = stated(&words).filter(|(id, _)| !is_test(id) && !is_criterion(id));
            let named = named.or_else(|| epic(&words).map(|name| ("", name)));
            let beside = named.is_some();
            around = around.filter(|(depth, _)| depth < level || beside && depth == level);
            if let Some((id, name)) = named {
                let work = if id.is_empty() { Work::Epic } else { work(id) };
                let name = if name.is_empty() { id } else { name };
                if work == Work::Epic {
                    around = Some((*level, name.into()));
                }
                let within = around.as_ref().filter(|_| work != Work::Epic);
                let within = within.map_or("", |(_, name)| name);
                open = Some((*level, found.len()));
                found.push(Item::new(id, work, name, within));
                continue;
            }
        }
        if let (Block::Table(rows), None) = (block, inside) {
            let within = around.as_ref().map_or("", |(_, name)| name);
            let read = read_items(rows, within);
            if !read.is_empty() {
                // Later tables only name them again.
                let known = |item: &Item| listed.iter().any(|other| other.id == item.id);
                let new: Vec<Item> = read.into_iter().filter(|item| !known(item)).collect();
                listed.extend(new);
                continue;
            }
        }
        if let Some((_, at)) = open {
            found[at].body.push(block.clone());
        }
    }
    // A chapter of tests is only named after what they are for.
    found.retain(|item| item.body.is_empty() || !item.body.iter().all(of_tests));
    found.iter_mut().for_each(Item::part_criteria);
    for row in listed {
        match found.iter_mut().find(|item| item.id == row.id) {
            Some(item) => item.add(row),
            None => found.push(row),
        }
    }
    found
}

fn paragraph(text: String) -> Block {
    Block::Paragraph(vec![Span {
        text,
        ..Span::default()
    }])
}

impl Item {
    pub(crate) fn new(id: &str, work: Work, words: &str, within: &str) -> Self {
        let title = shorter(words);
        let whole = (title != words).then(|| paragraph(words.into()));
        Self {
            id: id.into(),
            work,
            title,
            within: within.into(),
            priority: String::new(),
            body: whole.into_iter().collect(),
            criteria: Vec::new(),
        }
    }

    /// Takes the criteria out of the text.
    fn part_criteria(&mut self) {
        let mut inside = false;
        for block in std::mem::take(&mut self.body) {
            if let Some(name) = label(&block) {
                inside = is_criteria(&name);
                if inside {
                    continue;
                }
            }
            let rows = match &block {
                Block::Table(rows) => criteria_in_rows(rows),
                _ => Vec::new(),
            };
            if !rows.is_empty() {
                self.criteria.extend(rows);
            } else if inside {
                self.criteria.extend(criteria_in(&words(&block)));
            } else {
                self.body.push(block);
            }
        }
    }

    /// Adds what a row says about an item that has a section of its own.
    fn add(&mut self, row: Self) {
        let said: Vec<String> = self.body.iter().map(words).collect();
        let said = said.join("\n");
        let new = |block: &Block| {
            let words = words(block);
            let text = words.split_once(": ").map_or(&*words, |(_, text)| text);
            !said.contains(text.trim())
        };
        self.body.extend(row.body.into_iter().filter(new));
        fill(&mut self.priority, row.priority);
        fill(&mut self.within, row.within);
        if self.criteria.is_empty() {
            self.criteria = row.criteria;
        }
    }
}

/// The rows of a table as items, when they have an id in the first column or in the one for ids.
fn read_items(rows: &[Vec<Cell>], within: &str) -> Vec<Item> {
    let Some(rows) = Rows::new(rows) else {
        return Vec::new();
    };
    let names = rows.names();
    let find = |fits: &dyn Fn(&str) -> bool| names.iter().position(|name| fits(name));
    let id = rows.at(Column::Id).unwrap_or(0);
    let epic = find(&|name| name == "epic" || name.starts_with("epic "));
    let criteria = find(&is_criteria);
    let priority = rows.at(Column::Priority);
    let used = [Some(id), epic, criteria, priority, rows.at(Column::Number)];
    let free = |at: &usize| !used.contains(&Some(*at));
    let title = rows.at(Column::Title).filter(free);
    let title = title.or_else(|| find(&|name| name.contains("story")).filter(free));
    let mut found = Vec::new();
    for (path, row) in &rows.rows {
        let cell = |at: usize| text(row, Some(at));
        let id = cell(id);
        let whole = ID.find(&id).is_some_and(|found| found.as_str() == id);
        let tested = rows.at(Column::Expected).is_some() && work(&id) != Work::Bug;
        if !whole || tested || is_test(&id) || is_criterion(&id) {
            continue;
        }
        let says = |at: &usize| cell(*at).contains(char::is_alphabetic);
        let title = title.or_else(|| (0..row.len()).filter(free).find(says));
        let words = title.map_or(String::new(), cell);
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let words = if words.is_empty() { &id } else { &words };
        let group = path.last().map(|name| {
            let name = self::epic(name).unwrap_or(name);
            name.to_string()
        });
        let epic = epic.map(cell).filter(|name| !name.is_empty()).or(group);
        let within = epic.as_deref().unwrap_or(within);
        let mut item = Item::new(&id, work(&id), words, within);
        item.priority = priority.map_or(String::new(), cell);
        item.criteria = criteria_in(&criteria.map_or(String::new(), cell));
        let others = (0..row.len()).filter(free);
        let others = others.filter(|at| Some(*at) != title && !is_nothing(&cell(*at)));
        let others = others.map(|at| told(&text(rows.head, Some(at)), &row[at]));
        item.body.extend(others.flatten());
        found.push(item);
    }
    found
}

/// A short name for a story: `Đặt lịch` for `Là bệnh nhân, tôi muốn đặt lịch để …`.
fn shorter(words: &str) -> String {
    static WISH: LazyLock<Regex> = LazyLock::new(|| {
        let own = r"\btôi (?:muốn|cần|có thể)\s+(.+?)(?:[,;.]?\s+(?:để|nhằm)\s|[.;]|$)";
        let english = r"\bI want (?:to )?(.+?)(?:[,;.]?\s+so (?:that|I)\s|[.;]|$)";
        Regex::new(&format!("(?is){own}|{english}")).unwrap()
    });
    /// Jira and Azure Boards take 255 characters. The id may come before it.
    const LONGEST: usize = 200;
    let wish = WISH.captures(words);
    let wish = wish.and_then(|found| found.get(1).or(found.get(2)));
    let name = wish.map_or(words.trim().into(), |wish| {
        let mut chars = wish.as_str().trim().chars();
        let first = chars.next().into_iter().flat_map(char::to_uppercase);
        first.chain(chars.clone()).collect::<String>()
    });
    if name.chars().count() <= LONGEST {
        return name;
    }
    let cut: String = name.chars().take(LONGEST).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}…", &cut[..end])
}

/// Everything that a block says, with a line for each part.
fn words(block: &Block) -> String {
    let join = |parts: Vec<String>, by: &str| parts.join(by);
    let all = |blocks: &[Block]| join(blocks.iter().map(words).collect(), "\n");
    match block {
        Block::Heading(_, spans) | Block::Paragraph(spans) => plain(spans),
        Block::List { items, .. } => {
            let items = items.iter().map(|item| format!("- {}", all(item)));
            join(items.collect(), "\n")
        }
        Block::Table(rows) => {
            let rows = Grid::of(rows).rows;
            join(rows.iter().map(|row| row.text()).collect(), "\n")
        }
        Block::Steps { start, items, .. } => {
            let items = items.iter().zip(*start..);
            let items = items.map(|(item, step)| format!("{step}. {}", all(item)));
            join(items.collect(), "\n")
        }
        Block::Code(text) | Block::Picture { text, .. } => text.clone(),
        Block::Quote(blocks) => all(blocks),
        Block::Diagram(_) | Block::Contents | Block::PageBreak => String::new(),
    }
}

/// A cell with the name of its column.
fn told(name: &str, cell: &Cell) -> Vec<Block> {
    let name = Span {
        text: format!("{name}: "),
        bold: true,
        ..Span::default()
    };
    let parts = listed(&plain(cell));
    if parts.len() < 2 {
        return vec![Block::Paragraph([vec![name], cell.clone()].concat())];
    }
    let items = parts.into_iter().map(|part| vec![paragraph(part)]);
    let list = Block::List {
        start: None,
        items: items.collect(),
    };
    vec![Block::Paragraph(vec![name]), list]
}

/// The parts of a criterion, by the words that start them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Given,
    When,
    Then,
    /// More of the part before.
    And,
}

fn part(line: &str) -> Option<Part> {
    const WORDS: [(Part, &[&str]); 4] = [
        (Part::Given, &["cho", "biết", "giả sử", "given"]),
        (Part::When, &["khi", "nếu", "when", "if"]),
        (Part::Then, &["thì", "then"]),
        (Part::And, &["và", "nhưng", "and", "but"]),
    ];
    let line = line.to_lowercase();
    let starts = |word: &&str| {
        let after = line.strip_prefix(word);
        // `Cho phép …` is no condition.
        after.is_some_and(|after| {
            !after.starts_with(char::is_alphanumeric) && !after.starts_with(" phép")
        })
    };
    let found = WORDS.iter().find(|(_, words)| words.iter().any(starts));
    found.map(|(part, _)| *part)
}

/// The criteria in a list or in a cell.
fn criteria_in(text: &str) -> Vec<Criterion> {
    let id = |line: &str| {
        let found = stated(line).filter(|(id, _)| is_criterion(id));
        found.map(|(id, text)| (id.to_string(), text.to_string()))
    };
    let starts = |line: &str| MARK.is_match(line) || id(line).is_some();
    let lines = text.lines().map(str::trim);
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    let marked = lines.iter().any(|line| starts(line));
    let mut found: Vec<Criterion> = Vec::new();
    for line in lines {
        let words = MARK.replace(line, "").trim().to_string();
        let goes_on = |last: &&mut Criterion| {
            let has = |wanted| last.text.lines().any(|line| part(line) == Some(wanted));
            match part(&words) {
                _ if marked => !starts(line),
                Some(Part::Then | Part::And) => true,
                Some(Part::When) => has(Part::Given) && !has(Part::When),
                Some(Part::Given) | None => false,
            }
        };
        if let Some(last) = found.last_mut().filter(goes_on) {
            last.text.push('\n');
            last.text.push_str(&words);
        } else {
            let (id, text) = id(&words).unwrap_or((String::new(), words));
            found.push(Criterion { id, text });
        }
    }
    found
        .iter_mut()
        .for_each(|one| one.text = one.text.trim().into());
    found.retain(|one| !one.text.is_empty());
    found
}

/// The criteria in a table, when it holds some.
fn criteria_in_rows(rows: &[Vec<Cell>]) -> Vec<Criterion> {
    let Some(rows) = Rows::new(rows) else {
        return Vec::new();
    };
    let names = rows.names();
    let id = |row: &[Cell]| {
        let whole = |at: &usize| {
            let cell = text(row, Some(*at));
            ID.find(&cell).is_some_and(|id| id.as_str() == cell) && is_criterion(&cell)
        };
        (0..row.len()).find(whole)
    };
    let has = |wanted| names.iter().any(|name| part(name) == Some(wanted));
    let parted = has(Part::When) && has(Part::Then);
    if !parted
        && !names.iter().any(|name| is_criteria(name))
        && !rows.rows.iter().any(|(_, row)| id(row).is_some())
    {
        return Vec::new();
    }
    let number = rows.at(Column::Number);
    let read = |(_, row): &(Vec<String>, &[Cell])| {
        let id = id(row);
        let cells = (0..row.len()).filter(|at| Some(*at) != id && Some(*at) != number);
        let lines = cells.map(|at| {
            let cell = text(row, Some(at));
            let named = names.get(at).is_some_and(|name| part(name).is_some());
            if named && !is_nothing(&cell) && part(&cell).is_none() {
                format!("{} {cell}", text(rows.head, Some(at)))
            } else {
                cell
            }
        });
        let lines: Vec<String> = lines.filter(|line| !is_nothing(line)).collect();
        (!lines.is_empty()).then(|| Criterion {
            id: text(row, id),
            text: lines.join("\n"),
        })
    };
    rows.rows.iter().filter_map(read).collect()
}

/// What is given, what happens, and what comes of it.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Scene {
    pub given: Vec<String>,
    pub when: Vec<String>,
    pub then: Vec<String>,
}

impl Criterion {
    /// What is written without the words for these parts is taken for what comes of it.
    pub(crate) fn scene(&self) -> Scene {
        static WITHIN: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)[\s,;./]+(khi|thì|when|then)\s").unwrap());
        let mut lines: Vec<String> = self.text.lines().map(|line| line.trim().into()).collect();
        // `Khi A thì B` stands on one line.
        let first = lines.first().and_then(|line| part(line));
        for wanted in [Part::When, Part::Then] {
            let known = lines.iter().any(|line| part(line) == Some(wanted));
            if known || first.is_none() {
                continue;
            }
            let cut = lines.iter().enumerate().find_map(|(at, line)| {
                let mut words = WITHIN.captures_iter(line);
                let found = words.find(|found| part(&found[1]) == Some(wanted))?;
                Some((at, found.get(0)?.start(), found.get(1)?.start()))
            });
            if let Some((at, end, start)) = cut {
                let rest = lines[at].split_off(start);
                lines[at].truncate(end);
                lines.insert(at + 1, rest);
            }
        }
        let mut scene = Scene::default();
        let mut now = Part::Then;
        for line in &lines {
            let said = part(line);
            now = said.filter(|part| *part != Part::And).unwrap_or(now);
            let words = match said {
                Some(_) => line.split_once(' ').map_or("", |(_, words)| words),
                None => line,
            };
            let words = words.trim_matches([' ', ',', ';', '/']);
            let list = match now {
                Part::Given => &mut scene.given,
                Part::When => &mut scene.when,
                Part::Then | Part::And => &mut scene.then,
            };
            if !words.is_empty() {
                list.push(words.into());
            }
        }
        scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Files, markdown::parse};

    fn read(text: &str) -> Vec<Block> {
        let folder = tempfile::tempdir().unwrap();
        parse(text, &Files::open(folder.path()).unwrap()).blocks
    }

    fn step(action: &str, data: &str, expected: &str) -> Step {
        Step {
            action: action.into(),
            data: data.into(),
            expected: expected.into(),
        }
    }

    #[test]
    fn a_table_of_tests_is_read_with_its_steps() {
        let blocks = read(
            "# Dữ liệu dùng chung\n\n| Ký hiệu | Loại |\n|---|---|\n| An | Học sinh |\n\n\
             # UC01 Đăng nhập\n\n\
             | Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại | Ghi chú |\n\
             |---|---|---|---|---|---|---|---|---|---|\n\
             | TC_01 | UC01, BR11 | Đăng nhập đúng | An có tài khoản | 1. Chọn đăng nhập<br>2. Xác thực tài khoản | an@truong.example | Trang chủ mở ra | Cao | Đúng | Chạy đầu tiên |\n\
             | TC_02 | UC01 | Hủy giữa chừng | Không có | 1. Chọn đăng nhập 2. Bấm quay lại | Không có | 1. Hiện form<br>2. Về trang đăng nhập | Thấp | Thao tác | |\n",
        );
        let tests = tests(&blocks);
        assert_eq!(tests.len(), 2);
        let first = Case {
            id: "TC_01".into(),
            group: "UC01 Đăng nhập".into(),
            path: Vec::new(),
            title: "Đăng nhập đúng".into(),
            about: "UC01, BR11".into(),
            before: "An có tài khoản".into(),
            steps: vec![
                step("Chọn đăng nhập", "", ""),
                step("Xác thực tài khoản", "an@truong.example", "Trang chủ mở ra"),
            ],
            priority: "Cao".into(),
            sort: "Đúng".into(),
            more: vec![("Ghi chú".into(), "Chạy đầu tiên".into())],
            chapter: "UC01 Đăng nhập".into(),
            told: step(
                "1. Chọn đăng nhập\n2. Xác thực tài khoản",
                "an@truong.example",
                "Trang chủ mở ra",
            ),
        };
        assert_eq!(tests[0], first);
        assert_eq!(tests[1].before, "");
        let steps = [
            step("Chọn đăng nhập", "", "Hiện form"),
            step("Bấm quay lại", "", "Về trang đăng nhập"),
        ];
        assert_eq!(tests[1].steps, steps);
    }

    #[test]
    fn tests_know_the_groups_of_rows_around_them() {
        let blocks = read(
            "# Đăng ký\n\n| Mã | Mục đích | Các bước | Kết quả mong muốn |\n|---|---|---|---|\n\
             | # UC01 – Tạo tài khoản |\n| ## Giao diện |\n| ### Textbox Email |\n\
             | TC_01 | Bỏ trống | Bấm Lưu | Báo lỗi |\n\
             | ### Nút Lưu |\n| TC_02 | Bấm một lần | Bấm Lưu | Lưu được |\n| TC_02 | | Bấm Lưu lần nữa | Không lưu hai lần |\n",
        );
        let tests = tests(&blocks);
        let [first, second] = &tests[..] else {
            panic!("{tests:?}");
        };
        assert_eq!(
            first.path,
            ["UC01 – Tạo tài khoản", "Giao diện", "Textbox Email"]
        );
        assert_eq!(first.places()[0], "Đăng ký");
        // The table has no column for what a test is about.
        assert_eq!(first.about, "UC01");
        assert_eq!((second.steps.len(), &*second.path[2]), (2, "Nút Lưu"));
    }

    #[test]
    fn stories_can_stand_in_groups_named_after_their_epic() {
        let items = items(&read(
            "| Mã | Tên story | Ưu tiên |\n|---|---|---|\n| # Epic 1: Đặt lịch |\n| US01 | Chọn giờ | Cao |\n| # Quầy |\n| US02 | Cho mượn | Thấp |\n",
        ));
        let within = items.iter().map(|item| &*item.within);
        assert_eq!(within.collect::<Vec<_>>(), ["Đặt lịch", "Quầy"]);
    }

    #[test]
    fn a_test_can_take_several_rows() {
        let tests = tests(&read(
            "| ID | Title | Step # | Step | Test data | Expected result |\n|---|---|---|---|---|---|\n\
             | TC1 | Log in | 1 | Open the page | | It opens |\n\
             | | | 2 | Type the password | secret | Home page |\n\
             | TC2 | Log out | 1 | Press the button | | Login page |\n",
        ));
        assert_eq!(tests.len(), 2);
        let steps = [
            step("Open the page", "", "It opens"),
            step("Type the password", "secret", "Home page"),
        ];
        assert_eq!(tests[0].steps, steps);
    }

    #[test]
    fn a_test_can_have_a_section_of_its_own() {
        let tests = tests(&read(
            "# Đặt lịch\n\n## TC_DL_01 – Đặt lịch đúng\n\n\
             | Mục | Nội dung |\n|---|---|\n| Yêu cầu | UC02 |\n| Tiền điều kiện | Đã đăng nhập |\n| Ưu tiên | Cao |\n\
             | Các bước | 1. Chọn giờ<br>2. Bấm Đặt |\n| Kết quả mong đợi | Lịch được lưu |\n\n\
             ## TC_DL_02 – Trùng giờ\n\n\
             | Bước | Thao tác | Kết quả mong đợi |\n|---|---|---|\n| 1 | Chọn giờ đã có người | Giờ bị khóa |\n| 2 | Bấm Đặt | Báo trùng giờ |\n",
        ));
        let [first, second] = &tests[..] else {
            panic!("{tests:?}");
        };
        assert_eq!((&*first.id, &*first.title), ("TC_DL_01", "Đặt lịch đúng"));
        assert_eq!((&*first.about, &*first.before), ("UC02", "Đã đăng nhập"));
        assert_eq!(first.group, "Đặt lịch");
        assert_eq!(first.steps[1], step("Bấm Đặt", "", "Lịch được lưu"));
        assert_eq!(second.steps.len(), 2, "{second:?}");
    }

    #[test]
    fn rows_of_test_data_are_tests_when_there_are_no_others() {
        let data = "| Trường | Trường hợp | Giá trị | Mong đợi |\n|---|---|---|---|\n| Tuổi | Ngay dưới mức nhỏ nhất | 17 | Từ chối |\n";
        let found = tests(&read(data));
        assert_eq!(found[0].title, "Tuổi – Ngay dưới mức nhỏ nhất");
        assert_eq!(found[0].steps, [step("", "17", "Từ chối")]);
        let both = format!(
            "{data}\n| Mã | Tiêu đề | Các bước | Kết quả mong đợi |\n|---|---|---|---|\n| TC01 | Đặt lịch | Bấm Đặt | Lưu |\n"
        );
        let found = tests(&read(&both));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "TC01");
    }

    const STORIES: &str = "## Tổng quan\n\n\
        | Epic | Mã | Tên story | Yêu cầu SRS | Ưu tiên | Phụ thuộc |\n|---|---|---|---|---|---|\n\
        | Truy cập | US01 | Đăng nhập | UC01 | Must | Không có |\n| Quầy | US02 | Cho mượn | UC02 | Should | US01 |\n\n\
        ## Epic: Truy cập\n\nVào phần mềm.\n\n### US01 – Đăng nhập bằng email\n\n**Là** học sinh, **tôi muốn** đăng nhập **để** mượn sách.\n\n**Yêu cầu:** UC01, BR11.\n\n\
        | Mã | Tiêu chí chấp nhận |\n|---|---|\n\
        | AC01.1 | **Cho** học sinh có tài khoản<br>**Khi** xác thực đúng<br>**Thì** trang chủ mở ra |\n\n\
        ## Epic: Quầy\n\n### US02 – Cho mượn bằng quét mã\n\n**Acceptance criteria**\n\n- Khi quét thẻ thì hiện tên bạn đọc.\n- Không cần gõ phím.\n\n**Ghi chú**\n\nCần máy quét.\n\n\
        ## Kiểm tra\n\n| Mã | Độc lập |\n|---|---|\n| US01 | Đạt |\n";

    fn said(item: &Item) -> Vec<String> {
        item.body.iter().map(words).collect()
    }

    #[test]
    fn stories_are_read_from_their_sections_and_from_the_overview() {
        let items = items(&read(STORIES));
        let brief = items.iter().map(|item| {
            let Item {
                id, title, within, ..
            } = item;
            (&**id, item.work, &**title, &**within, &*item.priority)
        });
        let expected = [
            ("", Work::Epic, "Truy cập", "", ""),
            (
                "US01",
                Work::Story,
                "Đăng nhập bằng email",
                "Truy cập",
                "Must",
            ),
            ("", Work::Epic, "Quầy", "", ""),
            (
                "US02",
                Work::Story,
                "Cho mượn bằng quét mã",
                "Quầy",
                "Should",
            ),
        ];
        assert_eq!(brief.collect::<Vec<_>>(), expected);
        assert_eq!(said(&items[0]), ["Vào phần mềm."]);
        let criterion = &items[1].criteria[0];
        assert_eq!(criterion.id, "AC01.1");
        let scene = Scene {
            given: vec!["học sinh có tài khoản".into()],
            when: vec!["xác thực đúng".into()],
            then: vec!["trang chủ mở ra".into()],
        };
        assert_eq!(criterion.scene(), scene);
        // The section says already what the row says.
        assert_eq!(items[1].body.len(), 2);
        let texts = items[3].criteria.iter().map(|one| &*one.text);
        assert_eq!(
            texts.collect::<Vec<_>>(),
            ["Khi quét thẻ thì hiện tên bạn đọc.", "Không cần gõ phím."]
        );
        assert_eq!(
            said(&items[3]),
            [
                "Ghi chú",
                "Cần máy quét.",
                "Yêu cầu SRS: UC02",
                "Phụ thuộc: US01"
            ]
        );
    }

    #[test]
    fn stories_can_stand_in_a_table_only() {
        let items = items(&read(
            "| Epic | Mã | User story | Acceptance criteria | Ưu tiên | Ghi chú |\n|---|---|---|---|---|---|\n\
             | Đặt lịch | US01 | Là bệnh nhân, tôi muốn chọn giờ khám để không phải chờ | Cho giờ còn trống<br>Khi chọn giờ<br>Thì giờ được giữ<br>Cho giờ đã kín<br>Khi chọn giờ<br>Thì báo hết chỗ | Cao | Làm trước |\n",
        ));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Chọn giờ khám");
        assert_eq!(items[0].within, "Đặt lịch");
        assert_eq!(items[0].criteria.len(), 2);
        assert_eq!(
            said(&items[0]),
            [
                "Là bệnh nhân, tôi muốn chọn giờ khám để không phải chờ",
                "Ghi chú: Làm trước"
            ]
        );
    }

    #[test]
    fn use_cases_keep_everything_that_their_section_says() {
        let items = items(&read(
            "## Yêu cầu\n\n| Mã | Tên | Actor | Ưu tiên |\n|---|---|---|---|\n| UC01 | Đăng nhập | Bạn đọc | Cao |\n\n\
             ### UC01 – Đăng nhập\n\n| Mục | Nội dung |\n|---|---|\n| Actor | Bạn đọc |\n\n**Luồng chính**\n\n1. Mở trang.\n2. Xác thực.\n\n\
             **Tiêu chí chấp nhận**\n\n- Khi xác thực đúng thì vào trang chủ.\n\n## Quy tắc\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Mỗi người 3 cuốn |\n",
        ));
        let [login, rule] = &items[..] else {
            panic!("{items:?}");
        };
        assert_eq!(login.priority, "Cao");
        assert_eq!((login.body.len(), login.criteria.len()), (3, 1));
        assert_eq!((&*rule.id, &*rule.title), ("BR01", "Mỗi người 3 cuốn"));
    }

    #[test]
    fn criteria_are_cut_into_what_happens_and_what_comes_of_it() {
        let scene = |text: &str| {
            let criterion = Criterion {
                id: String::new(),
                text: text.into(),
            };
            let Scene { given, when, then } = criterion.scene();
            format!(
                "{} > {} > {}",
                given.join("|"),
                when.join("|"),
                then.join("|")
            )
        };
        assert_eq!(scene("Khi A thì B."), " > A > B.");
        assert_eq!(scene("Cho X / Khi A / Thì B"), "X > A > B");
        assert_eq!(
            scene("Given X\nAnd Y\nWhen A\nThen B\nAnd C"),
            "X|Y > A > B|C"
        );
        assert_eq!(scene("Báo lỗi khi mất mạng"), " >  > Báo lỗi khi mất mạng");
        assert_eq!(
            scene("Cho phép hủy khi còn 24 giờ"),
            " >  > Cho phép hủy khi còn 24 giờ"
        );
    }

    #[test]
    fn criteria_can_have_a_column_for_each_part() {
        let rows = read(
            "| Mã | Cho | Khi | Thì |\n|---|---|---|---|\n| AC01 | lịch còn trống | bấm Đặt | lịch được lưu |\n",
        );
        let [Block::Table(rows)] = &rows[..] else {
            panic!("{rows:?}");
        };
        let found = criteria_in_rows(rows);
        assert_eq!(found[0].id, "AC01");
        assert_eq!(
            found[0].text,
            "Cho lịch còn trống\nKhi bấm Đặt\nThì lịch được lưu"
        );
    }

    #[test]
    fn long_titles_are_cut() {
        let wish = "As a user, I want to log in so that I can read";
        assert_eq!(shorter(wish), "Log in");
        let long = shorter(&"chữ ".repeat(100));
        assert!(long.ends_with('…') && long.chars().count() <= 200);
    }
}
