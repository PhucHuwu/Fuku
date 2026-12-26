//! What stands before the first chapter of a document: its title, facts such as the version, and the history of its
//! changes.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::LazyLock,
};

use fuku_template::house::{Change, Columns, Field, Needs, Role, is_front, is_project};
use pulldown_cmark::{Event, Parser};
use regex::Regex;

use crate::{
    comments::{tokens, written},
    documents::PDF,
    layout::LONGEST_ABOVE,
    markdown::{cells, without_sources},
    title_page::TitlePage,
};

/// The agent writes this where nobody has told it something.
pub(crate) const UNKNOWN: &str = "Cần bổ sung";
const CONTENTS: &str = "[TOC]";

/// The first lines of a document, whatever language it is written in.
pub(crate) trait Opening {
    /// Whether something stands above the title. Official papers have the motto of the country there, and they keep
    /// their own form.
    fn paper(&self) -> bool;
    /// What the text says. Something that it leaves open has an empty text.
    fn values(&self) -> BTreeMap<Role, String>;
    /// The history in the text, the oldest first.
    fn changes(&self) -> Option<Vec<Change>>;
    /// The text with other facts. What has no place in it is left out.
    fn change(&self, values: &BTreeMap<Role, String>, changes: &[Change]) -> String;
    /// The title as a cover without a place for the project shows it.
    fn full_title(&self, values: &BTreeMap<Role, String>) -> String;
    fn has_contents(&self) -> bool;
    /// The text without what the pages before it show.
    fn leave(&self, needs: &Needs, contents: bool) -> String;
}

/// Reads them. `name` is that of the document.
pub(crate) fn opening<'a>(name: &str, text: &'a str) -> Box<dyn Opening + 'a> {
    if name.ends_with(PDF) {
        Box::new(TitlePage::read(text))
    } else {
        Box::new(Preface::read(text))
    }
}

/// Something that is known about the document, and where it stands.
#[derive(Clone, Debug)]
struct Fact {
    role: Role,
    line: usize,
    place: Range<usize>,
}

/// A table, and the line above it that names it.
#[derive(Clone, Debug)]
struct Table {
    name: Option<usize>,
    lines: Range<usize>,
}

/// The text without what can stand on the first pages of a Word file instead: names, facts, the history.
pub(crate) fn without_front(text: &str) -> String {
    let all = Needs {
        roles: Role::ALL.into(),
        history: [Field::Content].into(),
    };
    Preface::read(text).leave(&all, false)
}

pub(crate) struct Preface<'a> {
    lines: Vec<&'a str>,
    title: Option<usize>,
    facts: Vec<Fact>,
    tables: Vec<Table>,
    history: Option<(Table, Columns)>,
    paper: bool,
}

impl<'a> Preface<'a> {
    pub fn read(text: &'a str) -> Self {
        let lines: Vec<&str> = text.split('\n').collect();
        let headings = headings(&lines);
        let tops: Vec<_> = headings
            .iter()
            .filter(|(_, level, _)| *level == 1)
            .collect();
        // The same rule as for the pages of a Word file.
        let title = match (&tops[..], headings.first()) {
            ([(line, ..)], Some((first, ..))) if line == first => Some(*line),
            _ => None,
        };
        let above = |line: &&str| !line.trim().is_empty();
        let title = title.filter(|&title| {
            let mut above = lines[..title].iter().filter(|line| above(line));
            above.all(|line| line.chars().count() < LONGEST_ABOVE && !line.starts_with(['|', '`']))
        });
        let paper = title.is_some_and(|title| lines[..title].iter().any(above));
        let start = title.map_or(0, |title| title + 1);
        let chapter = headings
            .iter()
            .find(|(line, _, text)| *line >= start && !is_front(&plain(text)));
        let end = chapter.map_or(lines.len(), |(line, ..)| *line);
        let mut facts = Vec::new();
        let (mut found, mut history) = (Vec::new(), None);
        for table in tables(&lines) {
            let first = &lines[table.lines.start];
            let names: Vec<String> = cells(first).into_iter().map(plain).collect();
            let named = table.name.is_some_and(|name| {
                let name = plain(lines[name].trim_start_matches(['#', ' ']));
                is_front(&name)
            });
            if (named || table.lines.start < end)
                && history.is_none()
                && let Some(columns) = Columns::of(&names)
            {
                history = Some((table, columns));
            } else if (start..end).contains(&table.lines.start) {
                let before = facts.len();
                for line in table.lines.clone() {
                    facts.extend(in_row(lines[line], line));
                }
                if facts.len() > before {
                    found.push(table);
                }
            }
        }
        for (line, text) in lines.iter().enumerate().take(end).skip(start) {
            if !text.trim_start().starts_with('|') {
                facts.extend(in_line(text, line));
            }
        }
        facts.sort_by_key(|fact| (fact.line, fact.place.start));
        Self {
            lines,
            title,
            facts,
            tables: found,
            history,
            paper,
        }
    }

    fn value(&self, fact: &Fact) -> String {
        known(&self.lines[fact.line][fact.place.clone()])
    }

    /// The title and the project, when both stand in the title.
    fn parted(&self) -> Option<(Range<usize>, Range<usize>)> {
        static DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+[–—-]\s+|:\s+").unwrap());
        let line = self.lines[self.title?];
        let project = self.facts.iter().find(|fact| fact.role == Role::Project);
        let project = project.map(|fact| self.value(fact).to_lowercase());
        let mut dashes = DASH.find_iter(line);
        let dash = dashes.find(|dash| {
            let after = known(&line[dash.end()..]);
            is_project(&after) || project.as_ref() == Some(&after.to_lowercase())
        })?;
        let end = line.trim_end().len();
        Some((after_marks(line)..dash.start(), dash.end()..end))
    }

    /// The rows of the history. Those that stay the same keep their citations.
    fn rewritten(&self, table: &Table, columns: &Columns, changes: &[Change]) -> Vec<String> {
        let rows = &self.lines[table.lines.start + 2..table.lines.end];
        let old = self.changes().unwrap_or_default();
        let samples: Vec<String> = rows.first().map_or(Vec::new(), |row| {
            cells(row).into_iter().map(plain).collect()
        });
        let row = |(index, change): (usize, &Change)| {
            if old.get(index) == Some(change) {
                return rows[index].to_string();
            }
            let before: Vec<&str> = rows.get(index).map_or(Vec::new(), |row| cells(row));
            let texts = columns.write(changes, index, &samples);
            let cells = texts.iter().enumerate().map(|(at, text)| {
                let left_open = before.get(at).filter(|cell| known(cell).is_empty());
                match left_open {
                    Some(cell) if text.is_empty() => cell.trim().to_string(),
                    _ => written(&tokens(text), true),
                }
            });
            format!("| {} |", cells.collect::<Vec<_>>().join(" | "))
        };
        changes.iter().enumerate().map(row).collect()
    }
}

impl Opening for Preface<'_> {
    fn paper(&self) -> bool {
        self.paper
    }

    fn values(&self) -> BTreeMap<Role, String> {
        let mut values = BTreeMap::new();
        if let Some(title) = self.title {
            let line = self.lines[title];
            let whole = after_marks(line)..line.len();
            let (title, project) = self.parted().map_or((whole, None), |(title, project)| {
                (title, Some(known(&line[project])))
            });
            values.insert(Role::Title, known(&line[title]));
            values.extend(project.map(|project| (Role::Project, project)));
        }
        for fact in &self.facts {
            let value = self.value(fact);
            let old: &mut String = values.entry(fact.role).or_default();
            // The row of a project tells more than the title.
            if old.is_empty() || (fact.role == Role::Project && !value.is_empty()) {
                *old = value;
            }
        }
        values
    }

    fn changes(&self) -> Option<Vec<Change>> {
        let (table, columns) = self.history.as_ref()?;
        let rows = self.lines[table.lines.clone()].iter().skip(2);
        let read = |line: &&str| {
            let cells: Vec<String> = cells(line).into_iter().map(known).collect();
            columns.read(&cells)
        };
        Some(rows.map(read).collect())
    }

    fn change(&self, values: &BTreeMap<Role, String>, changes: &[Change]) -> String {
        let mut lines: Vec<String> = self.lines.iter().map(|line| (*line).into()).collect();
        let mut places = self.facts.clone();
        if let (Some(line), Some((title, project))) = (self.title, self.parted()) {
            for (role, place) in [(Role::Title, title), (Role::Project, project)] {
                places.push(Fact { role, line, place });
            }
        } else if let Some(line) = self.title {
            let place = after_marks(self.lines[line])..self.lines[line].trim_end().len();
            let role = Role::Title;
            places.push(Fact { role, line, place });
        }
        // From the end, so that the other places stay where they are.
        places.sort_by_key(|fact| (fact.line, fact.place.start));
        for fact in places.iter().rev() {
            let Some(new) = values.get(&fact.role).map(|new| new.trim()) else {
                continue;
            };
            if new == self.value(fact) {
                continue;
            }
            let new = if new.is_empty() { UNKNOWN } else { new };
            let new = written(&tokens(new), true);
            lines[fact.line].replace_range(fact.place.clone(), &new);
        }
        if let Some((table, columns)) = &self.history {
            let rows = self.rewritten(table, columns, changes);
            lines.splice(table.lines.start + 2..table.lines.end, rows);
        }
        lines.join("\n")
    }

    fn full_title(&self, values: &BTreeMap<Role, String>) -> String {
        let value = |role: Role| values.get(&role).map_or("", |value| value.trim());
        let (title, project) = (value(Role::Title), value(Role::Project));
        if self.parted().is_some() && !project.is_empty() {
            format!("{title} – {project}")
        } else {
            title.into()
        }
    }

    fn has_contents(&self) -> bool {
        self.lines
            .iter()
            .any(|line| line.trim().eq_ignore_ascii_case(CONTENTS))
    }

    fn leave(&self, needs: &Needs, contents: bool) -> String {
        let mut gone: BTreeSet<usize> = BTreeSet::new();
        if !self.paper {
            if needs.roles.contains(&Role::Title) {
                gone.extend(self.title);
            }
            let shown = |line: &usize| {
                let mut facts = self.facts.iter().filter(|fact| fact.line == *line);
                let some = facts.clone().next().is_some();
                // What nobody knows is only a gap in the text.
                some && facts
                    .all(|fact| needs.roles.contains(&fact.role) || self.value(fact).is_empty())
            };
            let in_table =
                |line: &usize| self.tables.iter().any(|table| table.lines.contains(line));
            for table in &self.tables {
                let (head, rows) = (table.lines.start, table.lines.start + 2..table.lines.end);
                let left = rows.clone().any(|line| !shown(&line));
                let named = self.facts.iter().any(|fact| fact.line == head);
                if left || (named && !shown(&head)) {
                    gone.extend(rows.filter(shown));
                } else {
                    gone.extend(table.lines.clone());
                    gone.extend(table.name);
                }
            }
            let lines = self.facts.iter().map(|fact| fact.line);
            gone.extend(lines.filter(|line| !in_table(line) && shown(line)));
        }
        if let Some((table, _)) = self.history.as_ref().filter(|_| !needs.history.is_empty()) {
            gone.extend(table.lines.clone());
            gone.extend(table.name);
        }
        let headings = headings(&self.lines);
        for (at, (line, _, text)) in headings.iter().enumerate() {
            let end = headings
                .get(at + 1)
                .map_or(self.lines.len(), |(next, ..)| *next);
            let below = line + 1..end;
            let empty = |line: usize| gone.contains(&line) || self.lines[line].trim().is_empty();
            if is_front(&plain(text))
                && below.clone().any(|line| gone.contains(&line))
                && below.clone().all(empty)
            {
                gone.insert(*line);
            }
        }
        let kept = self.lines.iter().enumerate();
        let kept = kept.filter(|(line, _)| !gone.contains(line));
        let kept: Vec<&str> = kept.map(|(_, line)| *line).collect();
        // The content begins on a new page anyway.
        let empty = |line: &&&str| matches!(line.trim(), "" | "---" | "***" | "___");
        let start = kept.iter().take_while(empty).count();
        let text = kept[start..].join("\n");
        if contents && !self.has_contents() {
            format!("{CONTENTS}\n\n{text}")
        } else {
            text
        }
    }
}

/// Line, level and text of every heading.
fn headings<'a>(lines: &[&'a str]) -> Vec<(usize, usize, &'a str)> {
    let mut code = false;
    let heading = |(index, line): (usize, &&'a str)| {
        code ^= line.trim_start().starts_with("```");
        let text = line.trim_start_matches('#');
        let level = line.len() - text.len();
        let is = !code && (1..=6).contains(&level) && text.starts_with(' ');
        is.then(|| (index, level, text.trim()))
    };
    lines.iter().enumerate().filter_map(heading).collect()
}

fn tables(lines: &[&str]) -> Vec<Table> {
    let (mut found, mut code): (Vec<Table>, bool) = (Vec::new(), false);
    let mut open = false;
    for (index, line) in lines.iter().enumerate() {
        code ^= line.trim_start().starts_with("```");
        let row = !code && line.trim_start().starts_with('|');
        match found.last_mut().filter(|_| open && row) {
            Some(table) => table.lines.end = index + 1,
            None if row => found.push(Table {
                name: lines[..index]
                    .iter()
                    .rposition(|line| !line.trim().is_empty())
                    .filter(|&above| {
                        let above = lines[above].trim();
                        above.starts_with('#') || above.starts_with("**") || is_front(&plain(above))
                    }),
                lines: index..index + 1,
            }),
            None => {}
        }
        open = row;
    }
    // A name and a line of dashes make a table.
    found.retain(|table| table.lines.len() > 2);
    found
}

/// Facts in the cells of a row, each behind its name.
fn in_row(line: &str, number: usize) -> Vec<Fact> {
    let place = |cell: &str| {
        let start = cell.as_ptr() as usize - line.as_ptr() as usize;
        start..start + cell.len()
    };
    let cells = cells(line);
    let pairs = cells.windows(2).step_by(2);
    let fact = |pair: &[&str]| {
        let role = Role::of(&plain(pair[0]))?;
        Some(Fact {
            role,
            line: number,
            place: narrowed(role, line, place(pair[1])),
        })
    };
    pairs.filter_map(fact).collect()
}

/// A line such as "**Phiên bản:** 0.1".
fn in_line(line: &str, number: usize) -> Option<Fact> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:[-*+]\s+)?[*_]*([^:*_]{2,40}?)[*_]*\s*:[*_]*\s*(.*)$").unwrap()
    });
    let found = NAMED.captures(line)?;
    let role = Role::of(found.get(1)?.as_str())?;
    Some(Fact {
        role,
        line: number,
        place: narrowed(role, line, found.get(2)?.range()),
    })
}

/// Without the space around a value. "0.1 (bản nháp)" is version 0.1.
fn narrowed(role: Role, line: &str, place: Range<usize>) -> Range<usize> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)*").unwrap());
    let text = &line[place.clone()];
    let start = place.start + (text.len() - text.trim_start().len());
    let text = text.trim();
    let number = NUMBER.find(text).filter(|_| role == Role::Version);
    number.map_or(start..start + text.len(), |number| {
        start + number.start()..start + number.end()
    })
}

/// Where the text of a heading begins.
fn after_marks(line: &str) -> usize {
    let text = line.trim_start_matches('#').trim_start();
    line.len() - text.len()
}

/// A text without its marks and its citations.
fn plain(text: &str) -> String {
    let text = without_sources(text).replace("<br>", " ");
    let mut plain = String::new();
    // Escaped, or "1. Tổng quan" would be a list.
    for event in Parser::new(&format!("\u{200b}{}", text.trim())) {
        match event {
            Event::Text(text) | Event::Code(text) => plain.push_str(&text),
            Event::SoftBreak | Event::HardBreak => plain.push(' '),
            _ => {}
        }
    }
    plain.trim_matches(['\u{200b}', ' ']).replace("  ", " ")
}

/// Whether words only say that nobody knows it yet.
pub(crate) fn is_missing(text: &str) -> bool {
    static MISSING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:(?:cần|chưa|sẽ) (?:được )?(?:bổ sung|xác nhận|điền|có|rõ|biết|xác định|cập nhật)|n/?a|tbd|[\W_]*)$").unwrap()
    });
    MISSING.is_match(text)
}

/// A text without its marks, and nothing for "Cần bổ sung" and the like.
fn known(text: &str) -> String {
    let text = plain(text);
    if is_missing(&text) {
        String::new()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    const SRS: &str = "# Đặc tả yêu cầu phần mềm – Phần mềm thư viện

| Thông tin | Nội dung |
|---|---|
| Dự án | Phần mềm thư viện [[bien-ban.txt:1]] |
| Phiên bản | 0.1 (bản nháp) |
| Ngày | 23/12/2026 |
| Người lập | Cần bổ sung |
| Tài liệu liên quan | Test case.xlsx |

**Lịch sử thay đổi**

| Phiên bản | Ngày | Người sửa | Nội dung |
|---|---|---|---|
| 0.1 | 23/12/2026 | Cần bổ sung | Bản đầu [[bien-ban.txt:1-9]] |

[TOC]

## Giới thiệu

| Phiên bản | Tên |
|---|---|
| 2.0 | Máy chủ |
";

    fn needs(roles: &[Role], history: bool) -> Needs {
        Needs {
            roles: roles.iter().copied().collect(),
            history: history.then_some(Field::Content).into_iter().collect(),
        }
    }

    #[test]
    fn the_first_lines_tell_what_a_document_is() {
        let preface = Preface::read(SRS);
        let values = preface.values();
        let value = |role: Role| values.get(&role).map(String::as_str);
        assert_eq!(value(Role::Title), Some("Đặc tả yêu cầu phần mềm"));
        assert_eq!(value(Role::Project), Some("Phần mềm thư viện"));
        assert_eq!(value(Role::Version), Some("0.1"));
        assert_eq!(value(Role::Date), Some("23/12/2026"));
        assert_eq!(value(Role::Author), Some(""));
        assert_eq!(value(Role::Approver), None);
        let changes = preface.changes().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(
            (&changes[0].author[..], &changes[0].content[..]),
            ("", "Bản đầu")
        );
        assert!(!preface.paper && preface.has_contents());
    }

    #[test]
    fn facts_change_where_they_stand() {
        let preface = Preface::read(SRS);
        let mut values = preface.values();
        let mut changes = preface.changes().unwrap();
        assert_eq!(preface.change(&values, &changes), SRS);
        values.insert(Role::Project, "Thư viện số".into());
        values.insert(Role::Version, "0.2".into());
        values.insert(Role::Author, "Hà | Tâm".into());
        changes.push(Change {
            version: "0.2".into(),
            date: "25/12/2026".into(),
            author: "Hà".into(),
            content: "Thêm UC05".into(),
            ..Change::default()
        });
        let text = preface.change(&values, &changes);
        for line in [
            "# Đặc tả yêu cầu phần mềm – Thư viện số",
            "| Dự án | Thư viện số |",
            "| Phiên bản | 0.2 (bản nháp) |",
            "| Người lập | Hà \\| Tâm |",
            "| 0.1 | 23/12/2026 | Cần bổ sung | Bản đầu [[bien-ban.txt:1-9]] |",
            "| 0.2 | 25/12/2026 | Hà | Thêm UC05 |",
            "| 2.0 | Máy chủ |",
        ] {
            assert!(text.lines().any(|found| found == line), "{line}\n{text}");
        }
        let again = Preface::read(&text);
        assert_eq!(again.values()[&Role::Author], "Hà | Tâm");
        assert_eq!(again.changes().unwrap(), changes);
        // Only the content of a row is changed.
        changes[0].content = "Bản đầu tiên".into();
        let text = again.change(&values, &changes);
        assert!(
            text.contains("| 0.1 | 23/12/2026 | Cần bổ sung | Bản đầu tiên |"),
            "{text}"
        );
    }

    #[test]
    fn a_cover_takes_what_it_shows() {
        let preface = Preface::read(SRS);
        let all = [Role::Title, Role::Project, Role::Version, Role::Date];
        let text = preface.leave(&needs(&all, true), true);
        assert!(
            text.starts_with("| Thông tin | Nội dung |\n|---|---|\n| Tài liệu liên quan |"),
            "{text}"
        );
        assert!(!text.contains("Lịch sử") && text.contains("[TOC]\n\n## Giới thiệu"));
        let text = preface.leave(&needs(&all[2..], false), true);
        assert!(
            text.starts_with("# Đặc tả") && text.contains("| Dự án |"),
            "{text}"
        );
        assert!(text.contains("**Lịch sử thay đổi**") && !text.contains("Người lập"));
        let bare = "# Báo cáo kiểm thử đợt 1 – Phần mềm đặt phòng\n\nTóm tắt.\n\n## Kết quả\n";
        let preface = Preface::read(bare);
        assert_eq!(
            preface.full_title(&preface.values()),
            "Báo cáo kiểm thử đợt 1 – Phần mềm đặt phòng"
        );
        assert_eq!(
            preface.leave(&needs(&all, true), true),
            "[TOC]\n\nTóm tắt.\n\n## Kết quả\n"
        );
    }

    #[test]
    fn official_papers_keep_their_first_lines() {
        let text = "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM<br>Độc lập – Tự do – Hạnh phúc\n\n# BIÊN BẢN NGHIỆM THU\n\nSố: 03/BBNT\n\nDự án: Phần mềm đặt phòng [[SRS.docx:1]]\n\n## I. Thành phần\n";
        let preface = Preface::read(text);
        assert!(preface.paper);
        assert_eq!(preface.values()[&Role::Code], "03/BBNT");
        assert_eq!(preface.values()[&Role::Project], "Phần mềm đặt phòng");
        assert_eq!(preface.leave(&needs(&Role::ALL, true), false), text);
    }

    #[test]
    fn chapters_with_facts_stay_in_the_text() {
        // The first table is a part of the minutes, and the history can stand at the end.
        let text = "# Biên bản họp\n\n## Thông tin chung\n\n| Mục | Nội dung |\n|---|---|\n| Thời gian | 25/11/2026 |\n\n## Lịch sử thay đổi\n\n| Phiên bản | Nội dung |\n|---|---|\n| 1.0 | Tạo mới |\n";
        let preface = Preface::read(text);
        assert_eq!(preface.values().keys().collect::<Vec<_>>(), [&Role::Title]);
        assert_eq!(preface.changes().unwrap()[0].version, "1.0");
        let left = preface.leave(&needs(&Role::ALL, true), false);
        assert!(
            left.starts_with("## Thông tin chung") && !left.contains("Lịch sử"),
            "{left}"
        );
        let informed = "# SRS\n\n## Thông tin tài liệu\n\n- **Phiên bản:** 1.2\n- Người duyệt: Lê Minh\n\n## Phạm vi\n";
        let preface = Preface::read(informed);
        assert_eq!(preface.values()[&Role::Version], "1.2");
        assert_eq!(preface.values()[&Role::Approver], "Lê Minh");
        let left = preface.leave(&needs(&Role::ALL, true), false);
        assert_eq!(left, "## Phạm vi\n");
    }
}
