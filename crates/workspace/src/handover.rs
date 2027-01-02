//! Hands a document over to other programs: tests to tools for testing, stories to tools for planning, and
//! everything to browsers and wikis.

use std::{collections::HashSet, sync::LazyLock};

use fuku_diagram::{Diagram, KINDS, title as title_of};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{
    Files, Project, Result,
    cases::{Case, Criterion, Item, Scene, Work, family, items, tests},
    checks::ID,
    excel::{Sheet, write_sheets},
    grid::{Grid, Row},
    html,
    layout::is_caption,
    markdown::{Block, Span, linked, options, parse, plain, without_sources},
    packed::packed,
    prototype::{self, Prototype},
    skills::id_of,
    word::escape,
};

/// What a document can be written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Program {
    AzureTests,
    Testrail,
    Xray,
    Zephyr,
    /// A table with a row for every step, for programs that let the user say what a column is.
    Steps,
    Jira,
    AzureBoards,
    Gherkin,
    Web,
    /// The wireframes, with buttons that lead from one to the next.
    Prototype,
    Markdown,
}

/// The processes of Azure Boards have their own names for the same work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Process {
    #[default]
    Agile,
    Scrum,
    Basic,
    Cmmi,
}

/// What the user has chosen for the file.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Wishes {
    /// Where new tests belong in Azure DevOps: the name of the project, or a path in it.
    pub area: String,
    pub process: Process,
    /// Kinds of ids to take, such as US. Without any, Fuku chooses.
    pub kinds: Vec<String>,
    /// Titles begin with the id that something has in the document.
    pub ids: bool,
    /// Scenarios use the Vietnamese words for given, when and then.
    pub vietnamese: bool,
    pub sources: bool,
}

/// What a document has for other programs.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Holds {
    /// Wireframes.
    pub screens: usize,
    pub tests: usize,
    pub criteria: usize,
    pub kinds: Vec<Kinds>,
}

/// Everything whose id starts with the same letters.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Kinds {
    pub name: String,
    pub count: usize,
    /// Fuku takes these when the user has not chosen.
    pub usual: bool,
}

/// A file for another program.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Handed {
    #[serde(skip)]
    pub data: Vec<u8>,
    /// How many bytes it has.
    pub size: usize,
    /// The end of its name.
    pub ending: String,
    /// How much is in it, in words.
    pub counts: String,
    /// The names of its columns and its first rows, when it is a table.
    pub rows: Vec<Vec<String>>,
    /// How it begins, when it is a text. A page is there as a whole.
    pub text: String,
    /// What the user should know before using it.
    pub remarks: Vec<String>,
}

/// Rows and characters that are enough to see what a file looks like.
const SHOWN_ROWS: usize = 8;
const SHOWN_CELL: usize = 240;
const SHOWN_TEXT: usize = 3000;
/// A page can be shown as it is, unless it has too many pictures. In bytes.
const LARGEST_SHOWN: usize = 8 * 1024 * 1024;
/// Titles in Azure DevOps and Jira.
const LONGEST_TITLE: usize = 255;
/// Azure Boards takes no more at once.
const MOST_ITEMS: usize = 1000;
const NAMED: usize = 5;
/// Pixels for every unit of a drawing.
const SHARPNESS: f32 = 2.0;

struct Table {
    head: Vec<&'static str>,
    rows: Vec<Vec<String>>,
}

/// How a table is written.
enum Form {
    Excel,
    /// Some programs take the mark at the start of a file for a part of the first name.
    Csv,
    /// Excel only reads Vietnamese right with that mark, and so do the programs of the same maker.
    MarkedCsv,
}

impl Project {
    fn blocks_of(&self, name: &str, version: Option<u32>) -> Result<Vec<Block>> {
        let document = self.documents.load(name, version)?;
        if document.latex() {
            return Err("Tài liệu chuyên nghiệp chỉ xuất được thành PDF hoặc mã LaTeX.".into());
        }
        Ok(parse(&without_sources(&document.text), &self.files).blocks)
    }

    /// What a document has for other programs, so that the user is only offered what makes sense.
    pub fn holds(&self, name: &str, version: Option<u32>) -> Result<Holds> {
        let blocks = self.blocks_of(name, version)?;
        let items = items(&blocks);
        Ok(Holds {
            screens: prototype::count(&blocks),
            tests: tests(&blocks).len(),
            criteria: items.iter().map(|item| item.criteria.len()).sum(),
            kinds: kinds(&items),
        })
    }

    /// Writes a document for another program.
    pub fn hand_over(
        &self,
        name: &str,
        version: Option<u32>,
        program: Program,
        wishes: &Wishes,
    ) -> Result<Handed> {
        let mut handed = self.handed(name, version, program, wishes)?;
        handed.size = handed.data.len();
        Ok(handed)
    }

    fn handed(
        &self,
        name: &str,
        version: Option<u32>,
        program: Program,
        wishes: &Wishes,
    ) -> Result<Handed> {
        let blocks = self.blocks_of(name, version)?;
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let files = &self.files;
        match program {
            Program::Web => {
                let text = self.documents.load(name, version)?.text;
                let text = if wishes.sources {
                    text
                } else {
                    without_sources(&text)
                };
                let font = self.documents.look().checked().font;
                let page = html::page(stem, &text, files, name.ends_with(".xlsx"), &font);
                let drawings = page.matches("<figure>").count();
                Ok(Handed {
                    data: page.clone().into_bytes(),
                    ending: "html".into(),
                    counts: counted(&[(drawings, "hình")]),
                    text: Some(page)
                        .filter(|page| page.len() < LARGEST_SHOWN)
                        .unwrap_or_default(),
                    ..Handed::default()
                })
            }
            Program::Prototype => {
                if prototype::count(&blocks) == 0 {
                    return Err("Tài liệu này không có wireframe nào.".into());
                }
                let Prototype {
                    page,
                    screens,
                    moves,
                    remarks,
                } = prototype::prototype(stem, &blocks);
                Ok(Handed {
                    data: page.clone().into_bytes(),
                    ending: "html".into(),
                    counts: counted(&[(screens, "màn hình"), (moves, "chỗ bấm được")]),
                    text: page,
                    remarks,
                    ..Handed::default()
                })
            }
            Program::Markdown => {
                let text = without_sources(&self.documents.load(name, version)?.text);
                markdown(stem, &text, files)
            }
            Program::Gherkin => {
                let tests = tests(&blocks);
                let items = chosen(items(&blocks), &wishes.kinds);
                gherkin(&tests, &items, wishes)
            }
            Program::Jira | Program::AzureBoards => {
                let items = chosen(items(&blocks), &wishes.kinds);
                if items.is_empty() {
                    return Err("Chưa có mục nào được chọn. Hãy chọn loại mã cần đưa sang.".into());
                }
                let mut remarks = about_items(&items);
                let (table, form) = if program == Program::Jira {
                    (jira(&items, wishes), Form::Csv)
                } else {
                    if items.len() > MOST_ITEMS {
                        remarks.push(format!(
                            "Azure Boards chỉ nhận {MOST_ITEMS} mục mỗi lần. Hãy chọn bớt loại mã."
                        ));
                    }
                    (azure_boards(&items, wishes), Form::MarkedCsv)
                };
                let epics = items.iter().filter(|item| item.work == Work::Epic).count();
                let counts = [(epics, "epic"), (items.len() - epics, "mục")];
                table.handed(&form, &counts, remarks, files)
            }
            _ => {
                let tests = tests(&blocks);
                if tests.is_empty() {
                    return Err("Tài liệu này không có bảng test case nào. Bảng cần có cột Kết quả mong đợi.".into());
                }
                let (table, form, left_out) = match program {
                    Program::AzureTests => (
                        azure_tests(&tests, wishes),
                        Form::Excel,
                        "Yêu cầu,Ưu tiên,Loại",
                    ),
                    Program::Testrail => (testrail(&tests, wishes), Form::Csv, ""),
                    Program::Xray => (xray(&tests, wishes), Form::Csv, "Loại"),
                    Program::Zephyr => (zephyr(&tests, wishes), Form::Csv, "Loại"),
                    _ => (steps(&tests), Form::Excel, "-"),
                };
                let mut remarks = about_tests(&tests, left_out);
                if program == Program::AzureTests && wishes.area.trim().is_empty() {
                    remarks.insert(
                        0,
                        "Chưa điền Area Path. Azure DevOps không nhận file thiếu cột này.".into(),
                    );
                }
                let count = tests.iter().map(|case| case.steps.len()).sum();
                let counts = [(tests.len(), "test case"), (count, "bước")];
                table.handed(&form, &counts, remarks, files)
            }
        }
    }
}

/// Such as `12 test case, 40 bước`.
fn counted(counts: &[(usize, &str)]) -> String {
    let counts = counts.iter().filter(|(count, _)| *count > 0);
    let counts = counts.map(|(count, name)| format!("{count} {name}"));
    counts.collect::<Vec<_>>().join(", ")
}

fn start(text: &str, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text.into();
    }
    let cut: String = text.chars().take(longest).collect();
    cut.trim_end().to_string() + "…"
}

impl Table {
    fn handed(
        self,
        form: &Form,
        counts: &[(usize, &str)],
        remarks: Vec<String>,
        files: &Files,
    ) -> Result<Handed> {
        let head: Vec<String> = self.head.iter().map(ToString::to_string).collect();
        let rows: Vec<Vec<String>> = [head].into_iter().chain(self.rows).collect();
        let short = |row: &Vec<String>| row.iter().map(|cell| start(cell, SHOWN_CELL)).collect();
        let shown = rows.iter().take(SHOWN_ROWS).map(short).collect();
        let (data, ending) = match form {
            Form::Excel => {
                let sheet = Sheet {
                    name: "Test case".into(),
                    rows,
                    ..Sheet::default()
                };
                (write_sheets(&[sheet], files)?, "xlsx")
            }
            Form::Csv => (csv(&rows).into_bytes(), "csv"),
            Form::MarkedCsv => (format!("\u{feff}{}", csv(&rows)).into_bytes(), "csv"),
        };
        Ok(Handed {
            data,
            ending: ending.into(),
            counts: counted(counts),
            rows: shown,
            remarks,
            ..Handed::default()
        })
    }
}

fn csv(rows: &[Vec<String>]) -> String {
    let cell = |text: &String| {
        if text.contains([',', '"', '\n', '\r']) || text.trim() != text {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text.clone()
        }
    };
    let row = |row: &Vec<String>| row.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n";
    rows.iter().map(row).collect()
}

/// From 1, which cannot wait, to 4.
fn rank(words: &str) -> Option<usize> {
    const WORDS: [(usize, &str); 4] = [
        (
            1,
            "khẩn,rất cao,cao nhất,nghiêm trọng,critical,blocker,highest,urgent,p0,p1",
        ),
        (4, "thấp,low,could,won,minor,trivial,nhỏ,p4,p5"),
        (3, "trung bình,vừa,medium,normal,should,p3"),
        (2, "cao,high,must,major,lớn,p2"),
    ];
    let words = words.to_lowercase();
    let fits = |(_, all): &&(usize, &str)| all.split(',').any(|word| words.contains(word));
    let number = words
        .trim()
        .parse()
        .ok()
        .filter(|number| (1..=4).contains(number));
    number.or_else(|| WORDS.iter().find(fits).map(|(rank, _)| *rank))
}

fn urgency(words: &str, names: [&str; 4]) -> String {
    rank(words).map_or(String::new(), |rank| names[rank - 1].into())
}

const JIRA_PRIORITIES: [&str; 4] = ["Highest", "High", "Medium", "Low"];

fn title(id: &str, name: &str, wishes: &Wishes) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = if wishes.ids && !id.is_empty() && name != id {
        format!("{id} – {name}")
    } else {
        name
    };
    start(&whole, LONGEST_TITLE - 1)
}

/// Where a program has no sections, a title such as `Bỏ trống` needs the name of the field with it.
fn alone(case: &Case) -> String {
    match case.path.last() {
        Some(group) if !case.title.contains(group) => format!("{group} – {}", case.title),
        _ => case.title.clone(),
    }
}

/// What is done in each step, what with, and what is expected. No program takes a step without an action.
fn actions(case: &Case) -> impl Iterator<Item = [String; 3]> {
    case.steps.iter().map(|step| {
        let action = if step.action.is_empty() {
            &case.title
        } else {
            &step.action
        };
        [action.clone(), step.data.clone(), step.expected.clone()]
    })
}

/// For programs that have no place for the data of a step.
fn with_data([action, data, expected]: [String; 3]) -> [String; 2] {
    let action = if data.is_empty() {
        action
    } else {
        format!("{action}\nDữ liệu: {data}")
    };
    [action, expected]
}

fn conditions(case: &Case) -> Option<String> {
    (!case.before.is_empty()).then(|| format!("Tiền điều kiện: {}", case.before))
}

fn strings<const N: usize>(cells: [&str; N]) -> Vec<String> {
    cells.iter().map(ToString::to_string).collect()
}

fn azure_tests(tests: &[Case], wishes: &Wishes) -> Table {
    let mut rows = Vec::new();
    for case in tests {
        let title = title(&case.id, &alone(case), wishes);
        let before = conditions(case).map(|text| [text, String::new()]);
        let steps = before.into_iter().chain(actions(case).map(with_data));
        for ([action, expected], number) in steps.zip(1..) {
            let number = number.to_string();
            let area = wishes.area.trim();
            rows.push(strings([
                "",
                "Test Case",
                &title,
                &number,
                &action,
                &expected,
                area,
                "",
                "Design",
            ]));
        }
    }
    Table {
        head: vec![
            "ID",
            "Work Item Type",
            "Title",
            "Test Step",
            "Step Action",
            "Step Expected",
            "Area Path",
            "Assigned To",
            "State",
        ],
        rows,
    }
}

/// Rows with the fields of a test in the first one, and a step in each.
fn stepped<const N: usize, const M: usize>(
    tests: &[Case],
    fields: impl Fn(&Case) -> [String; N],
    step: impl Fn([String; 3]) -> [String; M],
) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for case in tests {
        for (at, cells) in actions(case).enumerate() {
            let fields = if at == 0 {
                fields(case).to_vec()
            } else {
                vec![String::new(); N]
            };
            rows.push(fields.into_iter().chain(step(cells)).collect());
        }
    }
    rows
}

/// The types that every TestRail has.
fn testrail_type(words: &str) -> &'static str {
    const WORDS: [(&str, &str); 9] = [
        ("Security", "bảo mật,phân quyền,security"),
        ("Performance", "hiệu năng,tải,performance,load"),
        ("Usability", "giao diện,dễ dùng,ui,ux,usability"),
        ("Compatibility", "tương thích,compatib"),
        ("Regression", "hồi quy,regression"),
        ("Smoke & Sanity", "smoke,sanity,khói"),
        ("Acceptance", "chấp nhận,nghiệm thu,uat,acceptance"),
        ("Accessibility", "tiếp cận,accessib"),
        ("Destructive", "phá hủy,destructive"),
    ];
    let words = words.to_lowercase();
    let fits = |(_, all): &&(&str, &str)| all.split(',').any(|word| words.contains(word));
    WORDS
        .iter()
        .find(fits)
        .map_or("Functional", |(name, _)| name)
}

fn testrail(tests: &[Case], wishes: &Wishes) -> Table {
    let fields = |case: &Case| {
        [
            case.places().join(" > "),
            title(&case.id, &case.title, wishes),
            testrail_type(&case.sort).into(),
            urgency(&case.priority, ["Critical", "High", "Medium", "Low"]),
            case.about.clone(),
            case.before.clone(),
        ]
    };
    Table {
        head: vec![
            "Section",
            "Title",
            "Type",
            "Priority",
            "References",
            "Preconditions",
            "Steps (Step)",
            "Steps (Expected Result)",
        ],
        rows: stepped(tests, fields, with_data),
    }
}

fn xray(tests: &[Case], wishes: &Wishes) -> Table {
    let fields = |case: &Case| {
        let about = (!case.about.is_empty()).then(|| format!("Yêu cầu: {}", case.about));
        let lines: Vec<String> = about.into_iter().chain(conditions(case)).collect();
        [
            "Manual".into(),
            title(&case.id, &alone(case), wishes),
            urgency(&case.priority, JIRA_PRIORITIES),
            lines.join("\n"),
        ]
    };
    let mut rows = Vec::new();
    // The number tells which rows belong together.
    for (case, number) in tests.iter().zip(1..) {
        for row in stepped(std::slice::from_ref(case), fields, |step| step) {
            rows.push([number.to_string()].into_iter().chain(row).collect());
        }
    }
    Table {
        head: vec![
            "TCID",
            "Test Type",
            "Summary",
            "Priority",
            "Description",
            "Action",
            "Data",
            "Expected Result",
        ],
        rows,
    }
}

fn zephyr(tests: &[Case], wishes: &Wishes) -> Table {
    let fields = |case: &Case| {
        let about = if case.about.is_empty() {
            String::new()
        } else {
            format!("Yêu cầu: {}", case.about)
        };
        let folders = case.places().into_iter();
        let folders = folders.map(|name| format!("/{}", name.replace('/', "-")));
        [
            title(&case.id, &case.title, wishes),
            "Draft".into(),
            case.before.clone(),
            about,
            folders.collect(),
            urgency(&case.priority, ["High", "High", "Normal", "Low"]),
        ]
    };
    Table {
        head: vec![
            "Name",
            "Status",
            "Precondition",
            "Objective",
            "Folder",
            "Priority",
            "Step",
            "Test Data",
            "Expected Result",
        ],
        rows: stepped(tests, fields, |step| step),
    }
}

fn steps(tests: &[Case]) -> Table {
    let mut rows = Vec::new();
    for case in tests {
        let more = case
            .more
            .iter()
            .map(|(name, text)| format!("{name}: {text}"));
        let more = more.collect::<Vec<_>>().join("\n");
        for ([action, data, expected], number) in actions(case).zip(1..) {
            let number = number.to_string();
            rows.push(strings([
                &case.id,
                &case.places().join(" > "),
                &case.title,
                &case.about,
                &case.before,
                &case.priority,
                &case.sort,
                &number,
                &action,
                &data,
                &expected,
                &more,
            ]));
        }
    }
    Table {
        head: vec![
            "ID",
            "Suite",
            "Title",
            "Requirement",
            "Preconditions",
            "Priority",
            "Type",
            "Step No",
            "Step",
            "Test Data",
            "Expected Result",
            "Note",
        ],
        rows,
    }
}

/// `3 test chưa có …: TC01, TC02, TC03`, when there are some.
fn remark<'a>(found: impl Iterator<Item = &'a str>, what: &str) -> Option<String> {
    let found: Vec<&str> = found.collect();
    let names = found
        .iter()
        .take(NAMED)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    let more = if found.len() > NAMED { "…" } else { "" };
    (!found.is_empty()).then(|| format!("{} {what}: {names}{more}", found.len()))
}

/// The mark of what the agent could not find in the sources.
const UNSURE: &str = "cần xác nhận";

/// `left_out` names what the program has no place for. A dash stands for nothing at all.
fn about_tests(tests: &[Case], left_out: &str) -> Vec<String> {
    let name = |case: &'_ Case| {
        if case.id.is_empty() {
            case.title.clone()
        } else {
            case.id.clone()
        }
    };
    let which = |fits: &dyn Fn(&Case) -> bool| {
        tests
            .iter()
            .filter(|case| fits(case))
            .map(name)
            .collect::<Vec<_>>()
    };
    let without = which(&|case| case.steps.iter().all(|step| step.expected.is_empty()));
    let idle =
        which(&|case| !case.id.is_empty() && case.steps.iter().all(|step| step.action.is_empty()));
    let unsure = which(&|case| {
        let steps = case
            .steps
            .iter()
            .any(|step| step.expected.contains(UNSURE) || step.action.contains(UNSURE));
        steps || case.before.contains(UNSURE) || case.title.contains(UNSURE)
    });
    let mut seen = HashSet::new();
    let twice = which(&|case| !case.id.is_empty())
        .into_iter()
        .filter(|id| !seen.insert(id.clone()));
    let twice: Vec<String> = twice.collect();
    let lists = [
        (without, "test chưa có kết quả mong đợi"),
        (idle, "test chưa có bước nào"),
        (twice, "mã bị dùng nhiều lần"),
        (unsure, "test còn chỗ giả định, cần xác nhận"),
    ];
    let mut remarks: Vec<String> = lists
        .iter()
        .filter_map(|(found, what)| remark(found.iter().map(|name| &**name), what))
        .collect();
    let used = |name: &&str| match *name {
        "Yêu cầu" => tests.iter().any(|case| !case.about.is_empty()),
        "Ưu tiên" => tests.iter().any(|case| !case.priority.is_empty()),
        "Loại" => tests.iter().any(|case| !case.sort.is_empty()),
        _ => false,
    };
    let mut lost: Vec<String> = left_out.split(',').filter(used).map(Into::into).collect();
    if left_out != "-" {
        for (name, _) in tests.iter().flat_map(|case| &case.more) {
            if !lost.contains(name) {
                lost.push(name.clone());
            }
        }
    }
    if !lost.is_empty() {
        remarks.push(format!(
            "Công cụ này không có chỗ cho cột {}.",
            lost.join(", ")
        ));
    }
    remarks
}

fn about_items(items: &[Item]) -> Vec<String> {
    let whole = items
        .iter()
        .filter(|item| ["US", "UC"].contains(&family(&item.id)));
    let without = whole
        .filter(|item| item.criteria.is_empty())
        .map(|item| &*item.id);
    let drawn = |item: &&Item| {
        item.body
            .iter()
            .any(|block| matches!(block, Block::Diagram(_) | Block::Picture { .. }))
    };
    let drawn = items.iter().filter(drawn).map(|item| {
        if item.id.is_empty() {
            &*item.title
        } else {
            &*item.id
        }
    });
    let lists = [
        remark(without, "mục chưa có acceptance criteria"),
        remark(drawn, "mục có hình, file CSV không mang theo hình được"),
    ];
    lists.into_iter().flatten().collect()
}

/// Kinds that are work for somebody, the most telling first.
const USUAL: [&str; 7] = ["US", "UC", "FR", "REQ", "YC", "BUG", "DEF"];

fn kinds(items: &[Item]) -> Vec<Kinds> {
    let mut found: Vec<Kinds> = Vec::new();
    for item in items.iter().filter(|item| !item.id.is_empty()) {
        let name = family(&item.id);
        match found.iter_mut().find(|kind| kind.name == name) {
            Some(kind) => kind.count += 1,
            None => found.push(Kinds {
                name: name.into(),
                count: 1,
                usual: false,
            }),
        }
    }
    let first = USUAL
        .iter()
        .find_map(|name| found.iter().position(|kind| kind.name == *name));
    if let Some(at) = first {
        found[at].usual = true;
    }
    found
}

/// The items of these kinds. Each epic stands before what belongs to it, and what has none comes last.
fn chosen(all: Vec<Item>, wanted: &[String]) -> Vec<Item> {
    let usual = kinds(&all).into_iter().filter(|kind| kind.usual);
    let usual: Vec<String> = usual.map(|kind| kind.name).collect();
    let wanted = if wanted.is_empty() { &usual } else { wanted };
    let takes = |item: &Item| wanted.iter().any(|name| name == family(&item.id));
    let is_epic = |item: &Item| item.work == Work::Epic;
    let (mut epics, items): (Vec<Item>, Vec<Item>) = all.into_iter().partition(is_epic);
    let mut left: Vec<Item> = items.into_iter().filter(takes).collect();
    for item in left.iter().filter(|item| !item.within.is_empty()) {
        // Some are only named in a column.
        if !epics.iter().any(|epic| belongs(item, epic)) {
            epics.push(Item::new("", Work::Epic, &item.within, ""));
        }
    }
    let mut found = Vec::new();
    for epic in epics {
        let (own, others): (Vec<Item>, _) = left.into_iter().partition(|item| belongs(item, &epic));
        left = others;
        if !own.is_empty() || takes(&epic) {
            found.push(epic);
            found.extend(own);
        }
    }
    found.extend(left);
    found
}

/// A column can name an epic by its title, by its id or by both.
fn belongs(item: &Item, epic: &Item) -> bool {
    let within = item.within.trim();
    let by_id = !epic.id.is_empty() && ID.find(within).is_some_and(|id| id.as_str() == epic.id);
    !within.is_empty() && (within == epic.title || by_id)
}

/// Joins lines where a line break would end a cell or a step.
fn flat(text: &str) -> String {
    let mut line = String::new();
    for part in text.lines().map(str::trim).filter(|part| !part.is_empty()) {
        if !line.is_empty() {
            let ended = line.ends_with(['.', ',', ';', ':', '!', '?']);
            line.push_str(if ended { " " } else { "; " });
        }
        line.push_str(part);
    }
    line
}

/// Drawings cannot go along in a table. What they are called stands in for them.
fn without_drawings(blocks: &[Block]) -> Vec<Block> {
    let mut found = Vec::new();
    let mut rest = blocks.iter().peekable();
    while let Some(block) = rest.next() {
        let name = match block {
            Block::Diagram((kind, _)) => title_of(kind).to_string(),
            Block::Picture { text, path } if text.is_empty() => path.clone(),
            Block::Picture { text, .. } => text.clone(),
            Block::List { start, items } => {
                let items = items.iter().map(|item| without_drawings(item)).collect();
                let start = *start;
                found.push(Block::List { start, items });
                continue;
            }
            Block::Steps { head, start, items } => {
                found.push(Block::Steps {
                    head: head.clone(),
                    start: *start,
                    items: items.iter().map(|item| without_drawings(item)).collect(),
                });
                continue;
            }
            Block::Quote(blocks) => {
                found.push(Block::Quote(without_drawings(blocks)));
                continue;
            }
            block => {
                found.push(block.clone());
                continue;
            }
        };
        let name = match rest.next_if(|next| is_caption(next)) {
            Some(Block::Paragraph(spans)) => plain(spans).trim().into(),
            _ => name,
        };
        found.push(Block::Paragraph(vec![Span {
            text: format!("({name}: xem trong tài liệu)"),
            italic: true,
            ..Span::default()
        }]));
    }
    found
}

/// The markup that Jira understands in an imported text.
fn wiki(blocks: &[Block]) -> String {
    let mut text = String::new();
    for block in blocks {
        let part = match block {
            Block::Heading(_, spans) => format!("h4. {}", flat(&wiki_words(spans))),
            Block::Paragraph(spans) => wiki_words(spans),
            Block::List { start, items } => wiki_list(start.is_some(), items, ""),
            Block::Steps { items, .. } => wiki_list(true, items, ""),
            Block::Table(rows) => wiki_table(&Grid::of(rows)),
            Block::Code(code) => format!("{{noformat}}\n{code}\n{{noformat}}"),
            Block::Quote(blocks) => format!("{{quote}}\n{}\n{{quote}}", wiki(blocks).trim_end()),
            _ => continue,
        };
        text.push_str(part.trim_end());
        text.push_str("\n\n");
    }
    text
}

fn wiki_table(grid: &Grid) -> String {
    let words = |cell: &[Span]| flat(&wiki_words(cell)).replace('|', "\\|");
    let row = |row: &Row| {
        let line = if matches!(row, Row::Head(_)) {
            "||"
        } else {
            "|"
        };
        let cells: Vec<String> = match row {
            // Cells cannot be joined here.
            Row::Title(name) | Row::Group(_, name) => {
                let mut cells = vec![String::new(); grid.width];
                cells[0] = format!("*{}*", words(name).replace('*', ""));
                cells
            }
            Row::Head(cells) | Row::Cells(cells) => cells.iter().map(|cell| words(cell)).collect(),
        };
        let cells = cells.into_iter();
        let cells = cells.map(|text| if text.is_empty() { " ".into() } else { text });
        format!("{line}{}{line}", cells.collect::<Vec<_>>().join(line))
    };
    let rows: Vec<String> = grid.rows.iter().map(row).collect();
    rows.join("\n")
}

fn wiki_list(numbered: bool, items: &[Vec<Block>], around: &str) -> String {
    let mark = format!("{around}{}", if numbered { '#' } else { '*' });
    let mut lines = Vec::new();
    for item in items {
        let mut words = Vec::new();
        let mut inner = Vec::new();
        for block in item {
            match block {
                Block::List { start, items } => {
                    inner.push(wiki_list(start.is_some(), items, &mark));
                }
                block => words.push(flat(&wiki(std::slice::from_ref(block)))),
            }
        }
        lines.push(format!("{mark} {}", words.join(" ")));
        lines.extend(inner);
    }
    lines.join("\n")
}

fn wiki_words(spans: &[Span]) -> String {
    let mut text = String::new();
    for span in spans {
        // What starts a macro or a link has to stay text.
        let words = span.text.replace('{', "\\{").replace('[', "\\[");
        let core = words.trim();
        let marks = [(span.bold, '*'), (span.italic, '_'), (span.strike, '-')];
        let marks: String = marks
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, mark)| *mark)
            .collect();
        if core.is_empty() || marks.is_empty() {
            text.push_str(&words);
            continue;
        }
        // Marks have to touch the words.
        let (before, rest) = words.split_at(words.len() - words.trim_start().len());
        let after = &rest[core.len()..];
        let closing: String = marks.chars().rev().collect();
        text.push_str(&format!("{before}{marks}{core}{closing}{after}"));
    }
    text
}

fn wiki_criteria(criteria: &[Criterion]) -> String {
    let mut lines = vec!["h4. Acceptance criteria".to_string()];
    for Criterion { id, text } in criteria {
        let parts: Vec<&str> = text.lines().collect();
        let id = if id.is_empty() {
            String::new()
        } else {
            format!("*{id}* ")
        };
        if let [part] = parts[..] {
            lines.push(format!("* {id}{part}"));
            continue;
        }
        let (first, rest) = if id.is_empty() {
            (parts[0], &parts[1..])
        } else {
            ("", &parts[..])
        };
        lines.push(format!("* {id}{first}").trim_end().into());
        lines.extend(rest.iter().map(|part| format!("** {part}")));
    }
    lines.join("\n")
}

fn jira(items: &[Item], wishes: &Wishes) -> Table {
    let mut rows = Vec::new();
    let mut epic: Option<(&Item, String)> = None;
    for (item, number) in items.iter().zip(1..) {
        let number = number.to_string();
        let parent = epic.as_ref().filter(|(epic, _)| belongs(item, epic));
        let parent = parent.map_or(String::new(), |(_, number)| number.clone());
        let kind = match item.work {
            Work::Epic => "Epic",
            Work::Story => "Story",
            Work::Bug => "Bug",
        };
        let mut text = wiki(&without_drawings(&item.body));
        if !item.criteria.is_empty() {
            text.push_str(&wiki_criteria(&item.criteria));
        }
        rows.push(vec![
            number.clone(),
            kind.into(),
            parent,
            title(&item.id, &item.title, wishes),
            urgency(&item.priority, JIRA_PRIORITIES),
            text.trim().into(),
        ]);
        if item.work == Work::Epic {
            epic = Some((item, number));
        }
    }
    Table {
        head: vec![
            "Issue Id",
            "Issue Type",
            "Parent",
            "Summary",
            "Priority",
            "Description",
        ],
        rows,
    }
}

impl Process {
    /// What a story is called, and what stands right above it.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Agile => ("User Story", "Feature"),
            Self::Scrum => ("Product Backlog Item", "Feature"),
            Self::Basic => ("Issue", "Epic"),
            Self::Cmmi => ("Requirement", "Feature"),
        }
    }
}

fn html_criteria(criteria: &[Criterion]) -> String {
    let one = |Criterion { id, text }: &Criterion| {
        let id = if id.is_empty() {
            String::new()
        } else {
            format!("<strong>{}</strong> ", escape(id))
        };
        let lines = text.lines().map(escape).collect::<Vec<_>>();
        format!("<li>{id}{}</li>", lines.join("<br>"))
    };
    let all: String = criteria.iter().map(one).collect();
    if all.is_empty() {
        all
    } else {
        format!("<ul>{all}</ul>")
    }
}

fn azure_boards(items: &[Item], wishes: &Wishes) -> Table {
    let (story, epic) = wishes.process.names();
    let nested = items.iter().any(|item| item.work == Work::Epic);
    let bugs = items.iter().any(|item| item.work == Work::Bug) && wishes.process != Process::Basic;
    // Only these have a field of their own for them.
    let apart = matches!(wishes.process, Process::Agile | Process::Scrum);
    // Numbers count from 1 even when nothing in the document is that urgent.
    let ranks = items.iter().filter_map(|item| rank(&item.priority));
    let shift = usize::from(ranks.min().is_some_and(|rank| rank > 1));
    let mut rows = Vec::new();
    let mut above: Option<&Item> = None;
    for item in items {
        let name = title(&item.id, &item.title, wishes);
        let kind = match item.work {
            Work::Epic => epic,
            Work::Bug if bugs => "Bug",
            _ => story,
        };
        let below = above.is_some_and(|epic| belongs(item, epic));
        let priority =
            rank(&item.priority).map_or(String::new(), |rank| (rank - shift).max(1).to_string());
        let (mut text, mut criteria) = (
            html::fragment(&without_drawings(&item.body)),
            html_criteria(&item.criteria),
        );
        if !(apart || criteria.is_empty()) {
            text.push_str(&format!(
                "<p><strong>Acceptance criteria</strong></p>{criteria}"
            ));
            criteria.clear();
        }
        let mut row = vec![kind.to_string()];
        row.extend(match (nested, below) {
            (false, _) => vec![name],
            (true, false) => vec![name, String::new()],
            (true, true) => vec![String::new(), name],
        });
        row.push(priority);
        if apart {
            row.push(criteria);
        }
        let repro = bugs && item.work == Work::Bug;
        row.push(if repro { String::new() } else { text.clone() });
        if bugs {
            row.push(if repro { text } else { String::new() });
        }
        rows.push(row);
        if item.work == Work::Epic {
            above = Some(item);
        }
    }
    let mut head = vec!["Work Item Type"];
    head.extend(if nested {
        vec!["Title 1", "Title 2"]
    } else {
        vec!["Title"]
    });
    head.push("Priority");
    if apart {
        head.push("Acceptance Criteria");
    }
    head.push("Description");
    if bugs {
        head.push("Repro Steps");
    }
    Table { head, rows }
}

/// The words of Gherkin.
struct Words {
    /// The first line of a file that is not in English.
    language: &'static str,
    feature: &'static str,
    scenario: &'static str,
    given: &'static str,
    when: &'static str,
    then: &'static str,
    and: &'static str,
}

const ENGLISH: Words = Words {
    language: "",
    feature: "Feature",
    scenario: "Scenario",
    given: "Given",
    when: "When",
    then: "Then",
    and: "And",
};
const VIETNAMESE: Words = Words {
    language: "# language: vi\n",
    feature: "Tính năng",
    scenario: "Kịch bản",
    given: "Cho",
    when: "Khi",
    then: "Thì",
    and: "Và",
};

impl Words {
    /// `parts` go together with the word that starts them.
    fn scenario(&self, tags: &[&str], name: &str, parts: &[(&str, Vec<String>)]) -> String {
        let mut text = String::from("\n");
        if !tags.is_empty() {
            let tags: Vec<String> = tags.iter().map(|tag| format!("@{tag}")).collect();
            text.push_str(&format!("  {}\n", tags.join(" ")));
        }
        text.push_str(&format!("  {}: {}\n", self.scenario, flat(name)));
        let mut before = "";
        for (word, lines) in parts {
            for line in lines
                .iter()
                .map(|line| flat(line))
                .filter(|line| !line.is_empty())
            {
                let word = if *word == before { self.and } else { word };
                text.push_str(&format!("    {word} {line}\n"));
                before = if word == self.and { before } else { word };
            }
        }
        text
    }

    fn test(&self, case: &Case) -> String {
        let ids = ID.find_iter(&case.about).map(|id| id.as_str());
        let own = (!case.id.is_empty()).then_some(&*case.id);
        let tags: Vec<&str> = own.into_iter().chain(ids).collect();
        let lines = |text: &str| text.lines().map(Into::into).collect::<Vec<String>>();
        let mut parts = vec![(self.given, lines(&case.before))];
        for [action, data, expected] in actions(case) {
            let action = if data.is_empty() {
                action
            } else {
                format!("{}: {}", flat(&action), flat(&data))
            };
            parts.push((self.when, vec![action]));
            parts.push((self.then, lines(&expected)));
        }
        self.scenario(&tags, &alone(case), &parts)
    }

    /// `all` belong together, so that their names have to differ.
    fn criterion(&self, criterion: &Criterion, all: &[Criterion]) -> String {
        let scene = criterion.scene();
        let name = scene.when.first().or(scene.then.first());
        let mut name = name.cloned().unwrap_or_default();
        let twice = all.iter().filter(|other| other.scene().when == scene.when);
        if let (Some(given), true) = (scene.given.first(), twice.count() > 1) {
            name = format!("{given} – {name}");
        }
        let Scene { given, when, then } = scene;
        let mut chars = name.chars();
        let first = chars.next().into_iter().flat_map(char::to_uppercase);
        let name: String = first.chain(chars).collect();
        let tag = (!criterion.id.is_empty()).then_some(&*criterion.id);
        let tags: Vec<&str> = tag.into_iter().collect();
        self.scenario(
            &tags,
            &name,
            &[(self.given, given), (self.when, when), (self.then, then)],
        )
    }
}

/// One file for each group of tests, or for each story when there are no tests.
fn gherkin(tests: &[Case], items: &[Item], wishes: &Wishes) -> Result<Handed> {
    let words = if wishes.vietnamese {
        &VIETNAMESE
    } else {
        &ENGLISH
    };
    let mut features: Vec<(String, String)> = Vec::new();
    let mut count = 0;
    let mut add = |name: String, text: String| {
        count += 1;
        match features.iter_mut().find(|(known, _)| *known == name) {
            Some((_, all)) => all.push_str(&text),
            None => features.push((name, text)),
        }
    };
    for case in tests {
        let group = if case.group.is_empty() {
            "Test case".into()
        } else {
            case.group.clone()
        };
        add(group, words.test(case));
    }
    if tests.is_empty() {
        for item in items {
            let name = title(
                &item.id,
                &item.title,
                &Wishes {
                    ids: true,
                    ..Wishes::default()
                },
            );
            for criterion in &item.criteria {
                add(name.clone(), words.criterion(criterion, &item.criteria));
            }
        }
    }
    if features.is_empty() {
        return Err("Tài liệu này không có test case hay acceptance criteria nào.".into());
    }
    let counts = counted(&[(count, "scenario"), (features.len(), "feature")]);
    let mut taken = HashSet::new();
    let mut files: Vec<(String, String)> = Vec::new();
    for (name, scenarios) in features {
        let mut file = id_of(&name);
        while !taken.insert(file.clone()) {
            file.push_str("-1");
        }
        let text = format!(
            "{}{}: {}\n{scenarios}",
            words.language,
            words.feature,
            flat(&name)
        );
        files.push((format!("{file}.feature"), text));
    }
    let text = start(&files[0].1, SHOWN_TEXT);
    let remarks = if tests.is_empty() {
        Vec::new()
    } else {
        about_tests(tests, "Ưu tiên,Loại")
    };
    let (data, ending) = match &files[..] {
        [(_, text)] => (text.clone().into_bytes(), "feature"),
        _ => (packed(&files).map_err(not_packed)?, "zip"),
    };
    Ok(Handed {
        data,
        ending: ending.into(),
        counts,
        text,
        remarks,
        ..Handed::default()
    })
}

fn not_packed(error: std::io::Error) -> String {
    format!("Không tạo được file zip: {error}")
}

/// Markdown that other programs can show: with pictures in place of what only Fuku can draw.
fn markdown(stem: &str, text: &str, files: &Files) -> Result<Handed> {
    static CONTENTS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?im)^\[toc\][ \t]*\n*").unwrap());
    let text = CONTENTS.replace_all(text, "");
    let text = linked(&text);
    let mut pictures: Vec<(String, Vec<u8>)> = Vec::new();
    let mut written = String::new();
    let mut done = 0;
    let mut events = Parser::new_ext(&text, options()).into_offset_iter();
    while let Some((event, range)) = events.next() {
        let block = matches!(event, Event::Start(Tag::CodeBlock(_)));
        let found = match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(kind))) => {
                let inside = events.by_ref().map(|(event, _)| event);
                let inside = inside.take_while(|event| !matches!(event, Event::End(_)));
                let drawing: String = inside
                    .filter_map(|event| match event {
                        Event::Text(text) => Some(text.into_string()),
                        _ => None,
                    })
                    .collect();
                let known = KINDS
                    .contains(&&*kind)
                    .then(|| Diagram::parse(&kind, &drawing));
                known.and_then(Result::ok).and_then(|diagram| {
                    let data = diagram.draw().png(SHARPNESS).ok()?;
                    Some((title_of(&kind).to_string(), "png", data))
                })
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let picture = files.picture(&dest_url).ok();
                let words = text[range.clone()].trim_start_matches("![");
                let words = words.split_once(']').map_or("", |(words, _)| words);
                picture.map(|(kind, data)| (words.to_string(), kind, data))
            }
            _ => None,
        };
        if let Some((words, kind, data)) = found {
            let path = format!("images/{:02}.{kind}", pictures.len() + 1);
            written.push_str(&text[done..range.start]);
            written.push_str(&format!("![{words}]({path})"));
            done = range.end;
            // A caption right below would become one paragraph with it.
            let below = text[done..].strip_prefix('\n');
            if block && below.is_some_and(|below| !below.starts_with('\n')) {
                written.push('\n');
            }
            pictures.push((path, data));
        }
    }
    written.push_str(&text[done..]);
    let shown = start(&written, SHOWN_TEXT);
    let counts = counted(&[(pictures.len(), "hình")]);
    let (data, ending) = if pictures.is_empty() {
        (written.into_bytes(), "md")
    } else {
        pictures.insert(0, (format!("{stem}.md"), written.into_bytes()));
        (packed(&pictures).map_err(not_packed)?, "zip")
    };
    Ok(Handed {
        data,
        ending: ending.into(),
        counts,
        text: shown,
        ..Handed::default()
    })
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use tempfile::TempDir;

    use super::*;

    const TESTS: &str = "# UC01 Đăng nhập\n\n\
        | Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại |\n\
        |---|---|---|---|---|---|---|---|---|\n\
        | TC_01 | UC01, BR11 | Đăng nhập đúng | An có tài khoản | 1. Mở trang<br>2. Nhập email | an@truong.example | Trang chủ, có tên An [[a.txt:1]] | Cao | Đúng |\n\
        | TC_02 | UC01 | Sai mật khẩu | | 1. Nhập mật khẩu sai | | | Thấp | Phân quyền |\n\n\
        # UC02 Cho mượn\n\n\
        | Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ghi chú |\n|---|---|---|---|---|---|\n\
        | TC_03 | UC02 | Quét thẻ | Quét thẻ | Hiện tên (Giả định, cần xác nhận) | Máy số 2 |\n";
    const STORIES: &str = "# User story\n\n## Epic: Truy cập\n\n### US01 – Đăng nhập\n\n**Là** học sinh, **tôi muốn** đăng nhập [[a.txt:1]].\n\n\
        **Ưu tiên:** Must\n\n```states\n[*] -> Mới\n```\n*Hình 1. Vòng đời*\n\n| Mã | Tiêu chí chấp nhận |\n|---|---|\n\
        | AC01.1 | Cho học sinh có tài khoản<br>Khi xác thực đúng<br>Thì trang chủ mở ra |\n\n\
        ## Danh sách\n\n| Epic | Mã | Tên story | Ưu tiên |\n|---|---|---|---|\n| Truy cập | US01 | Đăng nhập | Must |\n| Quầy | US02 | Cho mượn | Should |\n| | US03 | Đổi & trả | Could |\n\n\
        ## Quy tắc\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Mỗi người 3 cuốn |\n";

    fn project(name: &str, text: &str) -> (TempDir, std::sync::Arc<Project>) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.txt"), "Nguồn\n").unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        project.documents.save(name, text, &project.files).unwrap();
        (folder, project)
    }

    fn handed(name: &str, text: &str, program: Program, wishes: &Wishes) -> Handed {
        let (_folder, project) = project(name, text);
        project.hand_over(name, None, program, wishes).unwrap()
    }

    fn ids() -> Wishes {
        Wishes {
            ids: true,
            ..Wishes::default()
        }
    }

    fn text(handed: &Handed) -> String {
        String::from_utf8(handed.data.clone()).unwrap()
    }

    #[test]
    fn the_user_is_told_what_a_document_has_for_others() {
        let (_folder, project) = project("Test case.xlsx", TESTS);
        let holds = project.holds("Test case.xlsx", None).unwrap();
        assert_eq!((holds.tests, holds.kinds.len()), (3, 0));
        let (_folder, project) = super::tests::project("User story.docx", STORIES);
        let holds = project.holds("User story.docx", None).unwrap();
        assert_eq!((holds.tests, holds.criteria), (0, 1));
        let kinds = holds
            .kinds
            .iter()
            .map(|kind| (&*kind.name, kind.count, kind.usual));
        assert_eq!(
            kinds.collect::<Vec<_>>(),
            [("US", 3, true), ("BR", 1, false)]
        );
    }

    #[test]
    fn azure_devops_gets_a_row_for_every_step() {
        let wishes = Wishes {
            area: "Thư viện".into(),
            ..ids()
        };
        let handed = handed("Test case.xlsx", TESTS, Program::AzureTests, &wishes);
        assert_eq!(
            (&*handed.ending, &*handed.counts),
            ("xlsx", "3 test case, 4 bước")
        );
        assert_eq!(
            handed.rows[0][..4],
            ["ID", "Work Item Type", "Title", "Test Step"]
        );
        let title = "TC_01 – Đăng nhập đúng";
        let row = |number, action, expected| {
            [
                "",
                "Test Case",
                title,
                number,
                action,
                expected,
                "Thư viện",
                "",
                "Design",
            ]
        };
        assert_eq!(
            handed.rows[1],
            row("1", "Tiền điều kiện: An có tài khoản", "")
        );
        assert_eq!(handed.rows[2], row("2", "Mở trang", ""));
        let action = "Nhập email\nDữ liệu: an@truong.example";
        assert_eq!(handed.rows[3], row("3", action, "Trang chủ, có tên An"));
        assert_eq!(
            handed.remarks,
            [
                "1 test chưa có kết quả mong đợi: TC_02",
                "1 test còn chỗ giả định, cần xác nhận: TC_03",
                "Công cụ này không có chỗ cho cột Yêu cầu, Ưu tiên, Loại, Ghi chú."
            ]
        );
        let without = super::tests::handed("Test case.xlsx", TESTS, Program::AzureTests, &ids());
        assert!(without.remarks[0].contains("Area Path"));
    }

    #[test]
    fn tables_for_testers_are_plain_csv() {
        let testrail = handed("Test case.xlsx", TESTS, Program::Testrail, &ids());
        assert_eq!(
            text(&testrail).lines().take(4).collect::<Vec<_>>(),
            [
                "Section,Title,Type,Priority,References,Preconditions,Steps (Step),Steps (Expected Result)",
                "UC01 Đăng nhập,TC_01 – Đăng nhập đúng,Functional,High,\"UC01, BR11\",An có tài khoản,Mở trang,",
                ",,,,,,\"Nhập email",
                "Dữ liệu: an@truong.example\",\"Trang chủ, có tên An\"",
            ]
        );
        assert!(text(&testrail).contains("TC_02 – Sai mật khẩu,Security,Low"));
        let xray = handed("Test case.xlsx", TESTS, Program::Xray, &Wishes::default());
        assert_eq!(xray.rows[1][..4], ["1", "Manual", "Đăng nhập đúng", "High"]);
        assert_eq!(
            xray.rows[1][4],
            "Yêu cầu: UC01, BR11\nTiền điều kiện: An có tài khoản"
        );
        assert_eq!(
            xray.rows[2],
            [
                "1",
                "",
                "",
                "",
                "",
                "Nhập email",
                "an@truong.example",
                "Trang chủ, có tên An"
            ]
        );
        let zephyr = handed("Test case.xlsx", TESTS, Program::Zephyr, &ids());
        assert_eq!(zephyr.rows[1][4], "/UC01 Đăng nhập");
        let steps = handed("Test case.xlsx", TESTS, Program::Steps, &ids());
        assert_eq!(steps.rows[4][11], "Ghi chú: Máy số 2");
        assert_eq!(steps.remarks.len(), 2);
    }

    #[test]
    fn groups_of_tests_become_sections_or_part_of_the_title() {
        const SCREEN: &str = "# Đăng ký\n\n| Mã | Mục đích | Các bước | Kết quả mong đợi |\n|---|---|---|---|\n\
            | # Giao diện |\n| ## Textbox Họ/tên |\n| TC_01 | Bỏ trống | Bấm Lưu | Báo lỗi |\n";
        let rows = |program| handed("Test case.xlsx", SCREEN, program, &ids()).rows;
        assert_eq!(
            rows(Program::Testrail)[1][..2],
            ["Đăng ký > Giao diện > Textbox Họ/tên", "TC_01 – Bỏ trống"]
        );
        assert_eq!(
            rows(Program::Zephyr)[1][4],
            "/Đăng ký/Giao diện/Textbox Họ-tên"
        );
        let title = "TC_01 – Textbox Họ/tên – Bỏ trống";
        assert_eq!(rows(Program::AzureTests)[1][2], title);
        assert_eq!(rows(Program::Xray)[1][2], title);
    }

    #[test]
    fn jira_shows_groups_and_steps_in_its_own_way() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let text = "| Đầu vào | |\n|---|---|\n| **Trường** | **Kiểu** |\n| # Người dùng |\n| email | String |\n\n\
            | STT | Xử lý |\n|---|---|\n\n1. Tìm lịch\n   - Không có: báo lỗi\n2. Lưu\n";
        assert_eq!(
            wiki(&parse(text, &files).blocks).trim(),
            "|*Đầu vào*| |\n||*Trường*||*Kiểu*||\n|*Người dùng*| |\n|email|String|\n\n# Tìm lịch\n#* Không có: báo lỗi\n# Lưu"
        );
    }

    #[test]
    fn jira_gets_epics_before_their_stories() {
        let handed = handed("User story.docx", STORIES, Program::Jira, &ids());
        assert_eq!(handed.counts, "2 epic, 3 mục");
        let brief: Vec<_> = handed.rows.iter().map(|row| row[..5].join("|")).collect();
        assert_eq!(
            brief,
            [
                "Issue Id|Issue Type|Parent|Summary|Priority",
                "1|Epic||Truy cập|",
                "2|Story|1|US01 – Đăng nhập|High",
                "3|Epic||Quầy|",
                "4|Story|3|US02 – Cho mượn|Medium",
                "5|Story||US03 – Đổi & trả|Low",
            ]
        );
        assert_eq!(
            handed.rows[2][5],
            "*Là* học sinh, *tôi muốn* đăng nhập.\n\n*Ưu tiên:* Must\n\n_(Hình 1. Vòng đời: xem trong tài liệu)_\n\n\
             h4. Acceptance criteria\n* *AC01.1*\n** Cho học sinh có tài khoản\n** Khi xác thực đúng\n** Thì trang chủ mở ra"
        );
        assert!(!handed.data.starts_with(&[0xef, 0xbb, 0xbf]));
        assert!(handed.remarks[0].starts_with("2 mục chưa có acceptance criteria: US02, US03"));
        let rules = Wishes {
            kinds: vec!["BR".into()],
            ..ids()
        };
        let handed = super::tests::handed("User story.docx", STORIES, Program::Jira, &rules);
        assert_eq!(
            (handed.rows.len(), &*handed.rows[1][3]),
            (2, "BR01 – Mỗi người 3 cuốn")
        );
    }

    #[test]
    fn azure_boards_shows_who_stands_below_whom() {
        let handed = handed("User story.docx", STORIES, Program::AzureBoards, &ids());
        assert!(handed.data.starts_with(&[0xef, 0xbb, 0xbf]));
        let head = [
            "Work Item Type",
            "Title 1",
            "Title 2",
            "Priority",
            "Acceptance Criteria",
            "Description",
        ];
        assert_eq!(handed.rows[0], head);
        assert_eq!(handed.rows[1][..4], ["Feature", "Truy cập", "", ""]);
        assert_eq!(
            handed.rows[2][..4],
            ["User Story", "", "US01 – Đăng nhập", "1"]
        );
        assert_eq!(
            handed.rows[2][4],
            "<ul><li><strong>AC01.1</strong> Cho học sinh có tài khoản<br>Khi xác thực đúng<br>Thì trang chủ mở ra</li></ul>"
        );
        assert_eq!(
            handed.rows[5][..4],
            ["User Story", "US03 – Đổi & trả", "", "3"]
        );
        let basic = Wishes {
            process: Process::Basic,
            ..Wishes::default()
        };
        let handed = super::tests::handed("User story.docx", STORIES, Program::AzureBoards, &basic);
        assert_eq!(handed.rows[0].len(), 5);
        assert_eq!(
            (&*handed.rows[1][0], &*handed.rows[2][0]),
            ("Epic", "Issue")
        );
        assert!(handed.rows[2][4].contains("<strong>Acceptance criteria</strong>"));
    }

    #[test]
    fn bugs_are_told_apart_from_stories() {
        let bugs = "| Mã | Tiêu đề | Các bước tái hiện | Kết quả mong đợi | Mức nghiêm trọng |\n|---|---|---|---|---|\n\
                    | BUG01 | Không lưu được | 1. Mở<br>2. Lưu | Đã lưu | Cao |\n";
        let (_folder, project) = project("Danh sách lỗi.xlsx", bugs);
        assert_eq!(project.holds("Danh sách lỗi.xlsx", None).unwrap().tests, 0);
        let jira = handed("Danh sách lỗi.xlsx", bugs, Program::Jira, &ids());
        assert_eq!(jira.rows[1][1], "Bug");
        assert!(
            jira.rows[1][5].contains("*Các bước tái hiện:*\n\n* Mở\n* Lưu"),
            "{}",
            jira.rows[1][5]
        );
        let azure = handed("Danh sách lỗi.xlsx", bugs, Program::AzureBoards, &ids());
        assert_eq!(azure.rows[0].last().unwrap(), "Repro Steps");
        assert!(azure.rows[1].last().unwrap().contains("<li>Lưu</li>"));
    }

    #[test]
    fn scenarios_are_written_in_the_language_that_is_asked_for() {
        let handed = handed(
            "Test case.xlsx",
            TESTS,
            Program::Gherkin,
            &Wishes::default(),
        );
        assert_eq!(
            (&*handed.ending, &*handed.counts),
            ("zip", "3 scenario, 2 feature")
        );
        assert_eq!(
            handed.text,
            "Feature: UC01 Đăng nhập\n\n  @TC_01 @UC01 @BR11\n  Scenario: Đăng nhập đúng\n    Given An có tài khoản\n    When Mở trang\n    \
             And Nhập email: an@truong.example\n    Then Trang chủ, có tên An\n\n  @TC_02 @UC01\n  Scenario: Sai mật khẩu\n    When Nhập mật khẩu sai\n"
        );
        let wishes = Wishes {
            vietnamese: true,
            ..Wishes::default()
        };
        let handed = super::tests::handed("User story.docx", STORIES, Program::Gherkin, &wishes);
        assert_eq!(handed.ending, "feature");
        assert_eq!(
            text(&handed),
            "# language: vi\nTính năng: US01 – Đăng nhập\n\n  @AC01.1\n  Kịch bản: Xác thực đúng\n    Cho học sinh có tài khoản\n    \
             Khi xác thực đúng\n    Thì trang chủ mở ra\n"
        );
    }

    #[test]
    fn markdown_brings_its_drawings_as_pictures() {
        let handed = handed(
            "User story.docx",
            STORIES,
            Program::Markdown,
            &Wishes::default(),
        );
        assert_eq!((&*handed.ending, &*handed.counts), ("zip", "1 hình"));
        assert!(
            handed
                .text
                .contains("**Ưu tiên:** Must\n\n![State diagram](images/01.png)\n\n*Hình 1. Vòng đời*\n\n| Mã |"),
            "{}",
            handed.text
        );
        assert!(!handed.text.contains("[[a.txt"));
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&handed.data)).unwrap();
        let mut data = Vec::new();
        zip.by_name("images/01.png")
            .unwrap()
            .read_to_end(&mut data)
            .unwrap();
        assert!(data.starts_with(b"\x89PNG"));
        assert!(zip.by_name("User story.md").is_ok());
        let plain = super::tests::handed(
            "Ghi chú.docx",
            "# A\n\n[TOC]\n\nChữ\n",
            Program::Markdown,
            &Wishes::default(),
        );
        assert_eq!(
            (&*plain.ending, text(&plain)),
            ("md", "# A\n\nChữ\n".into())
        );
    }

    #[test]
    fn a_web_page_can_name_its_sources() {
        let page = handed("User story.docx", STORIES, Program::Web, &Wishes::default());
        assert!(!text(&page).contains("a.txt"));
        let wishes = Wishes {
            sources: true,
            ..Wishes::default()
        };
        let page = handed("User story.docx", STORIES, Program::Web, &wishes);
        assert!(text(&page).contains("Nguồn trích dẫn") && text(&page).contains("a.txt"));
    }

    #[test]
    fn nothing_is_written_where_there_is_nothing() {
        let (_folder, project) = project("Ghi chú.docx", "# Ghi chú\n\nChữ\n");
        for program in [Program::AzureTests, Program::Jira, Program::Gherkin] {
            let handed = project.hand_over("Ghi chú.docx", None, program, &ids());
            assert!(handed.is_err(), "{program:?}");
        }
    }

    #[test]
    fn how_urgent_something_is_can_be_said_in_many_words() {
        let ranks = [
            "Khẩn cấp",
            "P2",
            "Trung bình",
            "3",
            "Won't have",
            "Must",
            "Bắt buộc",
        ];
        let ranks = ranks.map(rank);
        let expected = [Some(1), Some(2), Some(3), Some(3), Some(4), Some(2), None];
        assert_eq!(ranks, expected);
    }
}
