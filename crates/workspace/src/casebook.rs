//! The tests of a document as an Excel file of the company takes them: one sheet for each screen, and the rest beside.

use fuku_template::casebook::{Case, Extra, Line, Screen};

use crate::{
    Files,
    cases::{self, of_tests, tests},
    excel::lines,
    grid::{Grid, Row},
    markdown::{Block, parse, plain},
};

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Tests {
    pub screens: Vec<Screen>,
    pub extras: Vec<Extra>,
}

impl Tests {
    pub(crate) fn is_empty(&self) -> bool {
        self.screens.is_empty()
    }
}

pub(crate) fn tests_in(text: &str, files: &Files) -> Tests {
    let blocks = parse(text, files).blocks;
    let mut found = Tests::default();
    for case in tests(&blocks) {
        let name = if case.chapter.is_empty() {
            "Test case"
        } else {
            &case.chapter
        };
        if found
            .screens
            .last()
            .is_none_or(|screen| screen.name != name)
        {
            found.screens.push(Screen {
                name: name.into(),
                ..Screen::default()
            });
        }
        let screen = found.screens.last_mut().expect("there is one now");
        add(screen, case);
    }
    for screen in &mut found.screens {
        screen.code = code(screen);
    }
    if !found.is_empty() {
        found.extras = extras(&blocks, &found.screens);
    }
    found
}

/// Adds a test below the names of its groups.
fn add(screen: &mut Screen, case: cases::Case) {
    let mut path = case.path;
    if !case.group.is_empty() && case.group != case.chapter {
        path.insert(0, case.group);
    }
    let mut around: Vec<&str> = Vec::new();
    for line in &screen.lines {
        if let Line::Group(depth, name) = line {
            around.truncate(depth - 1);
            around.push(name);
        }
    }
    let same = path.iter().zip(&around).take_while(|(new, old)| new == old);
    let mut same = same.count();
    if path.len() == same && around.len() > same {
        // It stands in the outer group, next to the inner ones: say that name again.
        same = same.saturating_sub(1);
    }
    let new = path.into_iter().enumerate().skip(same);
    let new: Vec<Line> = new.map(|(at, name)| Line::Group(at + 1, name)).collect();
    screen.lines.extend(new);
    let more = case.more.into_iter();
    let more: Vec<String> = more.map(|(name, text)| format!("{name}: {text}")).collect();
    screen.lines.push(Line::Case(Box::new(Case {
        id: case.id,
        title: case.title,
        steps: case.told.action,
        data: case.told.data,
        expected: case.told.expected,
        before: case.before,
        about: case.about,
        priority: case.priority,
        sort: case.sort,
        note: more.join("\n"),
    })));
}

/// What all ids of a screen begin with: `TC_LOGIN` for TC_LOGIN_01 and TC_LOGIN_02.
fn code(screen: &Screen) -> String {
    let ids = screen.lines.iter().filter_map(|line| match line {
        Line::Case(case) => Some(case.id.as_str()),
        Line::Group(..) => None,
    });
    let same = |first: &str, second: &str| {
        let same = first.chars().zip(second.chars());
        let same = same.take_while(|(one, other)| one == other);
        same.map(|(char, _)| char).collect::<String>()
    };
    let common = ids
        .map(String::from)
        .reduce(|one, other| same(&one, &other));
    let common = common.unwrap_or_default();
    let common = common.trim_end_matches(|char: char| char.is_ascii_digit());
    common.trim_end_matches(['-', '_', '.', ' ']).into()
}

/// Everything that is no test, by the headings above it. What stands beside the tests of a screen comes together.
fn extras(blocks: &[Block], screens: &[Screen]) -> Vec<Extra> {
    let mut notes = Extra {
        name: "Ghi chú".into(),
        ..Extra::default()
    };
    let mut found: Vec<Extra> = Vec::new();
    // The name of the chapter, and whether it holds tests.
    let mut chapter: Option<(String, bool)> = None;
    let mut told = false;
    for block in blocks {
        if let Block::Heading(_, spans) = block {
            let name = plain(spans).trim().to_string();
            let known = screens.iter().any(|screen| screen.name == name);
            // The sections of single tests are in the sheets already.
            let single = screens.iter().flat_map(|screen| &screen.lines).any(|line| {
                matches!(line, Line::Case(case) if !case.id.is_empty() && name.contains(&case.id))
            });
            chapter = Some((name, known || single));
            told = false;
            continue;
        }
        let rows = match block {
            block if of_tests(block) => continue,
            Block::Table(rows) => {
                let grid = Grid::of(rows);
                let row = |row: &Row| match row {
                    Row::Title(name) | Row::Group(_, name) => (true, vec![plain(name)]),
                    Row::Head(cells) | Row::Cells(cells) => {
                        let texts = cells.iter().map(|cell| plain(cell).trim().to_string());
                        (matches!(row, Row::Head(_)), texts.collect())
                    }
                };
                grid.rows.iter().map(row).collect()
            }
            block => {
                let lines = lines(block).into_iter();
                let lines: Vec<_> = lines.map(|line| (false, vec![line])).collect();
                if lines.is_empty() {
                    continue;
                }
                lines
            }
        };
        let (name, beside) = chapter.clone().unwrap_or(("Ghi chú".into(), true));
        let extra = if beside {
            if !told && chapter.is_some() {
                notes.rows.push((true, vec![name]));
                told = true;
            }
            &mut notes
        } else {
            if found.last().is_none_or(|extra| extra.name != name) {
                found.push(Extra {
                    name,
                    ..Extra::default()
                });
            }
            found.last_mut().expect("there is one now")
        };
        if !extra.rows.is_empty() && !(beside && told) {
            extra.rows.push((false, Vec::new()));
        }
        extra.rows.extend(rows);
    }
    if !notes.rows.is_empty() {
        found.push(notes);
    }
    found
}

#[cfg(test)]
mod tests_of_it {
    use super::*;

    fn read(text: &str) -> Tests {
        let folder = tempfile::tempdir().unwrap();
        tests_in(text, &Files::open(folder.path()).unwrap())
    }

    const HEAD: &str =
        "| Mã | Tiêu đề | Các bước | Kết quả mong đợi | Bug |\n|---|---|---|---|---|\n";

    #[test]
    fn every_chapter_with_tests_is_a_screen() {
        let found = read(&format!(
            "# Đăng nhập\n\nChạy trên Chrome.\n\n{HEAD}\
             | # Giao diện |\n| TC_LOGIN_01 | Bố cục | 1. Mở trang<br>2. Nhìn | Đúng | B1 |\n\
             | # Trường |\n| ## Email |\n| TC_LOGIN_02 | Để trống | Bấm Lưu | Báo lỗi | |\n\n\
             # Dữ liệu\n\n| Ký hiệu | Giá trị |\n|---|---|\n| An | an@truong.example |\n\n\
             # Đăng xuất\n\n{HEAD}| TC_LOGOUT_01 | Thoát | Bấm Thoát | Về trang đầu | |\n"
        ));
        let names: Vec<&str> = found.screens.iter().map(|one| &*one.name).collect();
        assert_eq!(names, ["Đăng nhập", "Đăng xuất"]);
        let codes: Vec<&str> = found.screens.iter().map(|one| &*one.code).collect();
        assert_eq!(codes, ["TC_LOGIN", "TC_LOGOUT"]);
        let shown = |line: &Line| match line {
            Line::Group(depth, name) => format!("{depth} {name}"),
            Line::Case(case) => format!("{} {}", case.id, case.note),
        };
        let lines: Vec<String> = found.screens[0].lines.iter().map(shown).collect();
        let expected = [
            "1 Giao diện",
            "TC_LOGIN_01 Bug: B1",
            "1 Trường",
            "2 Email",
            "TC_LOGIN_02 ",
        ];
        assert_eq!(lines, expected);
        let Line::Case(first) = &found.screens[0].lines[1] else {
            panic!("it is a test");
        };
        assert_eq!(first.steps, "1. Mở trang\n2. Nhìn");
        let extras: Vec<(&str, usize)> = found
            .extras
            .iter()
            .map(|one| (&*one.name, one.rows.len()))
            .collect();
        assert_eq!(
            extras,
            [("Dữ liệu", 2), ("Ghi chú", 2)],
            "nothing gets lost"
        );
    }

    #[test]
    fn other_workbooks_have_no_tests() {
        assert!(read("# Việc\n\n| Việc | Người |\n|---|---|\n| Viết | An |\n").is_empty());
    }
}
