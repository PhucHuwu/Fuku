//! Plans: which work is done when.

mod draw;

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result, days,
    lines::{each, same},
};

const MOST: usize = 60;
/// More are hard to take in at once.
const MANY: usize = 30;

const FORMS: &str = "Mỗi việc một dòng \"Tên việc: 05/01/2026 - 16/01/2026\", mốc chỉ có một ngày \"Nghiệm thu: 27/02/2026\", chưa có ngày thì \"Tên việc: tuần 1 - tuần 3\". Dòng không có ngày là tên giai đoạn";

#[derive(Clone, Debug, PartialEq)]
struct Task {
    name: String,
    /// The day or week it starts in, and the first one after it.
    from: i32,
    to: i32,
    /// Something is reached, which takes no time.
    moment: bool,
    /// In percent.
    done: Option<u32>,
    who: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Phase(String),
    Task(Task),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gantt {
    rows: Vec<Row>,
    /// What is counted when there are no dates yet, such as weeks.
    unit: Option<String>,
    /// The day of the report.
    today: Option<i32>,
}

/// Reads dates, some of which leave out their year.
#[derive(Default)]
struct Calendar {
    year: Option<i32>,
    /// The day before this one in the text.
    last: Option<i32>,
}

impl Calendar {
    /// The first and the last day that a text stands for.
    fn read(&mut self, text: &str) -> Result<(i32, i32)> {
        static DAY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(\d{1,2})[/.](\d{1,2})(?:[/.](\d{4}))?$").unwrap());
        static ISO: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(\d{4})-(\d{1,2})-(\d{1,2})$").unwrap());
        static MONTH: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(?i:tháng\s*)?(\d{1,2})[/.](\d{4})$").unwrap());
        let number = |text: &str| text.parse::<u32>().unwrap_or_default();
        let wrong = || format!("\"{text}\" không phải là một ngày có thật. Viết dạng 05/01/2026.");
        if let Some(found) = MONTH.captures(text) {
            let (month, year) = (number(&found[1]), number(&found[2]) as i32);
            let first = days::day(year, month, 1).ok_or_else(wrong)?;
            let (next, after) = days::after(year, month);
            self.year = Some(year);
            self.last = Some(first);
            return Ok((first, days::first(next, after) - 1));
        }
        let (year, month, day) = if let Some(found) = ISO.captures(text) {
            (
                Some(number(&found[1]) as i32),
                number(&found[2]),
                number(&found[3]),
            )
        } else {
            let found = DAY.captures(text).ok_or_else(wrong)?;
            let year = found.get(3).map(|year| number(year.as_str()) as i32);
            (year, number(&found[2]), number(&found[1]))
        };
        let own = year.is_some();
        let year = year.or(self.year).ok_or_else(|| {
            format!("\"{text}\" thiếu năm. Viết đủ 05/01/2026, hoặc thêm dòng \"Năm: 2026\" ở đầu.")
        })?;
        let mut found = days::day(year, month, day).ok_or_else(wrong)?;
        // January after December belongs to the next year.
        if !own
            && self.last.is_some_and(|last| found < last - 180)
            && let Some(next) = days::day(year + 1, month, day)
        {
            found = next;
        }
        self.year = Some(days::date(found).0);
        self.last = Some(found);
        Ok((found, found))
    }
}

/// When something is done: from, the first after it, whether it is a moment, and what is counted if not days.
type When = (i32, i32, bool, Option<String>);

/// None when the text names no time at all.
fn when(text: &str, calendar: &mut Calendar) -> Result<Option<When>> {
    static COUNTED: LazyLock<Regex> = LazyLock::new(|| {
        let unit = "ngày|tuần|tháng|quý|sprint";
        Regex::new(&format!(
            r"^(?i)({unit})\s*(\d{{1,3}})(?:\s*(?:-|–|—|->|→|đến|tới)\s*(?:(?:{unit})\s*)?(\d{{1,3}}))?$"
        ))
        .unwrap()
    });
    static SPAN: LazyLock<Regex> = LazyLock::new(|| {
        let day = r"(?:\d{4}-\d{1,2}-\d{1,2}|(?i:tháng\s*)?\d{1,2}[/.]\d{1,4}(?:[/.]\d{4})?)";
        Regex::new(&format!(
            r"^(?i:từ\s+)?({day})(?:\s*(?:-|–|—|->|→|(?i:đến|tới))\s*({day}))?$"
        ))
        .unwrap()
    });
    let text = text.trim();
    let late = || format!("\"{text}\" kết thúc trước khi bắt đầu.");
    if let Some(found) = COUNTED.captures(text) {
        let number = |at: usize| {
            found
                .get(at)
                .and_then(|found| found.as_str().parse::<i32>().ok())
        };
        let first = number(2).filter(|first| *first > 0);
        let first = first.ok_or_else(|| format!("\"{text}\" phải đếm từ 1."))?;
        let last = number(3).unwrap_or(first);
        if last < first {
            return Err(late());
        }
        let unit = Some(same(&found[1]));
        let moment = found.get(3).is_none();
        return Ok(Some((
            if moment { last } else { first - 1 },
            last,
            moment,
            unit,
        )));
    }
    let Some(found) = SPAN.captures(text) else {
        return Ok(None);
    };
    let (first, end) = calendar.read(&found[1])?;
    let Some(last) = found.get(2) else {
        // A whole month is no moment.
        return Ok(Some((first, end + 1, first == end, None)));
    };
    let (_, end) = calendar.read(last.as_str())?;
    if end < first {
        return Err(late());
    }
    Ok(Some((first, end + 1, false, None)))
}

impl Gantt {
    pub fn parse(text: &str) -> Result<Self> {
        let mut found = Self {
            rows: Vec::new(),
            unit: None,
            today: None,
        };
        let mut calendar = Calendar::default();
        let mut dated = false;
        each(text, |line| {
            let line = line.replace("**", "");
            let Some((name, rest)) = line.rsplit_once(':') else {
                found.rows.push(Row::Phase(line));
                return Ok(());
            };
            let (name, rest) = (name.trim(), rest.trim());
            match &same(name)[..] {
                "năm" => {
                    let year = rest
                        .parse()
                        .ok()
                        .filter(|year| days::day(*year, 1, 1).is_some());
                    calendar.year = Some(year.ok_or("Viết năm bằng số, ví dụ \"Năm: 2026\".")?);
                    return Ok(());
                }
                "ngày báo cáo" | "hôm nay" => {
                    // It says nothing about the years of the others.
                    let mut own = Calendar {
                        year: calendar.year,
                        last: None,
                    };
                    found.today = Some(own.read(rest)?.0);
                    return Ok(());
                }
                _ => {}
            }
            if rest.is_empty() {
                found.rows.push(Row::Phase(name.into()));
                return Ok(());
            }
            let mut parts = rest.split('|').map(str::trim);
            let first = parts.next().unwrap_or_default();
            let wrong = || format!("\"{first}\" không phải là thời gian. {FORMS}.");
            let (from, to, moment, unit) = when(first, &mut calendar)?.ok_or_else(wrong)?;
            let known = !found.tasks().next().is_none();
            if known && (unit.is_some() == dated || unit != found.unit) {
                return Err(
                    "Cả biểu đồ phải dùng một cách ghi thời gian: hoặc ngày tháng, hoặc cùng đếm tuần, tháng."
                        .into(),
                );
            }
            dated = unit.is_none();
            found.unit = unit;
            let mut task = Task {
                name: name.into(),
                from,
                to,
                moment,
                done: None,
                who: String::new(),
            };
            for part in parts.filter(|part| !part.is_empty()) {
                let number = part.strip_suffix('%').map(str::trim);
                match (number.map(str::parse::<u32>), &same(part)[..]) {
                    (Some(Ok(share)), _) if share <= 100 => task.done = Some(share),
                    (Some(_), _) => return Err(format!("\"{part}\" phải từ 0% đến 100%.")),
                    (None, "xong" | "đã xong" | "hoàn thành" | "done") => task.done = Some(100),
                    (None, "chưa làm" | "chưa bắt đầu") => task.done = Some(0),
                    _ => task.who = part.into(),
                }
            }
            found.rows.push(Row::Task(task));
            Ok(())
        })?;
        let count = found.tasks().count();
        if count == 0 {
            return Err(format!("Gantt chart chưa có việc nào. {FORMS}."));
        }
        if count > MOST {
            return Err(format!(
                "Gantt chart có {count} việc, quá nhiều để đọc được trên một trang. Vẽ theo giai đoạn, hoặc mỗi giai đoạn một hình."
            ));
        }
        if found.unit.is_some() {
            found.today = None;
        }
        Ok(found)
    }

    fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.rows.iter().filter_map(|row| match row {
            Row::Task(task) => Some(task),
            Row::Phase(_) => None,
        })
    }

    /// Each task with its first and its last day, unless only weeks or the like are counted.
    pub fn dates(&self) -> impl Iterator<Item = (&str, String, String)> {
        let tasks = self.tasks().filter(|_| self.unit.is_none());
        tasks.map(|task| (&task.name[..], long(task.from), long(task.to - 1)))
    }

    /// The rows by phase: its name, if it has one, and its tasks.
    fn phases(&self) -> Vec<(Option<&str>, Vec<&Task>)> {
        let mut phases: Vec<(Option<&str>, Vec<&Task>)> = Vec::new();
        for row in &self.rows {
            match row {
                Row::Phase(name) => phases.push((Some(name), Vec::new())),
                Row::Task(task) => match phases.last_mut() {
                    Some(phase) => phase.1.push(task),
                    None => phases.push((None, vec![task])),
                },
            }
        }
        phases
    }

    /// Should be done by the day of the report, and is not.
    fn late(&self, task: &Task) -> bool {
        self.today
            .is_some_and(|today| task.to <= today && task.done.is_some_and(|done| done < 100))
    }

    /// The time of a task in words.
    fn told(&self, task: &Task) -> String {
        let last = task.to - 1;
        match &self.unit {
            Some(unit) if task.moment => format!("{unit} {}", task.to),
            Some(unit) if task.from == last => format!("{unit} {}", task.to),
            Some(unit) => format!("{unit} {}–{}", task.from + 1, task.to),
            None if task.from == last => short(task.from),
            None => format!("{}–{}", short(task.from), short(last)),
        }
    }

    /// With the year where a plan covers more than one.
    fn told_in_full(&self, task: &Task) -> String {
        let first = self.tasks().map(|task| days::date(task.from).0).min();
        let one = first == self.tasks().map(|task| days::date(task.to - 1).0).max();
        if self.unit.is_some() || one {
            return self.told(task);
        }
        let last = task.to - 1;
        if task.from == last {
            long(last)
        } else {
            format!("{}–{}", long(task.from), long(last))
        }
    }
}

/// A day without its year.
fn short(day: i32) -> String {
    let (_, month, day) = days::date(day);
    format!("{day:02}/{month:02}")
}

fn long(day: i32) -> String {
    format!("{}/{}", short(day), days::date(day).0)
}

impl Drawn for Gantt {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let tasks: Vec<&Task> = self.tasks().collect();
        if tasks.len() == 1 {
            problems.push("Gantt chart chỉ có một việc".into());
        }
        if tasks.len() > MANY {
            problems.push(format!(
                "Gantt chart có {} việc, khó đọc. Gộp việc nhỏ, chi tiết để trong bảng",
                tasks.len()
            ));
        }
        for (name, inside) in self.phases() {
            if let (Some(name), true) = (name, inside.is_empty()) {
                problems.push(format!(
                    "Giai đoạn \"{name}\" của Gantt chart chưa có việc nào"
                ));
            }
        }
        if self.unit.is_none() {
            let sundays = tasks.iter().filter(|task| {
                days::weekday(task.from) == 6 || days::weekday(task.to - 1) == 6 && !task.moment
            });
            let sundays: Vec<_> = sundays.map(|task| format!("\"{}\"", task.name)).collect();
            if !sundays.is_empty() && sundays.len() * 2 < tasks.len().max(3) {
                problems.push(format!(
                    "{} bắt đầu hoặc kết thúc vào Chủ nhật. Kiểm tra lại ngày",
                    sundays.join(", ")
                ));
            }
        }
        for task in tasks {
            if self.today.is_some_and(|today| task.from > today) && task.done == Some(100) {
                problems.push(format!(
                    "\"{}\" ghi là xong nhưng còn chưa tới ngày bắt đầu",
                    task.name
                ));
            }
        }
        problems
    }

    fn describe(&self) -> String {
        let phases = self.phases().into_iter().map(|(name, tasks)| {
            let tasks = tasks.into_iter().map(|task| {
                let mut told = format!("{} {}", task.name, self.told_in_full(task));
                let state = match task.done {
                    _ if self.late(task) => format!("{}%, trễ", task.done.unwrap_or_default()),
                    Some(100) => "xong".into(),
                    Some(done) => format!("{done}%"),
                    None => String::new(),
                };
                let more = [state, task.who.clone()].into_iter();
                let more: Vec<_> = more.filter(|text| !text.is_empty()).collect();
                if !more.is_empty() {
                    told += &format!(" ({})", more.join(", "));
                }
                told
            });
            let tasks = tasks.collect::<Vec<_>>().join(", ");
            match name {
                Some(name) => format!("{name}: {tasks}"),
                None => tasks,
            }
        });
        let phases: Vec<_> = phases.collect();
        let first = self.tasks().map(|task| task.from).min().unwrap_or_default();
        let last = self.tasks().map(|task| task.to).max().unwrap_or_default();
        let span = match &self.unit {
            Some(unit) => format!("{last} {unit}"),
            None => format!("từ {} đến {}", long(first), long((last - 1).max(first))),
        };
        let today = self
            .today
            .map(|day| format!(", tính tới ngày {}", long(day)));
        format!(
            "Gantt chart {span}{}. {}",
            today.unwrap_or_default(),
            phases.join(". ")
        )
    }

    fn draw(&self) -> Picture {
        self.picture()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(text: &str) -> Vec<String> {
        let plan = Gantt::parse(text).unwrap();
        plan.tasks().map(|task| plan.told_in_full(task)).collect()
    }

    #[test]
    fn times_are_read_as_people_write_them() {
        assert_eq!(
            times(
                "A: 05/01/2026 - 09/01\nB: 12/1 – 23/1\nC: 23/01\nD: 2026-02-02 - 2026-02-13\nE: 16/02 đến 20/02"
            ),
            [
                "05/01–09/01",
                "12/01–23/01",
                "23/01",
                "02/02–13/02",
                "16/02–20/02"
            ]
        );
        // The year goes on when a plan goes over its end.
        assert_eq!(
            times("Năm: 2026\nA: 01/12 - 20/12\nB: 21/12 - 15/01\nC: tháng 2/2027 - 3/2027"),
            [
                "01/12/2026–20/12/2026",
                "21/12/2026–15/01/2027",
                "01/02/2027–31/03/2027"
            ]
        );
        assert_eq!(
            times("A: tuần 1 - tuần 3\nB: Tuần 3 - 4\nC: tuần 4"),
            ["tuần 1–3", "tuần 3–4", "tuần 4"]
        );
    }

    #[test]
    fn a_plan_says_what_is_done_and_what_is_late() {
        let plan = Gantt::parse("Khảo sát\n- Phỏng vấn: 05/01/2026 - 09/01 | 100% | BA\n- Viết BRD: 12/01 - 16/01 | 60%\nPhát triển:\n- Lập trình: 19/01 - 30/01\n- Nghiệm thu: 30/01\nNgày báo cáo: 19/01/2026").unwrap();
        assert_eq!(plan.problems(), [""; 0]);
        assert_eq!(
            plan.describe(),
            "Gantt chart từ 05/01/2026 đến 30/01/2026, tính tới ngày 19/01/2026. Khảo sát: Phỏng vấn 05/01–09/01 (xong, BA), Viết BRD 12/01–16/01 (60%, trễ). Phát triển: Lập trình 19/01–30/01, Nghiệm thu 30/01"
        );
        assert_eq!(plan.draw(), plan.draw());
    }

    #[test]
    fn plans_of_any_length_can_be_drawn() {
        for (from, to) in [
            ("05/01/2026", "05/01/2026"),
            ("05/01/2026", "20/01/2026"),
            ("05/01/2026", "30/06/2026"),
            ("05/01/2026", "30/06/2027"),
            ("05/01/2026", "30/06/2031"),
            ("05/01/2000", "30/06/2040"),
        ] {
            let text = format!(
                "Một việc có tên rất dài để phải xuống dòng: {from} - {to} | 50% | Nhóm\nMốc: {to}\nNgày báo cáo: {from}"
            );
            let picture = Gantt::parse(&text).unwrap().draw();
            assert!(!picture.svg.contains("NaN"), "{to}");
            assert!(picture.width < 700.0 && picture.svg.len() < 300_000, "{to}");
        }
        let weeks = "A: tuần 1 - tuần 120\nB: tuần 120";
        assert!(Gantt::parse(weeks).unwrap().draw().width < 700.0);
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có việc nào"),
            ("Khảo sát", "chưa có việc nào"),
            ("A: 05/01 - 09/01", "\"05/01\" thiếu năm"),
            ("A: 31/02/2026", "không phải là một ngày có thật"),
            ("A: 09/01/2026 - 05/01/2026", "kết thúc trước khi bắt đầu"),
            ("A: tuần 4 - 2", "kết thúc trước khi bắt đầu"),
            ("A: tuần 0 - 2", "phải đếm từ 1"),
            ("A: sớm nhất có thể", "không phải là thời gian"),
            ("A: tuần 1\nB: 05/01/2026", "một cách ghi thời gian"),
            ("A: tuần 1\nB: tháng 2", "một cách ghi thời gian"),
            ("A: 05/01/2026 | 120%", "từ 0% đến 100%"),
        ] {
            let problem = Gantt::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        for (text, expected) in [
            ("A: tuần 1 - 2", "chỉ có một việc"),
            (
                "Khảo sát\nLàm\nA: tuần 1\nB: tuần 2",
                "\"Khảo sát\" của Gantt chart chưa có việc",
            ),
            (
                "A: 04/01/2026 - 09/01\nB: 12/01 - 16/01\nC: 19/01 - 23/01",
                "\"A\" bắt đầu hoặc kết thúc vào Chủ nhật",
            ),
            (
                "A: 05/01/2026 - 09/01 | xong\nB: 12/01 - 16/01\nNgày báo cáo: 02/01/2026",
                "\"A\" ghi là xong nhưng",
            ),
        ] {
            let problems = Gantt::parse(text).unwrap().problems().join("\n");
            assert!(problems.contains(expected), "{text}: {problems}");
        }
    }
}
