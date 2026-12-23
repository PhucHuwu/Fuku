//! Checks that need no AI: they count and compare, which models get wrong in long documents.

use std::{collections::BTreeSet, fmt::Write as _, sync::LazyLock};

use regex::Regex;

use crate::{
    Files, Project, Reading, Result,
    markdown::{Block, Parsed, parse, plain},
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
struct Line {
    text: String,
    heading: bool,
    /// Number of the table it belongs to.
    table: Option<usize>,
}

fn lines(blocks: &[Block], tables: &mut usize, found: &mut Vec<Line>) {
    for block in blocks {
        let mut add = |text: String, heading, table| {
            found.push(Line {
                text,
                heading,
                table,
            })
        };
        match block {
            Block::Heading(_, spans) => add(plain(spans), true, None),
            Block::Paragraph(spans) => add(plain(spans), false, None),
            Block::Table(rows) => {
                *tables += 1;
                for row in rows.iter().skip(1) {
                    let cells: Vec<_> = row.iter().map(|cell| plain(cell)).collect();
                    add(cells.join(" | "), false, Some(*tables));
                }
            }
            Block::List { items, .. } => {
                for item in items {
                    lines(item, tables, found);
                }
            }
            Block::Quote(blocks) => lines(blocks, tables, found),
            Block::Code(_) | Block::Contents | Block::PageBreak => {}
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
    };
    reading.passages.iter().map(line).collect()
}

impl Project {
    /// A document written in Fuku, or a file of the project.
    fn lines(&self, name: &str) -> Result<Vec<Line>> {
        if let Ok(document) = self.documents.load(name, None) {
            return Ok(from_markdown(&document.text, &self.files));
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
        let project = Project::open(folder.path()).unwrap();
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
    fn requirements_without_tests_are_found() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path()).unwrap();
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
