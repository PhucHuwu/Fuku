//! Checks that need no AI: they count and compare, which models get wrong in long documents.

use std::{collections::BTreeSet, fmt::Write as _, sync::LazyLock};

use fuku_diagram::{Diagram, Flowchart, States, UseCases, same};
use regex::Regex;

use crate::{
    Files, Now, Outdated, Project, Reading, Result, Source, latex,
    markdown::{Block, Drawing, Parsed, parse, plain},
};

/// Ids such as UC01, NFR-02 or TC_LOGIN_001.
static ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b[A-Z]{2,}[A-Z0-9]*(?:[-_.][A-Z0-9]+)*?[-_.]?\d+(?:\.\d+)*\b").unwrap()
});

/// Nobody can test these.
const VAGUE: [&str; 14] = [
    "nhanh chóng",
    "thân thiện",
    "dễ sử dụng",
    "dễ dùng",
    "phù hợp",
    "hợp lý",
    "tối ưu",
    "linh hoạt",
    "đầy đủ các",
    "một số",
    "v.v",
    "vân vân",
    "nếu có thể",
    "càng sớm càng tốt",
];
const MOST_SHOWN: usize = 15;

/// One heading, table row or paragraph.
pub(crate) struct Line {
    pub text: String,
    pub heading: bool,
    /// Number of the table it belongs to.
    pub table: Option<usize>,
    /// The first row of that table, when it is known.
    pub head: String,
}

fn lines(blocks: &[Block], tables: &mut usize, found: &mut Vec<Line>) {
    for block in blocks {
        let mut add = |text: String, heading, table| {
            found.push(Line {
                text,
                heading,
                table,
                head: String::new(),
            })
        };
        match block {
            Block::Heading(_, spans) => add(plain(spans), true, None),
            Block::Paragraph(spans) => add(plain(spans), false, None),
            Block::Table(rows) => {
                *tables += 1;
                let mut rows = rows.iter().map(|row| {
                    let cells: Vec<_> = row.iter().map(|cell| plain(cell)).collect();
                    cells.join(" | ")
                });
                let head = rows.next().unwrap_or_default();
                found.extend(rows.map(|text| Line {
                    text,
                    heading: false,
                    table: Some(*tables),
                    head: head.clone(),
                }));
            }
            Block::List { items, .. } => {
                for item in items {
                    lines(item, tables, found);
                }
            }
            Block::Quote(blocks) => lines(blocks, tables, found),
            Block::Picture { text, .. } => add(text.clone(), false, None),
            Block::Code(_) | Block::Diagram(_) | Block::Contents | Block::PageBreak => {}
        }
    }
}

fn from_markdown(text: &str, files: &Files) -> Vec<Line> {
    let Parsed { blocks, .. } = parse(text, files);
    let mut found = Vec::new();
    lines(&blocks, &mut 0, &mut found);
    found
}

fn from_reading(reading: &Reading) -> Vec<Line> {
    let line = |passage: &crate::Passage| Line {
        text: passage.text.clone(),
        heading: passage.heading,
        table: passage.text.contains(" | ").then_some(0),
        head: String::new(),
    };
    reading.passages.iter().map(line).collect()
}

impl Project {
    /// A document written in Fuku, or a file of the project.
    fn lines(&self, name: &str) -> Result<Vec<Line>> {
        if let Ok(document) = self.documents.load(name, None) {
            return Ok(if document.latex() {
                latex::lines(&document.text)
            } else {
                from_markdown(&document.text, &self.files)
            });
        }
        self.files.read(name).map(|reading| from_reading(&reading))
    }

    /// What is wrong with a document.
    pub fn check(&self, name: &str) -> Result<String> {
        let lines = self.lines(name)?;
        let mut report = String::new();
        let mut section = |title: &str, items: Vec<String>| {
            if !items.is_empty() {
                let _ = writeln!(report, "{title} ({}):", items.len());
                for item in items.iter().take(MOST_SHOWN) {
                    let _ = writeln!(report, "- {item}");
                }
                if items.len() > MOST_SHOWN {
                    let _ = writeln!(report, "- … và {} chỗ khác", items.len() - MOST_SHOWN);
                }
            }
        };
        section("Mã bị trùng", repeated(&lines));
        section(
            "Mã được nhắc tới nhưng không có trong tài liệu",
            undefined(&lines),
        );
        let text = self.documents.load(name, None);
        let drawings = text.map(|document| document.diagrams());
        section(
            "Sơ đồ cần xem lại",
            compare(&drawings.unwrap_or_default(), &lines),
        );
        section("Từ mơ hồ, khó kiểm thử", vague(&lines));
        let empty = lines.iter().filter(|line| line.table.is_some());
        let empty = empty.filter(|line| line.text.split(" | ").any(|cell| cell.trim().is_empty()));
        section(
            "Dòng bảng có ô trống",
            empty.map(|line| short(&line.text)).collect(),
        );
        let open = lines
            .iter()
            .filter(|line| line.text.to_lowercase().contains("cần xác nhận"));
        section(
            "Điểm cần người dùng xác nhận",
            open.map(|line| short(&line.text)).collect(),
        );
        let outdated = self.documents.outdated(name, &self.files);
        section(
            "Nguồn đã đổi từ khi viết",
            outdated.unwrap_or_default().iter().map(told).collect(),
        );
        if report.is_empty() {
            report = "Không tìm thấy lỗi về mã, ô trống hay từ mơ hồ.".into();
        }
        Ok(report)
    }

    /// Which requirements have tests.
    pub fn trace(&self, requirements: &str, tests: &str) -> Result<String> {
        let (wanted, tests) = (self.lines(requirements)?, self.lines(tests)?);
        let known: BTreeSet<&str> = wanted.iter().filter_map(defined).collect();
        if known.is_empty() {
            return Err("Tài liệu yêu cầu không có mã nào dạng UC01, FR-02, US03 ở đầu mục hoặc đầu dòng bảng.".into());
        }
        let cases: Vec<(&str, BTreeSet<&str>)> = tests
            .iter()
            .filter(|line| line.table.is_some())
            .filter_map(|line| {
                let id = defined(line).filter(|id| !known.contains(id))?;
                let used = ID.find_iter(&line.text).map(|found| found.as_str());
                Some((id, used.filter(|id| known.contains(id)).collect()))
            })
            .collect();
        if cases.is_empty() {
            return Err("Tài liệu test case không có dòng bảng nào bắt đầu bằng mã test.".into());
        }
        // Rules and the like only count when some test names one of their kind.
        let kinds: BTreeSet<&str> = cases
            .iter()
            .flat_map(|(_, used)| used)
            .map(|id| kind(id))
            .collect();
        let (mut table, mut missing, mut other) = (
            String::from("| Yêu cầu | Số test | Test case |\n|---|---|---|\n"),
            Vec::new(),
            BTreeSet::new(),
        );
        for id in &known {
            if !kinds.is_empty() && !kinds.contains(kind(id)) {
                other.insert(kind(id));
                continue;
            }
            let covering = cases.iter().filter(|(_, used)| used.contains(id));
            let covering: Vec<_> = covering.map(|(case, _)| *case).collect();
            if covering.is_empty() {
                missing.push(*id);
            }
            let _ = writeln!(
                table,
                "| {id} | {} | {} |",
                covering.len(),
                covering.join(", ")
            );
        }
        let lost: Vec<_> = cases
            .iter()
            .filter(|(_, used)| used.is_empty())
            .map(|(case, _)| *case)
            .collect();
        let list = |ids: &[&str]| {
            if ids.is_empty() {
                "không có".into()
            } else {
                ids.join(", ")
            }
        };
        let mut report = format!(
            "Tổng số test: {}\nYêu cầu chưa có test ({}): {}\nTest không gắn với yêu cầu nào ({}): {}\n",
            cases.len(),
            missing.len(),
            list(&missing),
            lost.len(),
            list(&lost)
        );
        if !other.is_empty() {
            let other: Vec<_> = other.into_iter().collect();
            let _ = writeln!(
                report,
                "Loại mã chưa test nào nhắc tới: {}",
                other.join(", ")
            );
        }
        Ok(report + "\n" + &table)
    }
}

/// The id that a heading or a table row is about.
fn defined(line: &Line) -> Option<&str> {
    let found = ID.find(&line.text)?;
    let before = &line.text[..found.start()];
    let fits = if line.heading {
        !before.chars().any(char::is_alphabetic)
    } else {
        line.table.is_some() && !before.contains(" | ") && before.trim().is_empty()
    };
    fits.then_some(found.as_str())
}

/// UC for UC01, TC_LOGIN_ for TC_LOGIN_001.
fn kind(id: &str) -> &str {
    let end = id.trim_end_matches(|char: char| char.is_ascii_digit() || char == '.');
    end.trim_end_matches(['-', '_'])
}

/// An overview table may repeat the ids of headings, but not its own.
fn repeated(lines: &[Line]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let ids = lines
        .iter()
        .filter_map(|line| Some((line.heading, line.table, defined(line)?)));
    ids.filter(|id| !seen.insert(*id))
        .map(|(_, _, id)| id.into())
        .collect()
}

fn undefined(lines: &[Line]) -> Vec<String> {
    let known: BTreeSet<&str> = lines.iter().filter_map(defined).collect();
    let kinds: BTreeSet<&str> = known.iter().map(|id| kind(id)).collect();
    let mut missing: Vec<String> = Vec::new();
    for line in lines {
        for id in ID.find_iter(&line.text).map(|found| found.as_str()) {
            // Other words with digits, such as UTF-8, are of no known kind.
            if kinds.contains(kind(id))
                && !known.contains(id)
                && !missing.iter().any(|known| known == id)
            {
                missing.push(id.into());
            }
        }
    }
    missing
}

/// What is wrong in the diagrams, and where they differ from the text around them.
fn compare(drawings: &[Drawing], lines: &[Line]) -> Vec<String> {
    let mut problems = Vec::new();
    let (mut use_cases, mut flowcharts, mut states) = (Vec::new(), Vec::new(), Vec::new());
    let mut whole = true;
    for (kind, text) in drawings {
        let diagram = Diagram::parse(kind, text);
        problems.extend(match &diagram {
            Ok(diagram) => diagram.problems(),
            Err(problem) => vec![problem.clone()],
        });
        match diagram {
            Ok(Diagram::UseCases(diagram)) => use_cases.push(diagram),
            Ok(Diagram::Flowchart(diagram)) => flowcharts.push(diagram),
            Ok(Diagram::States(diagram)) => states.push(diagram),
            Err(_) => whole = false,
        }
    }
    problems.extend(compare_use_cases(&use_cases, whole, lines));
    problems.extend(compare_steps(&flowcharts, whole, lines));
    if !states.is_empty() {
        problems.extend(compare_states(&states, whole, lines));
    }
    problems
}

/// Which columns of a table tell from where to where, by its first row.
fn change_columns(head: &str) -> Option<(usize, usize)> {
    let cells: Vec<String> = head.split(" | ").map(same).collect();
    let find = |names: &[&str]| cells.iter().position(|cell| names.contains(&&cell[..]));
    let from = find(&[
        "từ",
        "từ trạng thái",
        "trạng thái đầu",
        "trạng thái trước",
        "trạng thái hiện tại",
    ])?;
    let to = find(&[
        "tới",
        "đến",
        "sang",
        "tới trạng thái",
        "đến trạng thái",
        "sang trạng thái",
        "trạng thái sau",
        "trạng thái mới",
        "trạng thái tiếp theo",
    ])?;
    Some((from, to))
}

/// Every change of a state stands in a table too. Without such a table the states have to be mentioned at least.
fn compare_states(diagrams: &[States], whole: bool, lines: &[Line]) -> Vec<String> {
    let names = || diagrams.iter().flat_map(States::names);
    let known: BTreeSet<String> = names().map(|name| same(name)).collect();
    let mut written = BTreeSet::new();
    let mut strange = BTreeSet::new();
    for line in lines {
        let Some((from, to)) = change_columns(&line.head) else {
            continue;
        };
        let cells: Vec<&str> = line.text.split(" | ").collect();
        let places = |index: usize| -> Vec<String> {
            // Sources and remarks come after the name.
            static REMARK: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"\([^()]*\)|\[.*").unwrap());
            let cell = cells.get(index).copied().unwrap_or_default();
            let cell = REMARK.replace_all(cell, "");
            cell.split([',', ';', '\n']).map(same).collect()
        };
        for from in places(from) {
            for to in places(to) {
                for name in [&from, &to] {
                    let place = name.starts_with(char::is_alphabetic)
                        && !["bắt đầu", "kết thúc"].contains(&&name[..]);
                    if place && !known.contains(name) {
                        strange.insert(name.clone());
                    }
                }
                written.insert((from.clone(), to));
            }
        }
    }
    let mut problems = Vec::new();
    if written.is_empty() {
        // A document may hold nothing but the diagram.
        if lines.iter().any(|line| line.table.is_some()) {
            for name in unknown(names(), lines) {
                problems.push(format!(
                    "Trạng thái \"{name}\" trong sơ đồ không được nhắc tới trong tài liệu"
                ));
            }
        }
        return problems;
    }
    let mut drawn = BTreeSet::new();
    for (from, to) in diagrams.iter().flat_map(States::pairs) {
        let pair = (same(from), same(to));
        if !written.contains(&pair) {
            problems.push(format!(
                "\"{from} -> {to}\" có trong sơ đồ nhưng không có trong bảng chuyển trạng thái"
            ));
        }
        drawn.insert(pair);
    }
    if whole {
        for name in strange {
            problems.push(format!(
                "Trạng thái \"{name}\" có trong bảng chuyển trạng thái nhưng không có trong sơ đồ"
            ));
        }
        for (from, to) in written.difference(&drawn) {
            if known.contains(from) && known.contains(to) {
                problems.push(format!(
                    "\"{from} -> {to}\" có trong bảng chuyển trạng thái nhưng không có trong sơ đồ"
                ));
            }
        }
    }
    problems
}

/// Whether somebody is mentioned in the text.
fn unknown<'a>(names: impl Iterator<Item = &'a String>, lines: &[Line]) -> Vec<&'a String> {
    let text = lines.iter().map(|line| line.text.to_lowercase());
    let text = text.collect::<Vec<_>>().join("\n");
    let mut seen = BTreeSet::new();
    names
        .filter(|name| seen.insert(*name) && !text.contains(&name.to_lowercase()))
        .collect()
}

/// The steps of a process stand in a table too, with their ids in the first column. `whole` is false when some
/// diagrams could not be read.
fn compare_steps(charts: &[Flowchart], whole: bool, lines: &[Line]) -> Vec<String> {
    let family = |id: &str| {
        let letters = id.split(|char: char| char.is_ascii_digit()).next();
        letters.unwrap_or_default().to_string()
    };
    let drawn: BTreeSet<&str> = charts.iter().flat_map(Flowchart::ids).collect();
    // Numbers alone may count anything.
    let mut families: BTreeSet<String> = drawn.iter().map(|id| family(id)).collect();
    families.remove("");
    let rows = lines.iter().filter(|line| line.table.is_some());
    let cells = rows.filter_map(|line| line.text.split(" | ").next().map(str::trim));
    let steps = |cell: &&str| {
        !cell.contains(char::is_whitespace)
            && cell.contains(|char: char| char.is_ascii_digit())
            && families.contains(&family(cell))
    };
    let written: BTreeSet<&str> = cells.filter(steps).collect();
    let mut problems = Vec::new();
    if !written.is_empty() {
        if whole {
            for id in written.difference(&drawn) {
                problems.push(format!(
                    "{id} có trong bảng các bước nhưng không có trong lưu đồ"
                ));
            }
        }
        for id in drawn.difference(&written) {
            if families.contains(&family(id)) {
                problems.push(format!(
                    "{id} có trong lưu đồ nhưng không có trong bảng các bước"
                ));
            }
        }
        let lanes = charts.iter().flat_map(|chart| &chart.lanes);
        for name in unknown(lanes, lines) {
            problems.push(format!(
                "Làn \"{name}\" của lưu đồ không được nhắc tới trong tài liệu"
            ));
        }
    }
    problems
}

fn compare_use_cases(diagrams: &[UseCases], whole: bool, lines: &[Line]) -> Vec<String> {
    let mut problems = Vec::new();
    let drawn: Vec<_> = diagrams.iter().flat_map(|diagram| &diagram.cases).collect();
    let kinds: BTreeSet<&str> = drawn.iter().map(|case| kind(&case.id)).collect();
    let written = lines.iter().filter_map(defined);
    let written: BTreeSet<&str> = written.filter(|id| kinds.contains(kind(id))).collect();
    // A document may hold nothing but the diagram.
    if written.is_empty() {
        return problems;
    }
    // One that cannot be drawn may hold the missing ones.
    if whole {
        for id in &written {
            if !drawn.iter().any(|case| case.id == *id) {
                problems.push(format!("{id} có trong tài liệu nhưng không có trong sơ đồ"));
            }
        }
    }
    let mut seen = BTreeSet::new();
    for case in drawn.into_iter().filter(|case| seen.insert(&case.id)) {
        if !written.contains(&case.id[..]) {
            let id = &case.id;
            problems.push(format!("{id} có trong sơ đồ nhưng không có trong tài liệu"));
        }
        let mut headings = lines.iter().filter(|line| line.heading);
        let heading = headings.find(|line| defined(line) == Some(&case.id));
        let name = heading.and_then(|line| line.text.split_once(&case.id[..]));
        let Some((_, name)) = name else { continue };
        // Sources come after the name.
        let name = name.split('[').next().unwrap_or_default();
        let name = name.trim_matches(|char: char| !char.is_alphanumeric() && char != ')');
        if !name.is_empty() && name.to_lowercase() != case.name.to_lowercase() {
            problems.push(format!(
                "{} tên là \"{}\" trong sơ đồ nhưng là \"{name}\" trong tài liệu",
                case.id, case.name
            ));
        }
    }
    let actors = diagrams.iter().flat_map(|diagram| &diagram.actors);
    for name in unknown(actors.map(|actor| &actor.name), lines) {
        problems.push(format!(
            "Tác nhân \"{name}\" không được nhắc tới trong tài liệu"
        ));
    }
    problems
}

fn vague(lines: &[Line]) -> Vec<String> {
    let mut found = Vec::new();
    for line in lines {
        let text = line.text.to_lowercase();
        if let Some(word) = VAGUE.iter().find(|word| text.contains(*word)) {
            found.push(format!("\"{word}\": {}", short(&line.text)));
        }
    }
    found
}

fn told(Outdated { source, now }: &Outdated) -> String {
    let Source { place, text } = source;
    let range = if place.last > place.first {
        format!("{}-{}", place.first, place.last)
    } else {
        place.first.to_string()
    };
    let now = match now {
        Now::Moved { first, last } if first == last => format!("đã chuyển sang {first}"),
        Now::Moved { first, last } => format!("đã chuyển sang {first}-{last}"),
        Now::Changed { text: new } => {
            format!("trước là \"{}\", nay là \"{}\"", short(text), short(new))
        }
        Now::Missing => "không còn đọc được file này".into(),
    };
    format!("[[{}:{range}]]: {now}", place.path)
}

fn short(text: &str) -> String {
    let text = text.replace('\n', " ");
    match text.char_indices().nth(120) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUIREMENTS: &str = "# SRS\n\n| Mã | Tên |\n|---|---|\n| UC01 | Đặt lịch |\n| UC02 | Hủy lịch |\n| UC02 | |\n\n### UC01 – Đặt lịch\n\nTheo BR01 và UC09, trang mở nhanh chóng, dùng UTF-8.\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | 20 phút (Giả định, cần xác nhận) |\n";

    #[test]
    fn mistakes_in_a_document_are_found() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        project
            .documents
            .save("SRS.docx", REQUIREMENTS, &project.files)
            .unwrap();
        let report = project.check("SRS.docx").unwrap();
        for expected in [
            "trùng (1):\n- UC02\n",
            "không có trong tài liệu (1):\n- UC09\n",
            "\"nhanh chóng\"",
            "ô trống (1)",
            "xác nhận (1)",
        ] {
            assert!(report.contains(expected), "{expected}: {report}");
        }
    }

    #[test]
    fn diagrams_are_compared_with_the_text() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let check = |diagram: &str, rest: &str| {
            let text = format!("# SRS\n\n```usecase\n{diagram}\n```\n\n{rest}");
            let problems = project.documents.save("SRS.docx", &text, &project.files);
            (problems.unwrap(), project.check("SRS.docx").unwrap())
        };
        let rest =
            "Bệnh nhân đặt lịch.\n\n### UC01 – Đặt lịch\n\nx\n\n### UC02. Hủy lịch (mới)\n\nx";
        let good = "Bệnh nhân -> UC01, UC02\nUC01: Đặt lịch\nUC02: Hủy lịch (mới)";
        let (problems, report) = check(good, rest);
        assert!(
            problems.is_empty() && report.starts_with("Không tìm thấy"),
            "{report}"
        );
        let (_, report) = check("Bác sĩ -> UC01\nUC01: Đặt chỗ\nUC03: Khám", rest);
        for expected in [
            "cần xem lại (5):",
            "UC03 chưa nối với",
            "UC02 có trong tài liệu nhưng",
            "UC03 có trong sơ đồ nhưng",
            "UC01 tên là \"Đặt chỗ\" trong sơ đồ nhưng là \"Đặt lịch\"",
            "\"Bác sĩ\" không được nhắc tới",
        ] {
            assert!(report.contains(expected), "{expected}: {report}");
        }
        let (problems, report) = check("Bác sĩ -> UC01", rest);
        assert!(
            problems[0].contains("chưa vẽ được. Chưa có tên của UC01"),
            "{problems:?}"
        );
        assert!(report.contains("cần xem lại (1):"), "{report}");
        let (_, report) = check("Bác sĩ -> UC01\nUC01: Khám", "");
        assert!(report.starts_with("Không tìm thấy"), "{report}");
    }

    #[test]
    fn flowcharts_are_compared_with_the_steps() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let check = |steps: &str| {
            let text = format!(
                "# Quy trình\n\n```flowchart\n[Thủ thư]\nB1: Quét thẻ\nB2: Ghi phiếu\nBắt đầu -> B1 -> B2 -> Kết thúc\n```\n\n| Bước | Người thực hiện | Việc làm |\n|---|---|---|\n{steps}"
            );
            let problems = project
                .documents
                .save("Quy trình.docx", &text, &project.files);
            assert!(problems.unwrap().is_empty());
            project.check("Quy trình.docx").unwrap()
        };
        let report = check("| B1 | Thủ thư | Quét thẻ |\n| B2 | Thủ thư | Ghi phiếu |\n");
        assert!(report.starts_with("Không tìm thấy"), "{report}");
        let report = check("| B1 | Bạn đọc | Đưa thẻ |\n| B3 | Bạn đọc | Ký |\n");
        for expected in [
            "Sơ đồ cần xem lại (3):",
            "B3 có trong bảng các bước nhưng",
            "B2 có trong lưu đồ nhưng",
            "Làn \"Thủ thư\" của lưu đồ không được nhắc tới",
        ] {
            assert!(report.contains(expected), "{expected}: {report}");
        }
    }

    #[test]
    fn states_are_compared_with_the_table_of_changes() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        std::fs::write(folder.path().join("a.txt"), "x").unwrap();
        let check = |rows: &str| {
            let text = format!(
                "# Phiếu mượn\n\n```states\nBắt đầu -> Đang mượn\nĐang mượn -> Quá hạn: Hết hạn\nĐang mượn, Quá hạn -> Đã trả: Trả sách\nĐã trả -> Kết thúc\n```\n\n{rows}"
            );
            let problems = project.documents.save("A.docx", &text, &project.files);
            assert_eq!(problems.unwrap(), [""; 0]);
            project.check("A.docx").unwrap()
        };
        let head = "| Từ | Sự kiện | Tới |\n|---|---|---|\n";
        let report = check(&format!(
            "{head}| Bắt đầu | Mượn | Đang mượn |\n| **Đang mượn** | Hết hạn | quá hạn (Giả định, cần xác nhận) [[a.txt:1]] |\n| Đang mượn, Quá hạn | Trả sách | Đã trả |\n"
        ));
        assert!(!report.contains("Sơ đồ cần xem lại"), "{report}");
        let report = check(&format!(
            "{head}| Đang mượn | Hết hạn | Quá hạn |\n| Quá hạn | Trả sách | Đã trả |\n| Đã trả | Mượn lại | Đang mượn |\n| Quá hạn | Mất | Đã mất |\n"
        ));
        for expected in [
            "Sơ đồ cần xem lại (3):",
            "\"Đang mượn -> Đã trả\" có trong sơ đồ nhưng",
            "\"đã trả -> đang mượn\" có trong bảng",
            "\"đã mất\" có trong bảng",
        ] {
            assert!(report.contains(expected), "{expected}: {report}");
        }
        let report =
            check("| Trạng thái | Ý nghĩa |\n|---|---|\n| Đang mượn | x |\n| Đã trả | y |\n");
        assert!(
            report.contains("Trạng thái \"Quá hạn\" trong sơ đồ không"),
            "{report}"
        );
        assert_eq!(check(""), check("Chữ"));
    }

    #[test]
    fn requirements_without_tests_are_found() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        project
            .documents
            .save("SRS.docx", REQUIREMENTS, &project.files)
            .unwrap();
        let tests = "# Đặt lịch\n\n| Mã | Yêu cầu | Tiêu đề |\n|---|---|---|\n| TC_DL_001 | UC01 | Đúng |\n| TC_DL_002 | UC01 | Sai |\n| TC_DL_003 | | Lạc |\n";
        project
            .documents
            .save("TC.xlsx", tests, &project.files)
            .unwrap();
        let report = project.trace("SRS.docx", "TC.xlsx").unwrap();
        assert!(report.contains("chưa có test (1): UC02\n"), "{report}");
        assert!(report.contains("yêu cầu nào (1): TC_DL_003\n"), "{report}");
        assert!(
            report.contains("| UC01 | 2 | TC_DL_001, TC_DL_002 |"),
            "{report}"
        );
        // The same with the exported files, as the user may have them already.
        for name in ["SRS.docx", "TC.xlsx"] {
            let data = project
                .documents
                .export(name, None, &project.files)
                .unwrap();
            std::fs::write(folder.path().join(format!("cũ-{name}")), data).unwrap();
        }
        let again = project.trace("cũ-SRS.docx", "cũ-TC.xlsx").unwrap();
        assert!(again.contains("chưa có test (1): UC02\n"), "{again}");
    }
}
