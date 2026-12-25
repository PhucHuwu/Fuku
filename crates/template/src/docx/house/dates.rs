//! Dates, written the way the sample writes them.

use std::{ops::Range, sync::LazyLock};

use regex::{Captures, Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    pub year: u32,
    pub month: u32,
    pub day: u32,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

type Writer = fn(Day, &Captures) -> String;

/// Every way to write a date, or the place for one in a blank form.
static FORMS: LazyLock<Vec<(Regex, Writer)>> = LazyLock::new(|| {
    // A number, dots to write on, or the letters that forms have in place of a number.
    let (day, month, year) = (
        r"(?:\d{1,2}|[.…_]+|d{1,2})",
        r"(?:\d{1,2}|[.…_]+|m{1,2})",
        r"(?:\d{4}|(?:20)?[.…_]+|y{4})",
    );
    let english = "(jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:tember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)";
    let forms: [(String, Writer); 9] = [
        (
            r"\b(?:\d{4}-\d{1,2}-\d{1,2}|yyyy-mm-dd)\b".into(),
            |date, _| format!("{}-{:02}-{:02}", date.year, date.month, date.day),
        ),
        (r"\bmm/dd/yyyy\b".into(), |date, _| {
            format!("{:02}/{:02}/{}", date.month, date.day, date.year)
        }),
        (
            r"\b(?:\d{1,2}([/.-])\d{1,2}[/.-]\d{4}|dd([/.-])mm[/.-]yyyy)\b".into(),
            |date, found| {
                let between = found.get(1).or(found.get(2)).map_or("/", |sign| sign.as_str());
                format!("{:02}{between}{:02}{between}{}", date.day, date.month, date.year)
            },
        ),
        (
            format!(r"(ngày) {day} (tháng) {month} (năm) {year}"),
            |date, found| {
                // Official papers have two digits where the date could be changed by adding one.
                let month = if date.month < 3 { "0" } else { "" };
                format!(
                    "{} {:02} {} {month}{} {} {}",
                    &found[1], date.day, &found[2], date.month, &found[3], date.year
                )
            },
        ),
        (
            format!(r"(tháng) {month}( năm |/){year}"),
            |date, found| format!("{} {:02}{}{}", &found[1], date.month, &found[2], date.year),
        ),
        (
            format!(r"\b\d{{1,2}}([ -]){english}[ ,-]+\d{{4}}\b"),
            |date, found| {
                let (between, month) = (&found[1], named(date.month, &found[2]));
                format!("{:02}{between}{month}{between}{}", date.day, date.year)
            },
        ),
        (
            format!(r"\b{english}\.? \d{{1,2}}, \d{{4}}\b"),
            |date, found| format!("{} {}, {}", named(date.month, &found[1]), date.day, date.year),
        ),
        (
            format!(r"\b{english}\.?,? \d{{4}}\b"),
            |date, found| format!("{} {}", named(date.month, &found[1]), date.year),
        ),
        (
            r"[<\[]\s*(?:month|tháng|mm)\s*/\s*(?:year|năm|yyyy)\s*[>\]]|\b(?:mm/yyyy|(?:0?[1-9]|1[0-2])/20\d{2})\b".into(),
            |date, _| format!("{:02}/{}", date.month, date.year),
        ),
    ];
    forms
        .into_iter()
        .map(|(form, write)| {
            let form = RegexBuilder::new(&form).case_insensitive(true).build();
            (form.unwrap(), write)
        })
        .collect()
});

/// The name of a month, as long as the one in the sample.
fn named(month: u32, like: &str) -> &'static str {
    let name = MONTHS[(month.clamp(1, 12) - 1) as usize];
    if like.len() > 3 { name } else { &name[..3] }
}

/// Where a date stands in a text.
pub fn find(text: &str) -> Option<Range<usize>> {
    let mut found = FORMS.iter().filter_map(|(form, _)| form.find(text));
    found.next().map(|date| date.range())
}

/// Reads "25/12/2026" or "2026-12-25".
pub fn read(text: &str) -> Option<Day> {
    static NUMBERS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})|(\d{4})-(\d{1,2})-(\d{1,2}))\b")
            .unwrap()
    });
    let found = NUMBERS.captures(text)?;
    let number = |index: usize| found.get(index)?.as_str().parse().ok();
    let day = Day {
        year: number(3).or(number(4))?,
        month: number(2).or(number(5))?,
        day: number(1).or(number(6))?,
    };
    ((1..=12).contains(&day.month) && (1..=31).contains(&day.day)).then_some(day)
}

/// Writes a day in the way another date is written.
pub fn write(day: Day, like: &str) -> String {
    for (form, write) in FORMS.iter() {
        if let Some(found) = form.captures(like) {
            return write(day, &found);
        }
    }
    format!("{:02}/{:02}/{}", day.day, day.month, day.year)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Day = Day {
        year: 2026,
        month: 2,
        day: 5,
    };

    #[test]
    fn dates_are_written_like_those_of_the_sample() {
        for (sample, expected) in [
            ("12/09/2025", "05/02/2026"),
            ("1.9.2025", "05.02.2026"),
            ("2025-09-12", "2026-02-05"),
            ("dd/mm/yyyy", "05/02/2026"),
            ("DD-MM-YYYY", "05-02-2026"),
            ("ngày 12 tháng 9 năm 2025", "ngày 05 tháng 02 năm 2026"),
            ("Ngày … tháng … năm 20…", "Ngày 05 tháng 02 năm 2026"),
            ("tháng 08 năm 2025", "tháng 02 năm 2026"),
            ("Tháng 8/2025", "Tháng 02/2026"),
            ("<Month/Year>", "02/2026"),
            ("08/2025", "02/2026"),
            ("September 12, 2025", "February 5, 2026"),
            ("12-Sep-2025", "05-Feb-2026"),
            ("Sep 2025", "Feb 2026"),
            ("<Date>", "05/02/2026"),
            ("", "05/02/2026"),
        ] {
            assert_eq!(write(DAY, sample), expected, "{sample}");
        }
    }

    #[test]
    fn dates_are_found_in_lines() {
        let at = |text: &'static str| find(text).map(|place| &text[place]);
        assert_eq!(
            at("Hà Nội, ngày 12 tháng 9 năm 2025"),
            Some("ngày 12 tháng 9 năm 2025")
        );
        assert_eq!(at("Hanoi, <Month/Year>"), Some("<Month/Year>"));
        assert_eq!(at("Số 45/TTr-BV"), None);
        assert_eq!(at("Phiên bản 1.2"), None);
    }
}
