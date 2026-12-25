//! Charts of figures: what they hold, and how they are written down.

mod draw;

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    lines::{each, same},
};

const MOST_SERIES: usize = 8;
const MOST_ROWS: usize = 40;
/// More are hard to take in at once.
const MANY_COLUMNS: usize = 16;
const MANY_BARS: usize = 20;
const MANY_LINES: usize = 5;
const MANY_PARTS: usize = 6;

const KINDS: &str = "cột, cột chồng, thanh, thanh chồng, đường, tỷ lệ, tròn";
const FORMS: &str = "Khai \"Kiểu: cột\", \"Đơn vị: lỗi\", có nhiều dãy số thì thêm \"Nhóm: Pass | Fail\", rồi mỗi dòng \"Tên: số\" hoặc \"Tên: số | số\"";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    Columns,
    Bars,
    Lines,
    /// One bar that is split into its parts.
    Share,
    Ring,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    name: String,
    values: Vec<Option<f64>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    form: Form,
    /// The series stand on top of each other.
    stacked: bool,
    unit: String,
    /// The names of the series. Empty when there is one.
    groups: Vec<String>,
    rows: Vec<Row>,
    /// Limits that the figures are compared with.
    limits: Vec<(f64, String)>,
    /// The one that matters. The others stand back.
    bright: Option<String>,
}

fn form(text: &str) -> Result<(Form, bool)> {
    Ok(match &same(text)[..] {
        "cột" | "column" | "columns" => (Form::Columns, false),
        "cột chồng" | "stacked column" => (Form::Columns, true),
        "thanh" | "thanh ngang" | "bar" | "bars" => (Form::Bars, false),
        "thanh chồng" | "stacked bar" => (Form::Bars, true),
        "đường" | "line" | "lines" => (Form::Lines, false),
        "tỷ lệ" | "tỉ lệ" | "share" => (Form::Share, false),
        "tròn" | "pie" | "donut" | "doughnut" => (Form::Ring, false),
        _ => {
            return Err(format!(
                "Không có kiểu \"{text}\". Dùng một trong: {KINDS}."
            ));
        }
    })
}

/// A figure, and whether it is a percentage. None where there is none.
fn figure(text: &str, unit: &str) -> Result<(Option<f64>, bool)> {
    static FIGURE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([+\-−–]?)\s*(\d[\d.,  ]*)(.*)$").unwrap());
    let text = text.trim();
    if text.is_empty() || ["-", "–", "—", "n/a"].contains(&&same(text)[..]) {
        return Ok((None, false));
    }
    let wrong =
        || format!("\"{text}\" không phải là một con số. Chỉ ghi số, đơn vị để ở dòng \"Đơn vị:\"");
    let found = FIGURE.captures(text).ok_or_else(wrong)?;
    let (digits, rest) = (found[2].trim_end(), found[3].trim());
    let digits = digits.trim_end_matches(['.', ',']);
    let percent = rest == "%";
    if !(rest.is_empty() || percent || same(rest) == same(unit)) {
        return Err(wrong());
    }
    let digits: String = digits
        .chars()
        .filter(|char| !char.is_whitespace())
        .collect();
    let marks: Vec<(usize, char)> = digits
        .char_indices()
        .filter(|(_, char)| ".,".contains(*char))
        .collect();
    let plain = |digits: &str| digits.replace(['.', ','], "");
    let threes = |digits: &str| {
        let mut parts = digits.split(['.', ',']);
        let first = parts.next().unwrap_or_default().len();
        (1..=3).contains(&first) && parts.all(|part| part.len() == 3)
    };
    let written = match marks[..] {
        [] => digits,
        [(at, _)] => {
            // 1.250 may be a thousand or a little more than one.
            if threes(&digits) && !digits.starts_with('0') {
                let (thousand, small) = (plain(&digits), digits.replace('.', ","));
                return Err(format!(
                    "\"{text}\" có thể hiểu là {thousand} hoặc {small}. Viết liền {thousand}, hoặc bỏ số 0 cuối của phần lẻ"
                ));
            }
            format!("{}.{}", &digits[..at], &digits[at + 1..])
        }
        [.., (at, last)] => {
            let others = marks[..marks.len() - 1].iter();
            if others.clone().all(|(_, mark)| *mark == last) {
                if !threes(&digits) {
                    return Err(wrong());
                }
                plain(&digits)
            } else if others.clone().any(|(_, mark)| *mark == last) || !threes(&digits[..at]) {
                return Err(wrong());
            } else {
                format!("{}.{}", plain(&digits[..at]), &digits[at + 1..])
            }
        }
    };
    let value: f64 = written.parse().map_err(|_| wrong())?;
    let value = if found[1].is_empty() || &found[1] == "+" {
        value
    } else {
        -value
    };
    Ok((Some(value), percent))
}

/// As figures are written in Vietnamese: 1.250,5.
fn show(value: f64) -> String {
    let places = if value.abs() < 1.0 { 3 } else { 2 };
    let text = format!("{:.places$}", value.abs());
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let mut shown = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            shown.push('.');
        }
        shown.push(digit);
    }
    let part = part.trim_end_matches('0');
    if !part.is_empty() {
        shown.push(',');
        shown.push_str(part);
    }
    if value < 0.0 && shown != "0" {
        shown.insert(0, '-');
    }
    shown
}

impl Chart {
    pub fn parse(text: &str) -> Result<Self> {
        let mut asked = None;
        let mut found = Self {
            form: Form::Columns,
            stacked: false,
            unit: String::new(),
            groups: Vec::new(),
            rows: Vec::new(),
            limits: Vec::new(),
            bright: None,
        };
        let names = |text: &str| -> Vec<String> {
            let names = text.split('|').map(|name| name.trim().to_string());
            names.filter(|name| !name.is_empty()).collect()
        };
        each(text, |line| {
            let missing = || format!("\"{line}\" thiếu dấu hai chấm. {FORMS}.");
            let (key, value) = line.split_once(':').ok_or_else(missing)?;
            let value = value.trim();
            match &same(key)[..] {
                "kiểu" => asked = Some(form(value)?),
                "đơn vị" => found.unit = value.into(),
                "nhóm" => {
                    found.groups = names(value);
                    if found.groups.len() > MOST_SERIES {
                        return Err(format!(
                            "Có {} nhóm, nhiều hơn {MOST_SERIES} thì không phân biệt được. Gộp các nhóm nhỏ thành \"Khác\".",
                            found.groups.len()
                        ));
                    }
                }
                "nổi bật" => found.bright = Some(value.into()),
                "mốc" => {
                    let parts = names(value);
                    let mut limit = None;
                    let mut name = String::new();
                    for part in &parts {
                        match figure(part, &found.unit) {
                            Ok((Some(value), _)) if limit.is_none() => limit = Some(value),
                            _ => name.clone_from(part),
                        }
                    }
                    let limit = limit.ok_or("Viết mốc theo dạng \"Mốc: 90 | Mục tiêu\".")?;
                    found.limits.push((limit, name));
                }
                _ => {
                    // The name of a row may be a time of the day.
                    let (name, values) = line.rsplit_once(':').ok_or_else(missing)?;
                    let mut row = Row {
                        name: name.trim().replace("**", ""),
                        values: Vec::new(),
                    };
                    for value in values.split('|') {
                        let (value, percent) = figure(value, &found.unit)?;
                        if percent && found.unit.is_empty() {
                            found.unit = "%".into();
                        }
                        row.values.push(value);
                    }
                    let (count, groups) = (row.values.len(), found.groups.len());
                    if count > 1 && groups == 0 {
                        return Err(format!(
                            "\"{}\" có {count} con số, cần dòng \"Nhóm: tên | tên\" ở trên để biết mỗi số là gì.",
                            row.name
                        ));
                    }
                    if count != groups.max(1) {
                        return Err(format!(
                            "\"{}\" có {count} con số nhưng có {groups} nhóm. Chỗ không có số thì ghi dấu -.",
                            row.name
                        ));
                    }
                    found.rows.push(row);
                }
            }
            Ok(())
        })?;
        found.checked(asked)
    }

    /// Settles the form, and refuses what cannot be drawn.
    fn checked(mut self, asked: Option<(Form, bool)>) -> Result<Self> {
        if self.values().next().is_none() {
            return Err(format!("Biểu đồ chưa có số liệu nào. {FORMS}."));
        }
        if self.rows.len() > MOST_ROWS {
            return Err(format!(
                "Biểu đồ có {} dòng, quá nhiều để đọc được. Chỉ lấy những dòng đáng nói, phần còn lại để trong bảng.",
                self.rows.len()
            ));
        }
        let own = if self.columns_fit() {
            Form::Columns
        } else {
            Form::Bars
        };
        (self.form, self.stacked) = asked.unwrap_or((own, false));
        self.stacked &= self.groups.len() > 1;
        let parts = matches!(self.form, Form::Share | Form::Ring);
        if self.form == Form::Lines && self.rows.len() < 2 {
            return Err(
                "Kiểu đường cho thấy số liệu thay đổi thế nào nên cần ít nhất hai thời điểm."
                    .into(),
            );
        }
        if parts && self.groups.len() > 1 {
            return Err(
                "Kiểu tỷ lệ và tròn chỉ chia một tổng, không có nhiều nhóm. Dùng \"thanh chồng\"."
                    .into(),
            );
        }
        if parts && self.rows.len() > MOST_SERIES {
            return Err(format!(
                "Có {} phần, nhiều hơn {MOST_SERIES} thì không phân biệt được. Gộp phần nhỏ thành \"Khác\", hoặc dùng \"Kiểu: thanh\".",
                self.rows.len()
            ));
        }
        if (parts || self.stacked) && self.values().any(|value| value < 0.0) {
            return Err(
                "Có số âm thì không cộng dồn được. Dùng \"Kiểu: cột\" hoặc \"thanh\".".into(),
            );
        }
        if parts && self.values().sum::<f64>() <= 0.0 {
            return Err("Mọi phần đều bằng 0, không có gì để chia.".into());
        }
        Ok(self)
    }

    fn values(&self) -> impl Iterator<Item = f64> {
        let values = self.rows.iter().flat_map(|row| row.values.iter());
        values.filter_map(|value| *value)
    }

    pub fn percent(&self) -> bool {
        self.unit == "%"
    }

    /// Every figure, behind the name of its row and that of its series. That one is empty when there is only one.
    pub fn figures(&self) -> impl Iterator<Item = (&str, &str, f64)> {
        self.rows.iter().flat_map(|row| {
            let values = row.values.iter().enumerate();
            values.filter_map(|(at, value)| {
                let group = self.groups.get(at).map_or("", |group| group);
                Some((&row.name[..], group, (*value)?))
            })
        })
    }

    /// A figure of this chart with what belongs right behind it.
    fn told(&self, value: f64) -> String {
        show(value) + if self.percent() { "%" } else { "" }
    }

    /// Whether the rows are weeks, months or the like, which nobody needs to read one by one.
    fn periods(&self) -> bool {
        let rest = |name: &str| -> String {
            let name = same(name);
            name.chars().filter(|char| !char.is_ascii_digit()).collect()
        };
        let first = rest(&self.rows[0].name);
        self.rows.len() > 1
            && self.rows.iter().all(|row| {
                row.name.chars().any(|char| char.is_ascii_digit()) && rest(&row.name) == first
            })
    }

    fn highest(&self, at: usize) -> f64 {
        let values = self.rows.iter().filter_map(|row| row.values[at]);
        values.map(f64::abs).fold(0.0, f64::max)
    }
}

impl Drawn for Chart {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let rows = self.rows.len();
        let parts = matches!(self.form, Form::Share | Form::Ring);
        if self.values().count() == 1 {
            problems.push(
                "Biểu đồ chỉ có một con số. Viết thành câu, hoặc so với kỳ trước hay mục tiêu"
                    .into(),
            );
        }
        for (index, row) in self.rows.iter().enumerate() {
            let known = &self.rows[..index];
            if known.iter().any(|one| same(&one.name) == same(&row.name)) {
                problems.push(format!("Biểu đồ có hai dòng \"{}\"", row.name));
            }
        }
        if let Some(bright) = &self.bright {
            let row = self.rows.iter().any(|row| same(&row.name) == same(bright));
            let group = self.groups.iter().any(|name| same(name) == same(bright));
            if !row && !group {
                problems.push(format!(
                    "Biểu đồ có dòng \"Nổi bật: {bright}\" nhưng không có dòng hay nhóm nào tên như vậy"
                ));
            } else if !group && !self.groups.is_empty() {
                problems.push(format!(
                    "Biểu đồ có nhiều nhóm thì làm nổi được cả nhóm, không làm nổi được riêng dòng \"{bright}\""
                ));
            } else if self.groups.is_empty() && self.form == Form::Lines {
                problems.push("Biểu đồ chỉ có một đường nên \"Nổi bật\" không có tác dụng".into());
            }
        }
        if self.form == Form::Columns && !self.columns_fit() {
            problems.push(
                "Tên quá dài hoặc quá nhiều để đứng dưới cột nên Fuku vẽ thành thanh ngang. Rút ngắn tên, hoặc ghi \"Kiểu: thanh\""
                    .into(),
            );
        }
        let many = match self.form {
            Form::Bars => rows > MANY_BARS,
            Form::Columns => rows > MANY_COLUMNS && !self.periods(),
            _ => false,
        };
        if many {
            problems.push(format!(
                "Biểu đồ có {rows} dòng, khó đọc. Chỉ lấy những dòng đáng nói, phần còn lại để trong bảng"
            ));
        }
        if self.form == Form::Lines && self.groups.len() > MANY_LINES {
            problems.push(format!(
                "Biểu đồ có {} đường, khó theo dõi. Tách thành nhiều biểu đồ, hoặc ghi \"Nổi bật: tên nhóm\" cho đường đáng nói",
                self.groups.len()
            ));
        }
        if parts && rows > MANY_PARTS {
            problems.push(format!(
                "Chia thành {rows} phần, khó so sánh. Gộp phần nhỏ thành \"Khác\", hoặc dùng \"Kiểu: thanh\""
            ));
        }
        let sum: f64 = self.values().sum();
        if parts && self.percent() && (sum - 100.0).abs() > 1.0 {
            problems.push(format!(
                "Các phần của biểu đồ cộng lại là {}%, không phải 100%",
                show(sum)
            ));
        }
        if !self.stacked && self.groups.len() > 1 {
            let highest = (0..self.groups.len()).map(|at| (self.highest(at), &self.groups[at]));
            let mut highest: Vec<_> = highest.filter(|(value, _)| *value > 0.0).collect();
            highest.sort_by(|one, other| one.0.total_cmp(&other.0));
            if let [(low, small), .., (high, large)] = highest[..]
                && high / low > 40.0
            {
                problems.push(format!(
                    "\"{small}\" nhỏ hơn \"{large}\" quá nhiều nên gần như không thấy trên hình. Tách thành hai biểu đồ"
                ));
            }
        }
        problems
    }

    fn describe(&self) -> String {
        let form = match (self.form, self.stacked) {
            (Form::Columns, false) => "Biểu đồ cột",
            (Form::Columns, true) => "Biểu đồ cột chồng",
            (Form::Bars, false) => "Biểu đồ thanh",
            (Form::Bars, true) => "Biểu đồ thanh chồng",
            (Form::Lines, _) => "Biểu đồ đường",
            (Form::Share, _) => "Biểu đồ tỷ lệ",
            (Form::Ring, _) => "Biểu đồ tròn",
        };
        let unit = if self.unit.is_empty() || self.percent() {
            String::new()
        } else {
            format!(", đơn vị {}", self.unit)
        };
        let rows = self.rows.iter().map(|row| {
            let values = row.values.iter().enumerate().filter_map(|(at, value)| {
                let told = self.told((*value)?);
                Some(match self.groups.get(at) {
                    Some(group) => format!("{group} {told}"),
                    None => told,
                })
            });
            format!("{}: {}", row.name, values.collect::<Vec<_>>().join(", "))
        });
        let limits = self.limits.iter().map(|(value, name)| {
            let name = if name.is_empty() { "Mốc" } else { name };
            format!("{name}: {}", self.told(*value))
        });
        let rows: Vec<_> = rows.chain(limits).collect();
        format!("{form}{unit}. {}", rows.join("; "))
    }

    fn draw(&self) -> Picture {
        self.picture()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_read_as_people_write_them() {
        let read = |text: &str| figure(text, "lỗi").map(|found| found.0);
        for (text, expected) in [
            ("12", 12.0),
            ("12,5", 12.5),
            ("12.5", 12.5),
            ("-3", -3.0),
            ("−3,25", -3.25),
            ("85%", 85.0),
            ("85 %", 85.0),
            ("7 lỗi", 7.0),
            ("1.250.000", 1_250_000.0),
            ("1,250,000", 1_250_000.0),
            ("1.250,5", 1250.5),
            ("1,250.5", 1250.5),
            ("12 500", 12500.0),
            ("0.125", 0.125),
        ] {
            assert_eq!(read(text), Ok(Some(expected)), "{text}");
        }
        for text in ["", "-", "N/A"] {
            assert_eq!(read(text), Ok(None), "{text}");
        }
        for (text, expected) in [
            ("1.250", "có thể hiểu là 1250 hoặc 1,250"),
            ("1,250", "có thể hiểu là 1250 hoặc 1,250"),
            ("khoảng 5", "không phải là một con số"),
            ("5 người", "không phải là một con số"),
            ("1.25.0", "không phải là một con số"),
        ] {
            let problem = read(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        for (value, expected) in [
            (1250.0, "1.250"),
            (1_234_567.891, "1.234.567,89"),
            (0.125, "0,125"),
            (-3.5, "-3,5"),
            (-0.0001, "0"),
            (100.0, "100"),
        ] {
            assert_eq!(show(value), expected);
        }
    }

    #[test]
    fn charts_say_what_they_show() {
        let chart = Chart::parse("Kiểu: thanh chồng\nĐơn vị: test case\nNhóm: Pass | Fail\n- Mượn trả: 24 | 3\n- Bạn đọc: 18 | -\nMốc: 30 | Kế hoạch").unwrap();
        assert_eq!(
            chart.describe(),
            "Biểu đồ thanh chồng, đơn vị test case. Mượn trả: Pass 24, Fail 3; Bạn đọc: Pass 18; Kế hoạch: 30"
        );
        assert_eq!(chart.problems(), [""; 0]);
        // Without a kind, short names stand below columns and long ones beside bars.
        let form = |text: &str| Chart::parse(text).unwrap().form;
        assert_eq!(form("Web: 3\nApp: 5%"), Form::Columns);
        let long = [
            "Quản lý bạn đọc",
            "Mượn trả",
            "Kho sách",
            "Báo cáo",
            "Phân quyền",
            "Thông báo",
            "Tìm kiếm",
            "Đồng bộ",
            "Sao lưu",
            "Cấu hình",
        ];
        let long: Vec<_> = long
            .iter()
            .map(|name| format!("Chức năng {name}: 5"))
            .collect();
        assert_eq!(form(&long.join("\n")), Form::Bars);
        let times = Chart::parse("08:00: 12\n09:30: 7").unwrap();
        assert_eq!(times.rows[1].name, "09:30");
        assert!(times.periods());
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có số liệu nào"),
            ("Kiểu: cột", "chưa có số liệu nào"),
            ("Kiểu: bong bóng\nA: 1", "Không có kiểu \"bong bóng\""),
            ("A: 1 | 2", "cần dòng \"Nhóm:"),
            ("Nhóm: X | Y\nA: 1", "có 1 con số nhưng có 2 nhóm"),
            ("Kiểu: tròn\nNhóm: X | Y\nA: 1 | 2", "không có nhiều nhóm"),
            ("Kiểu: tròn\nA: 1\nB: -2", "Có số âm"),
            ("Kiểu: tỷ lệ\nA: 0\nB: 0", "Mọi phần đều bằng 0"),
            ("Kiểu: đường\nTuần 1: 5", "ít nhất hai"),
            ("Mốc: cao\nA: 1", "Mốc: 90 | Mục tiêu"),
        ] {
            let problem = Chart::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        for (text, expected) in [
            ("A: 1", "chỉ có một con số"),
            ("A: 1\nB: 2\na: 3", "hai dòng \"a\""),
            ("A: 1\nB: 2\nNổi bật: C", "Nổi bật: C"),
            (
                "Nhóm: X | Y\nA: 1 | 2\nB: 2 | 3\nNổi bật: A",
                "riêng dòng \"A\"",
            ),
            ("Kiểu: đường\nA: 1\nB: 2\nNổi bật: A", "không có tác dụng"),
            ("Kiểu: tròn\nĐơn vị: %\nA: 40\nB: 50", "cộng lại là 90%"),
            (
                "Nhóm: Doanh thu | Khách\nT1: 900 | 2\nT2: 800 | 3",
                "\"Khách\" nhỏ hơn",
            ),
        ] {
            let problems = Chart::parse(text).unwrap().problems().join("\n");
            assert!(problems.contains(expected), "{text}: {problems}");
        }
    }

    #[test]
    fn every_kind_can_be_drawn_with_few_and_with_many_figures() {
        for kind in KINDS.split(", ") {
            let parts = matches!(kind, "tỷ lệ" | "tròn");
            for count in [2, 5, 8, 40] {
                if parts && count > 8 {
                    continue;
                }
                let rows = (0..count).map(|index| format!("Tuần {index}: {}", index * 7 % 11));
                let rows: Vec<_> = rows.collect();
                let chart = Chart::parse(&format!("Kiểu: {kind}\n{}", rows.join("\n"))).unwrap();
                let picture = chart.draw();
                assert!(!picture.svg.contains("NaN"), "{kind} {count}");
                assert!((100.0..=700.0).contains(&picture.width), "{kind} {count}");
                assert_eq!(picture, chart.draw());
            }
        }
    }
}
