//! What comes out of a test run: a report, the bugs, and a workbook with each result. Everything is counted here, so that
//! no figure is made up.

use std::fmt::Write as _;

use chrono::{DateTime, Local};

use super::{Counts, Mark, Outcome, Run, Severity, Test, told};
use crate::{
    Project, Result,
    excel::{Sheet, write_sheets},
    trace::retest::Reason,
};

/// With fewer groups, the table says as much as a picture.
const WORTH_A_CHART: usize = 3;
/// More bars cannot be told apart.
const MOST_BARS: usize = 20;
const LONGEST_TITLE: usize = 90;
/// Characters in the name of a document.
const LONGEST_NAME: usize = 60;

impl Mark {
    /// As testers say it everywhere.
    fn name(self) -> &'static str {
        match self {
            Self::Passed => "Pass",
            Self::Failed => "Fail",
            Self::Blocked => "Blocked",
            Self::Skipped => "Skip",
        }
    }
}

impl Severity {
    fn name(self) -> &'static str {
        match self {
            Self::Critical => "Nghiêm trọng",
            Self::High => "Cao",
            Self::Medium => "Trung bình",
            Self::Low => "Thấp",
        }
    }
}

fn day(time: u64) -> String {
    moment(time, "%d/%m/%Y")
}

fn moment(time: u64, form: &str) -> String {
    let time = i64::try_from(time).ok();
    let time = time.and_then(|time| DateTime::from_timestamp(time, 0));
    time.map_or(String::new(), |time| {
        time.with_timezone(&Local).format(form).to_string()
    })
}

/// A text as Markdown that reads the same. Underscores stay, as they are parts of ids.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    for char in text.chars() {
        if "\\`*[]<>|~$".contains(char) {
            plain.push('\\');
        }
        plain.push(char);
    }
    plain
}

/// In a cell of a table.
fn cell(text: &str) -> String {
    let lines = text.trim().lines().map(|line| plain(line.trim()));
    lines.collect::<Vec<_>>().join("<br>")
}

/// As paragraphs of their own.
fn paragraphs(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let line = |line: &str| {
        let line = plain(line);
        // Not a heading or a list.
        let marked = line.starts_with(['#', '-', '+', '=']);
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        let numbered = digits > 0 && line[digits..].starts_with(['.', ')']);
        if marked {
            format!("\\{line}")
        } else if numbered {
            format!("{}\\{}", &line[..digits], &line[digits..])
        } else {
            line
        }
    };
    lines.map(line).collect::<Vec<_>>().join("\n\n")
}

fn row(text: &mut String, cells: &[String]) {
    let _ = writeln!(text, "| {} |", cells.join(" | "));
}

fn head(text: &mut String, names: &[&str]) {
    let names: Vec<String> = names.iter().map(|name| (*name).into()).collect();
    row(text, &names);
    row(text, &vec!["---".into(); names.len()]);
}

/// 87,5% for 7 of 8.
fn share(some: usize, all: usize) -> String {
    if all == 0 {
        return "–".into();
    }
    let tenths = (some * 1000 + all / 2) / all;
    // Nothing is complete because of rounding.
    let tenths = if some < all { tenths.min(999) } else { tenths };
    match tenths % 10 {
        0 => format!("{}%", tenths / 10),
        rest => format!("{},{rest}%", tenths / 10),
    }
}

fn shortened(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most {
        return text;
    }
    let cut: String = text.chars().take(most - 1).collect();
    let cut = cut.rsplit_once(' ').map_or(&cut[..], |(whole, _)| whole);
    format!("{cut}…")
}

/// The id of a test, or its title when it has none.
fn called(test: &Test) -> &str {
    if test.wording.id.is_empty() {
        &test.wording.title
    } else {
        &test.wording.id
    }
}

/// What a bug is called: what was tested, and what came out.
fn bug_title(test: &Test, outcome: &Outcome) -> String {
    let title = &test.wording.title;
    let actual = outcome.actual.lines().next().unwrap_or_default();
    let title = match (title.is_empty(), actual.is_empty()) {
        (false, false) => format!("{title}: {actual}"),
        (true, _) => actual.into(),
        (_, true) => format!("{title}: không đúng kết quả mong đợi"),
    };
    shortened(&title, LONGEST_TITLE)
}

/// Tests by what came out, those with the most severe bugs first.
fn with(run: &Run, mark: Mark) -> Vec<(&Test, &Outcome)> {
    let all = run.tests.iter();
    let all = all.filter_map(|test| Some((test, test.outcome.as_ref()?)));
    let mut found: Vec<_> = all.filter(|(_, outcome)| outcome.mark == mark).collect();
    found.sort_by_key(|(_, outcome)| outcome.severity.unwrap_or(Severity::Medium));
    found
}

/// The groups of a run in their order, each with its tests.
fn groups(run: &Run) -> Vec<(String, Vec<&Test>)> {
    let mut groups: Vec<(String, Vec<&Test>)> = Vec::new();
    for test in &run.tests {
        let name = test.wording.group.first().map_or("", |name| name.trim());
        let name = if name.is_empty() {
            test.document
                .rsplit_once('.')
                .map_or(&test.document[..], |(stem, _)| stem)
        } else {
            name
        };
        match groups.iter_mut().find(|(known, _)| known == name) {
            Some((_, tests)) => tests.push(test),
            None => groups.push((name.into(), vec![test])),
        }
    }
    groups
}

fn facts(run: &Run) -> Vec<(&'static str, String)> {
    let times = run.tests.iter().filter_map(|test| test.outcome.as_ref());
    let last = times.map(|outcome| outcome.time).max();
    let (first, last) = (day(run.started), day(last.unwrap_or(run.started)));
    let time = if first == last {
        first
    } else {
        format!("{first} – {last}")
    };
    let mut documents: Vec<&str> = Vec::new();
    for test in &run.tests {
        if !documents.contains(&&test.document[..]) {
            documents.push(&test.document);
        }
    }
    let about = &run.about;
    [
        ("Test run", about.name.clone()),
        ("Chạy lại từ", run.repeats.clone().unwrap_or_default()),
        (
            "Chọn theo thay đổi từ",
            run.since.clone().unwrap_or_default(),
        ),
        ("Bản được test", about.build.clone()),
        ("Môi trường", about.place.clone()),
        ("Người test", about.tester.clone()),
        ("Thời gian", time),
        ("Test case lấy từ", documents.join(", ")),
    ]
    .into_iter()
    .filter(|(_, text)| !text.is_empty())
    .collect()
}

fn table_of_facts(run: &Run) -> String {
    let mut text = String::new();
    for (at, (name, value)) in facts(run).into_iter().enumerate() {
        row(&mut text, &[name.into(), cell(&value)]);
        if at == 0 {
            row(&mut text, &["---".into(), "---".into()]);
        }
    }
    text
}

/// What the figures say, without a judgement that only people can make.
fn conclusion(run: &Run) -> String {
    let counts = Counts::of(&run.tests);
    let done = counts.all - counts.open();
    let mut text = format!(
        "Đã chạy {done}/{} test case. Pass {} ({}), Fail {}, Blocked {}, Skip {}, chưa chạy {}.",
        counts.all,
        counts.passed,
        share(counts.passed, counts.all),
        counts.failed,
        counts.blocked,
        counts.skipped,
        counts.open(),
    );
    let failed = with(run, Mark::Failed);
    if failed.is_empty() {
        text.push_str(if counts.passed == counts.all {
            " Mọi test case đều pass."
        } else {
            " Chưa thấy lỗi trong phần đã chạy."
        });
    } else {
        let severe = [Severity::Critical, Severity::High];
        let severe: Vec<String> = severe
            .into_iter()
            .filter_map(|severity| {
                let count = failed.iter();
                let count = count.filter(|(_, outcome)| outcome.severity == Some(severity));
                let count = count.count();
                (count > 0).then(|| format!("{count} lỗi mức {}", severity.name().to_lowercase()))
            })
            .collect();
        let _ = write!(text, " Có {} lỗi", failed.len());
        if !severe.is_empty() {
            let _ = write!(text, ", trong đó có {}", severe.join(" và "));
        }
        text.push('.');
    }
    let left = counts.all - counts.passed - counts.failed;
    if left > 0 {
        let _ = write!(
            text,
            "\n\nCòn {left} test case chưa có kết quả pass hoặc fail, nên chưa kết luận được về các phần đó."
        );
    }
    text
}

fn by_group(run: &Run) -> String {
    let groups = groups(run);
    let mut text = String::new();
    if (WORTH_A_CHART..=MOST_BARS).contains(&groups.len()) {
        text.push_str(
            "```chart\nKiểu: thanh chồng\nĐơn vị: test case\nNhóm: Pass | Fail | Blocked | Chưa chạy\n",
        );
        for (name, tests) in &groups {
            let counts = Counts::of(tests.iter().copied());
            let _ = writeln!(
                text,
                "{}: {} | {} | {} | {}",
                name.replace([':', '|', '\n', '`'], " "),
                counts.passed,
                counts.failed,
                counts.blocked,
                counts.open() + counts.skipped
            );
        }
        text.push_str("```\n\n*Hình 1. Kết quả theo chức năng. Test case bị skip tính vào phần chưa chạy.*\n\n");
    }
    head(
        &mut text,
        &[
            "Chức năng",
            "Tổng",
            "Pass",
            "Fail",
            "Blocked",
            "Skip",
            "Chưa chạy",
            "Tỷ lệ pass",
        ],
    );
    let mut line = |name: String, counts: Counts| {
        let numbers = [
            counts.all,
            counts.passed,
            counts.failed,
            counts.blocked,
            counts.skipped,
            counts.open(),
        ];
        let mut cells = vec![name];
        cells.extend(numbers.map(|number| number.to_string()));
        cells.push(share(counts.passed, counts.all));
        row(&mut text, &cells);
    };
    for (name, tests) in &groups {
        line(cell(name), Counts::of(tests.iter().copied()));
    }
    if groups.len() > 1 {
        line("**Tổng**".into(), Counts::of(&run.tests));
    }
    text
}

/// What has become of the tests since the run before.
fn since(run: &Run) -> Option<String> {
    let before = run.repeats.as_ref()?;
    let failed = |test: &&Test| {
        let earlier = test.earlier.as_ref();
        earlier.is_some_and(|earlier| earlier.mark == Mark::Failed)
    };
    let failed: Vec<&Test> = run.tests.iter().filter(failed).collect();
    let now = |mark| {
        let outcome = |test: &&&Test| test.outcome.as_ref().map(|one| one.mark) == mark;
        let found = failed.iter().filter(outcome);
        found
            .map(|test| {
                test.earlier
                    .as_ref()
                    .map_or("", |earlier| &earlier.bug)
                    .into()
            })
            .collect::<Vec<String>>()
    };
    let (good, bad) = (now(Some(Mark::Passed)), now(Some(Mark::Failed)));
    let mut text = format!(
        "Trong {} test case từng fail ở \"{}\" được chạy lại:\n\n",
        failed.len(),
        plain(before)
    );
    let mut line = |words: &str, bugs: &[String]| {
        if !bugs.is_empty() {
            let _ = writeln!(text, "- {} {words}: {}", bugs.len(), bugs.join(", "));
        }
    };
    line("lỗi đã hết", &good);
    line("lỗi vẫn còn", &bad);
    let rest = failed.len() - good.len() - bad.len();
    if rest > 0 {
        let _ = writeln!(text, "- {rest} lỗi chưa kiểm lại được");
    }
    (!failed.is_empty()).then_some(text)
}

/// Tests that say nothing about the software yet, and why.
fn unfinished(run: &Run) -> String {
    let mut text = String::new();
    head(&mut text, &["Test case", "Tiêu đề", "Tình trạng", "Lý do"]);
    for test in &run.tests {
        let (state, reason) = match &test.outcome {
            None => ("Chưa chạy", ""),
            Some(one) if matches!(one.mark, Mark::Blocked | Mark::Skipped) => {
                (one.mark.name(), &one.actual[..])
            }
            Some(_) => continue,
        };
        row(
            &mut text,
            &[
                cell(&test.wording.id),
                cell(&test.wording.title),
                state.into(),
                if reason.is_empty() {
                    "–".into()
                } else {
                    cell(reason)
                },
            ],
        );
    }
    text
}

/// Whether tests were chosen because of a change.
fn has_reasons(run: &Run) -> bool {
    run.tests.iter().any(|test| !test.why.is_empty())
}

fn why(test: &Test) -> String {
    let why: Vec<String> = test.why.iter().map(Reason::told).collect();
    why.join("; ")
}

fn details(run: &Run) -> String {
    let mut text = String::new();
    let mut names = vec!["Test case", "Tiêu đề", "Kết quả", "Lỗi", "Ngày chạy"];
    let reasons = has_reasons(run);
    if reasons {
        names.insert(2, "Lý do chạy lại");
    }
    head(&mut text, &names);
    for test in &run.tests {
        let outcome = test.outcome.as_ref();
        let mut cells = vec![
            cell(&test.wording.id),
            cell(&test.wording.title),
            outcome.map_or("Chưa chạy", |one| one.mark.name()).into(),
            outcome
                .map(|one| one.bug.clone())
                .filter(|bug| !bug.is_empty())
                .unwrap_or_else(|| "–".into()),
            outcome.map_or_else(|| "–".into(), |one| day(one.time)),
        ];
        if reasons {
            let why = cell(&why(test));
            cells.insert(2, if why.is_empty() { "–".into() } else { why });
        }
        row(&mut text, &cells);
    }
    text
}

pub(super) fn report(run: &Run) -> String {
    let counts = Counts::of(&run.tests);
    let mut text = format!(
        "# Test report: {}\n\n{}\n",
        plain(&run.about.name),
        table_of_facts(run)
    );
    let mut chapter = |name: &str, body: &str| {
        let _ = write!(text, "## {name}\n\n{}\n\n", body.trim_end());
    };
    chapter("Kết luận", &conclusion(run));
    if let Some(since) = since(run) {
        chapter("So với lần chạy trước", &since);
    }
    chapter("Kết quả theo chức năng", &by_group(run));
    let failed = with(run, Mark::Failed);
    if !failed.is_empty() {
        let mut bugs = String::new();
        head(
            &mut bugs,
            &["Lỗi", "Mô tả", "Mức nghiêm trọng", "Test case"],
        );
        for (test, outcome) in failed {
            row(
                &mut bugs,
                &[
                    outcome.bug.clone(),
                    cell(&bug_title(test, outcome)),
                    severity(outcome).into(),
                    cell(called(test)),
                ],
            );
        }
        chapter("Lỗi tìm thấy", &bugs);
    }
    if counts.passed + counts.failed < counts.all {
        chapter("Phần chưa test được", &unfinished(run));
    }
    chapter("Kết quả từng test case", &details(run));
    text
}

fn severity(outcome: &Outcome) -> &'static str {
    outcome.severity.map_or("Chưa đánh giá", Severity::name)
}

/// All bugs of a run, each in a section that others can work with.
pub(super) fn bugs(run: &Run) -> String {
    let mut text = format!("# Bug report: {}\n\n", plain(&run.about.name));
    text.push_str(&table_of_facts(run));
    for (test, outcome) in with(run, Mark::Failed) {
        let _ = write!(
            text,
            "\n## {} – {}\n\n",
            outcome.bug,
            plain(&bug_title(test, outcome))
        );
        let wording = &test.wording;
        let mut line = |name: &str, value: &str| {
            if !value.trim().is_empty() {
                let _ = write!(text, "**{name}:** {}\n\n", plain(value.trim()));
            }
        };
        line("Mức nghiêm trọng", severity(outcome));
        line("Test case", called(test));
        line("Yêu cầu liên quan", &wording.about.replace('\n', ", "));
        line("Bản được test", &run.about.build);
        line("Môi trường", &run.about.place);
        line("Người phát hiện", &run.about.tester);
        line("Ngày phát hiện", &day(outcome.time));
        if !wording.before.trim().is_empty() {
            let _ = write!(
                text,
                "**Tiền điều kiện**\n\n{}\n\n",
                paragraphs(&wording.before)
            );
        }
        let last = outcome.step.unwrap_or(usize::MAX);
        let steps: Vec<_> = wording
            .steps
            .iter()
            .enumerate()
            .take_while(|(at, _)| *at <= last)
            .collect();
        text.push_str("**Các bước tái hiện**\n\n");
        for (at, step) in &steps {
            let action = step.action.split_whitespace().collect::<Vec<_>>().join(" ");
            let data = step.data.split_whitespace().collect::<Vec<_>>().join(" ");
            let _ = write!(text, "{}. {}", at + 1, plain(&action));
            if !data.is_empty() {
                let _ = write!(text, " (dữ liệu: {})", plain(&data));
            }
            text.push('\n');
        }
        // What is expected at the step that went wrong, or else of the whole test.
        let expected: Vec<&str> = match outcome.step.and_then(|at| wording.steps.get(at)) {
            Some(step) if !step.expected.trim().is_empty() => vec![&step.expected],
            _ => wording
                .steps
                .iter()
                .map(|step| &step.expected[..])
                .collect(),
        };
        let _ = write!(
            text,
            "\n**Kết quả mong đợi**\n\n{}\n\n",
            paragraphs(&expected.join("\n"))
        );
        let actual = if outcome.actual.is_empty() {
            "Chưa ghi lại."
        } else {
            &outcome.actual
        };
        let _ = write!(text, "**Kết quả thực tế**\n\n{}\n\n", paragraphs(actual));
        for (at, picture) in outcome.pictures.iter().enumerate() {
            let _ = write!(text, "![{} – ảnh {}](<{picture}>)\n\n", outcome.bug, at + 1);
        }
    }
    text
}

fn steps(test: &Test, part: impl Fn(&super::Instruction) -> &str) -> String {
    let steps = &test.wording.steps;
    let said = |(at, step)| {
        let text = part(step).trim();
        (!text.is_empty()).then(|| {
            if steps.len() > 1 {
                format!("{}. {text}", at + 1)
            } else {
                text.into()
            }
        })
    };
    let all: Vec<String> = steps.iter().enumerate().filter_map(said).collect();
    all.join("\n")
}

fn workbook(run: &Run) -> Vec<Sheet> {
    let line = |cells: &[&str]| {
        cells
            .iter()
            .map(|text| (*text).into())
            .collect::<Vec<String>>()
    };
    let mut summary = vec![line(&["Mục", "Giá trị"])];
    summary.extend(facts(run).iter().map(|(name, value)| line(&[name, value])));
    let counts = Counts::of(&run.tests);
    for (name, number) in [
        ("Tổng số test case", counts.all),
        ("Pass", counts.passed),
        ("Fail", counts.failed),
        ("Blocked", counts.blocked),
        ("Skip", counts.skipped),
        ("Chưa chạy", counts.open()),
    ] {
        summary.push(line(&[name, &number.to_string()]));
    }
    summary.push(line(&["Tỷ lệ pass", &share(counts.passed, counts.all)]));
    let mut results = vec![line(&[
        "Mã",
        "Chức năng",
        "Tiêu đề",
        "Yêu cầu",
        "Ưu tiên",
        "Tiền điều kiện",
        "Các bước",
        "Dữ liệu",
        "Kết quả mong đợi",
        "Kết quả thực tế",
        "Trạng thái",
        "Mã lỗi",
        "Mức nghiêm trọng",
        "Người test",
        "Ngày chạy",
    ])];
    let reasons = has_reasons(run);
    if reasons {
        results[0].push("Lý do chạy lại".into());
    }
    for test in &run.tests {
        let wording = &test.wording;
        let outcome = test.outcome.as_ref();
        let tester = outcome.map_or("", |_| &run.about.tester);
        let severe = outcome.filter(|one| one.mark == Mark::Failed);
        results.push(line(&[
            &wording.id,
            &wording.group.join(" > "),
            &wording.title,
            &wording.about,
            &wording.priority,
            &wording.before,
            &steps(test, |step| &step.action),
            &steps(test, |step| &step.data),
            &steps(test, |step| &step.expected),
            outcome.map_or("", |one| &one.actual),
            outcome.map_or("Chưa chạy", |one| one.mark.name()),
            outcome.map_or("", |one| &one.bug),
            severe.map_or("", severity),
            tester,
            &outcome.map_or(String::new(), |one| day(one.time)),
        ]));
        if reasons {
            let row = results.last_mut().expect("it was just added");
            row.push(why(test));
        }
    }
    let sheet = |name: &str, rows| Sheet {
        name: name.into(),
        rows,
        ..Sheet::default()
    };
    vec![sheet("Tổng hợp", summary), sheet("Kết quả", results)]
}

/// Every test of a run with its result, for the agent.
pub(super) fn for_agent(run: &Run) -> String {
    let mut text = format!("Test run \"{}\": {}\n", run.about.name, told(run));
    for (name, value) in facts(run).iter().skip(1) {
        let _ = writeln!(text, "{name}: {value}");
    }
    text.push_str("All figures below are counted by Fuku. \"Pass\" and the other marks were set by the tester.\n");
    for (name, tests) in groups(run) {
        let _ = writeln!(text, "\n## {name}");
        for test in tests {
            let _ = write!(text, "- {} {}: ", test.wording.id, test.wording.title);
            let Some(outcome) = &test.outcome else {
                text.push_str("not run\n");
                continue;
            };
            text.push_str(outcome.mark.name());
            if outcome.mark == Mark::Failed {
                let _ = write!(
                    text,
                    " ({}, severity: {}, requirement: {})",
                    outcome.bug,
                    severity(outcome),
                    test.wording.about
                );
                let step = outcome.step.and_then(|at| test.wording.steps.get(at));
                if let Some(step) = step.or_else(|| test.wording.steps.last()) {
                    let _ = write!(text, "; expected: {}", shortened(&step.expected, 300));
                }
            }
            if !outcome.actual.is_empty() {
                let _ = write!(
                    text,
                    "; the tester wrote: {}",
                    shortened(&outcome.actual, 600)
                );
            }
            for picture in &outcome.pictures {
                let _ = write!(text, "; picture: {picture}");
            }
            if let Some(earlier) = &test.earlier {
                let _ = write!(text, "; before: {}", earlier.mark.name());
            }
            if !test.why.is_empty() {
                let _ = write!(text, "; chosen because: {}", why(test));
            }
            text.push('\n');
        }
    }
    text
}

impl Project {
    /// Writes the report of a run as a document, or a new version of it. Returns its name.
    pub fn report_run(&self, id: &str) -> Result<String> {
        let run = self.runs.load(id)?;
        if run.tests.iter().all(|test| test.outcome.is_none()) {
            return Err("Test run này chưa có kết quả nào để viết report.".into());
        }
        self.write_about(&run, "Test report", &report(&run))
    }

    /// Writes the bugs of a run as a document, or a new version of it. Returns its name.
    pub fn report_bugs(&self, id: &str) -> Result<String> {
        let run = self.runs.load(id)?;
        if with(&run, Mark::Failed).is_empty() {
            return Err("Test run này chưa có test case nào fail.".into());
        }
        self.write_about(&run, "Bug report", &bugs(&run))
    }

    fn write_about(&self, run: &Run, kind: &str, text: &str) -> Result<String> {
        let bad = |char: char| char.is_control() || "\\/:*?\"<>|.".contains(char);
        let name = run.about.name.replace(bad, " ");
        let name: String = name.chars().take(LONGEST_NAME).collect();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = format!("{kind} {name}.docx");
        let name = name.replace(" .docx", ".docx");
        self.documents.next_turn();
        self.documents.save(&name, text, &self.files)?;
        self.documents.next_turn();
        Ok(name)
    }

    /// An Excel file with every test and what came out.
    pub fn export_run(&self, id: &str) -> Result<Vec<u8>> {
        write_sheets(&workbook(&self.runs.load(id)?), &self.files)
    }
}
