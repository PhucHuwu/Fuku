//! Pictures made from the figures, dates and levels of a document have to say the same as its tables.

use std::{collections::BTreeSet, sync::LazyLock};

use fuku_diagram::{Chart, Gantt, Grid, same};
use regex::Regex;

use super::{Line, kind};

/// The names of the columns of a table, and its rows.
pub(super) struct Table<'a> {
    head: Vec<String>,
    rows: Vec<Vec<&'a str>>,
}

pub(super) fn tables(lines: &[Line]) -> Vec<Table<'_>> {
    let mut tables: Vec<(usize, Table)> = Vec::new();
    for line in lines {
        let Some(number) = line.table else {
            continue;
        };
        let cells = line.text.split(" | ").collect();
        match tables.last_mut().filter(|table| table.0 == number) {
            Some((_, table)) => table.rows.push(cells),
            None => {
                let table = Table {
                    head: line.head.split(" | ").map(bare).collect(),
                    rows: vec![cells],
                };
                tables.push((number, table));
            }
        }
    }
    tables.into_iter().map(|(_, table)| table).collect()
}

/// The words of a cell, without its sources and remarks.
fn bare(cell: &str) -> String {
    static REMARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^()]*\)|\[.*").unwrap());
    same(REMARK.replace_all(cell, "").trim())
}

impl Table<'_> {
    /// The only row that has this name.
    fn row(&self, name: &str) -> Option<&[&str]> {
        let name = bare(name);
        let mut found = self
            .rows
            .iter()
            .filter(|row| row.iter().any(|cell| bare(cell) == name));
        let row = found.next()?;
        found.next().is_none().then_some(row)
    }

    fn column(&self, fits: impl Fn(&str) -> bool) -> Option<usize> {
        self.head.iter().position(|name| fits(name))
    }
}

/// What a figure in a cell may mean, as 1.250 is a thousand or a little more than one, and whether it is a percentage.
fn amounts(cell: &str) -> Option<(Vec<f64>, bool)> {
    static FIGURE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([-−–]?)(\d[\d.,]*(?: \d{3})*)\s*(%?)(?:\s.*)?$").unwrap());
    let cell = bare(cell);
    let found = FIGURE.captures(&cell)?;
    let digits = found[2].trim_end_matches(['.', ',']).replace(' ', "");
    let mut values: Vec<f64> = [(".", ","), (",", ".")]
        .iter()
        .filter_map(|(thousands, point)| {
            let written = digits.replace(thousands, "").replace(point, ".");
            let value: f64 = written.parse().ok()?;
            Some(if found[1].is_empty() { value } else { -value })
        })
        .collect();
    values.dedup();
    (!values.is_empty()).then_some((values, !found[3].is_empty()))
}

/// Whether two figures are the same, apart from rounding.
fn equal(one: f64, other: f64) -> bool {
    let places = |value: f64| {
        let text = value.to_string();
        text.split_once('.')
            .map_or(0, |(_, part)| part.len().min(6))
    };
    let places = places(one).min(places(other)) as i32;
    (one - other).abs() <= 0.5 * 10f64.powi(-places) + 1e-9
}

/// A figure of a chart, with what the table says there when that is something else.
struct Compared<'a> {
    name: &'a str,
    group: &'a str,
    drawn: f64,
    written: Option<String>,
}

fn compared<'a>(
    (name, group, drawn): (&'a str, &'a str, f64),
    percent: bool,
    cell: &str,
) -> Option<Compared<'a>> {
    let (values, share) = amounts(cell)?;
    // A share and a count of the same thing cannot be compared.
    if percent != share && !values.iter().any(|value| equal(*value, drawn)) {
        return None;
    }
    let agrees = values.iter().any(|value| equal(*value, drawn));
    Some(Compared {
        name,
        group,
        drawn,
        written: (!agrees).then(|| cell.trim().to_string()),
    })
}

/// Figures of a chart that its table gives in another way.
pub(super) fn chart(chart: &Chart, tables: &[Table]) -> Vec<String> {
    let figures: Vec<_> = chart.figures().collect();
    let percent = chart.percent();
    let mut ways: Vec<Vec<Compared>> = Vec::new();
    for table in tables {
        let named = |group: &str| {
            let group = bare(group);
            table.column(|name| {
                let short = name.strip_prefix("số ").unwrap_or(name);
                name == group || short == group || name == format!("số {group}")
            })
        };
        if figures.iter().any(|(_, group, _)| !group.is_empty()) {
            let rows = figures.iter().filter_map(|figure| {
                compared(
                    *figure,
                    percent,
                    table.row(figure.0)?.get(named(figure.1)?)?,
                )
            });
            ways.push(rows.collect());
            // The groups may stand below each other as well.
            let columns = figures.iter().filter_map(|figure| {
                compared(
                    *figure,
                    percent,
                    table.row(figure.1)?.get(named(figure.0)?)?,
                )
            });
            ways.push(columns.collect());
        } else {
            for column in 0..table.head.len() {
                let rows = figures.iter().filter_map(|figure| {
                    compared(*figure, percent, table.row(figure.0)?.get(column)?)
                });
                ways.push(rows.collect());
            }
        }
    }
    // The table with the same figures is the one that the chart was made from.
    let right = |way: &Vec<Compared>| way.iter().filter(|one| one.written.is_none()).count();
    let best = ways.into_iter().max_by_key(right).unwrap_or_default();
    if right(&best) * 2 < best.len() {
        return Vec::new();
    }
    let differing = best.into_iter().filter_map(|one| {
        let group = match one.group {
            "" => String::new(),
            group => format!(", nhóm \"{group}\","),
        };
        Some(format!(
            "\"{}\"{group} là {} trong biểu đồ nhưng bảng ghi {}",
            one.name,
            one.drawn.to_string().replace('.', ","),
            one.written?
        ))
    });
    differing.collect()
}

/// Tasks of a plan whose days are others in the table.
pub(super) fn gantt(plan: &Gantt, tables: &[Table]) -> Vec<String> {
    static DAY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(\d{1,2})/(\d{1,2})(?:/(\d{4}))?\b").unwrap());
    let mut problems = Vec::new();
    for table in tables {
        let begin =
            table.column(|name| name.contains("bắt đầu") || ["từ", "từ ngày"].contains(&name));
        let end = table.column(|name| {
            let words = ["kết thúc", "hoàn thành", "hạn"];
            words.iter().any(|word| name.contains(word)) || ["đến", "đến ngày"].contains(&name)
        });
        for (name, first, last) in plan.dates() {
            let Some(row) = table.row(name) else {
                continue;
            };
            for (column, drawn, what) in [(begin, first, "bắt đầu"), (end, last, "kết thúc")]
            {
                let cell = column.and_then(|column| row.get(column));
                let Some(found) = cell.and_then(|cell| DAY.captures(cell)) else {
                    continue;
                };
                let number = |at: usize| found.get(at).map(|part| part.as_str());
                let day = |at: usize| number(at).and_then(|part| part.parse::<u32>().ok());
                let (Some(date), Some(month)) = (day(1), day(2)) else {
                    continue;
                };
                let written = format!("{date:02}/{month:02}/{}", number(3).unwrap_or(&drawn[6..]));
                if written != drawn {
                    problems.push(format!(
                        "\"{name}\" {what} ngày {drawn} trong Gantt chart nhưng bảng ghi {}",
                        &found[0]
                    ));
                }
            }
        }
    }
    problems
}

/// Whether the name of a column means one of the two things that a grid sorts by.
fn means(column: &str, axis: &str) -> bool {
    const ALIKE: [[&str; 2]; 4] = [
        ["khả năng", "xác suất"],
        ["ảnh hưởng", "tác động"],
        ["công sức", "nỗ lực"],
        ["mức quan tâm", "quan tâm"],
    ];
    let axis = same(axis);
    column.contains(&axis)
        || axis.contains(column) && !column.is_empty()
        || ALIKE.iter().any(|words| {
            let has = |text: &str| words.iter().any(|word| text.contains(word));
            has(column) && has(&axis)
        })
}

/// Which level a cell names, by its number or by its words.
fn level(cell: &str, levels: &[String]) -> Option<usize> {
    let cell = bare(cell);
    let words = |text: &str| -> String {
        let text = same(text);
        let rest =
            text.trim_start_matches(|char: char| char.is_ascii_digit() || ". )-".contains(char));
        rest.into()
    };
    let number = |text: &str| -> String {
        let digits = text.trim_start().chars();
        digits.take_while(char::is_ascii_digit).collect()
    };
    if cell == number(&cell) && !cell.is_empty() {
        return levels.iter().position(|level| number(level) == cell);
    }
    let cell = words(&cell);
    let named = levels.iter().enumerate();
    let named = named.filter(|(_, level)| {
        let level = words(level);
        !level.is_empty() && cell.starts_with(&level)
    });
    named
        .max_by_key(|(_, level)| words(level).chars().count())
        .map(|(at, _)| at)
}

/// Things that stand in another field than their table says, or in none.
pub(super) fn grid(grid: &Grid, tables: &[Table]) -> Vec<String> {
    let Some([up, across]) = grid.axes() else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    // Risks often have a single letter: R-01.
    static ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*([A-Z]{1,6}(?:[-_.]?[A-Z0-9]+)*?[-_.]?\d+)\b").unwrap());
    let id = |text: &str| ID.captures(text).map(|found| found[1].to_string());
    let items = grid.items();
    let known: BTreeSet<String> = items.iter().filter_map(|item| id(item.0)).collect();
    let kinds: BTreeSet<&str> = known.iter().map(|id| kind(id)).collect();
    for table in tables {
        let column = |axis: &str| table.column(|name| means(name, axis));
        let (Some(first), Some(second)) = (column(up.0), column(across.0)) else {
            continue;
        };
        if first == second {
            continue;
        }
        for (name, levels) in &items {
            let row = match id(name) {
                Some(own) => {
                    let mut rows = table.rows.iter();
                    rows.find(|row| {
                        row.first()
                            .is_some_and(|cell| id(cell).as_ref() == Some(&own))
                    })
                    .map(Vec::as_slice)
                }
                None => table.row(name),
            };
            let Some(row) = row else {
                continue;
            };
            for (column, axis, drawn) in [(first, up, levels[0]), (second, across, levels[1])] {
                let written = row.get(column).and_then(|cell| level(cell, axis.1));
                if let Some(written) = written.filter(|written| *written != drawn) {
                    problems.push(format!(
                        "\"{name}\" có {} là \"{}\" trong ma trận nhưng bảng ghi \"{}\"",
                        axis.0.to_lowercase(),
                        axis.1[drawn],
                        axis.1[written]
                    ));
                }
            }
        }
        let ids = table.rows.iter().filter_map(|row| id(row.first()?));
        let lost: Vec<String> = ids
            .filter(|id| kinds.contains(kind(id)) && !known.contains(id))
            .collect();
        if !lost.is_empty() {
            problems.push(format!(
                "{} có trong bảng nhưng không có trong ma trận",
                lost.join(", ")
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use fuku_diagram::Diagram;

    use super::*;

    fn found(kind: &str, picture: &str, rows: &[&str]) -> Vec<String> {
        let (head, rows) = rows.split_first().unwrap();
        let lines: Vec<Line> = rows
            .iter()
            .map(|row| Line {
                text: row.to_string(),
                level: 0,
                item: false,
                table: Some(1),
                head: head.to_string(),
            })
            .collect();
        let tables = tables(&lines);
        match Diagram::parse(kind, picture).unwrap() {
            Diagram::Chart(one) => chart(&one, &tables),
            Diagram::Gantt(one) => gantt(&one, &tables),
            Diagram::Grid(one) => grid(&one, &tables),
            _ => panic!("nothing to compare"),
        }
    }

    #[test]
    fn a_chart_has_the_figures_of_its_table() {
        let table = [
            "Module | Số test case | Pass | Fail",
            "Mượn trả | 1.250 | 1.200 | 50 [1, dòng 3]",
            "Bạn đọc | 80 | 77 | 3",
            "Tổng | 1.330 | 1.277 | 53",
        ];
        let right = "Nhóm: Pass | Fail\nMượn trả: 1200 | 50\nBạn đọc: 77 | 3";
        assert_eq!(found("chart", right, &table), [""; 0]);
        let wrong = "Nhóm: Pass | Fail\nMượn trả: 1200 | 50\nBạn đọc: 77 | 8";
        assert_eq!(
            found("chart", wrong, &table),
            ["\"Bạn đọc\", nhóm \"Fail\", là 8 trong biểu đồ nhưng bảng ghi 3"]
        );
        // The groups of the chart are the rows of the table.
        let turned = "Nhóm: Mượn trả | Bạn đọc\nPass: 1200 | 70\nFail: 50 | 3";
        assert_eq!(found("chart", turned, &table).len(), 1);
        // One series is found by its figures.
        assert_eq!(
            found("chart", "Mượn trả: 50\nBạn đọc: 4\nTổng: 53", &table),
            ["\"Bạn đọc\" là 4 trong biểu đồ nhưng bảng ghi 3"]
        );
        // Shares are not counts, and other things are not compared at all.
        assert_eq!(
            found("chart", "Mượn trả: 96%\nBạn đọc: 98%", &table),
            [""; 0]
        );
        assert_eq!(found("chart", "Mượn trả: 7\nBạn đọc: 9", &table), [""; 0]);
    }

    #[test]
    fn rounded_figures_are_the_same() {
        let table = ["Tháng | Tỷ lệ", "Tháng 1 | 33,33%", "Tháng 2 | 66,67 %"];
        assert_eq!(
            found("chart", "Tháng 1: 33,3%\nTháng 2: 67%", &table),
            [""; 0]
        );
        assert_eq!(
            found("chart", "Tháng 1: 33,3%\nTháng 2: 66%", &table).len(),
            1
        );
    }

    #[test]
    fn a_plan_has_the_days_of_its_table() {
        let table = [
            "Việc | Bắt đầu | Kết thúc | Người làm",
            "Viết BRD | 12/01/2026 | 23/01/2026 | BA",
            "Nghiệm thu | | 17/4 | Thư viện",
        ];
        let plan = |end: &str| format!("Viết BRD: 12/01/2026 - {end}\nNghiệm thu: 17/04");
        assert_eq!(found("gantt", &plan("23/01"), &table), [""; 0]);
        assert_eq!(
            found("gantt", &plan("26/01"), &table),
            ["\"Viết BRD\" kết thúc ngày 26/01/2026 trong Gantt chart nhưng bảng ghi 23/01/2026"]
        );
        let weeks = "Viết BRD: tuần 1 - 2\nNghiệm thu: tuần 9";
        assert_eq!(found("gantt", weeks, &table), [""; 0]);
    }

    #[test]
    fn a_grid_has_the_levels_of_its_table() {
        let table = [
            "Mã | Rủi ro | Xác suất | Mức ảnh hưởng | Cách xử lý",
            "R-01 | Thủ thư chưa quen máy | Cao | Trung bình | Tập huấn",
            "R-02 | Mất điện | Thấp | Cao, mất phiếu đang lập | Máy phát",
            "R-03 | Máy quét giao trễ | Thấp | Thấp | Mượn tạm",
        ];
        let right = "Kiểu: rủi ro\nR-01 Thủ thư chưa quen máy: Cao | Trung bình\nR-02 Mất điện: Thấp | Cao\nR-03: Thấp | Thấp";
        assert_eq!(found("grid", right, &table), [""; 0]);
        let wrong = "Kiểu: rủi ro\nR-01 Chưa quen máy: Trung bình | Trung bình\nR-02: Thấp | Cao";
        assert_eq!(
            found("grid", wrong, &table),
            [
                "\"R-01 Chưa quen máy\" có khả năng xảy ra là \"Trung bình\" trong ma trận nhưng bảng ghi \"Cao\"",
                "R-03 có trong bảng nhưng không có trong ma trận"
            ]
        );
        assert_eq!(found("grid", "Kiểu: SWOT\nCơ hội: A", &table), [""; 0]);
    }

    #[test]
    fn levels_may_have_numbers() {
        let levels = [
            "1. Hiếm".to_string(),
            "2. Có thể".into(),
            "3. Có thể cao".into(),
        ];
        for (cell, expected) in [
            ("2", Some(1)),
            ("Hiếm", Some(0)),
            ("3 - Có thể cao", Some(2)),
            ("Có thể", Some(1)),
            ("9", None),
            ("", None),
        ] {
            assert_eq!(level(cell, &levels), expected, "{cell}");
        }
    }
}
