//! Numbers and dates as cells show them, and back. Excel stores both as plain numbers.

use std::sync::LazyLock;

use regex::Regex;

/// Number format of a cell.
#[derive(Clone, Debug, PartialEq)]
pub enum Format {
    General,
    /// "@": what is typed into the cell stays text.
    Text,
    Date {
        parts: Vec<DatePart>,
        first_day: i64,
    },
    /// Formats for positive numbers, negative numbers and zero. Later ones can be missing.
    Number(Vec<Section>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatePart {
    /// Unit and number of letters, e.g. "yyyy" → ('y', 4). Minutes are 'n' to tell them from months.
    Unit(char, usize),
    HalfDay,
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    /// Digits of the integer part and the text between them. None stands for a digit.
    integer: Vec<Option<String>>,
    min_digits: usize,
    grouped: bool,
    decimals: usize,
    min_decimals: usize,
    /// Text after the last digit.
    suffix: String,
    percent: i32,
    /// Trailing commas: each divides by a thousand.
    thousands: i32,
}

/// Day 1 is 1 January 1900. The day before is wrong by one because Excel believes that 1900 was a leap year.
const FIRST_DAY_1900: i64 = -25_569;
const FIRST_DAY_1904: i64 = -24_107;

/// Dates in the order used in Vietnam. Excel shows these formats in the order set in Windows.
const LOCAL_DATE: &str = "dd/mm/yyyy";

impl Format {
    pub fn builtin(id: u32, date1904: bool) -> Self {
        let code = match id {
            1 => "0",
            2 => "0.00",
            3 | 37 | 38 => "#,##0",
            4 | 39 | 40 => "#,##0.00",
            9 => "0%",
            10 => "0.00%",
            14 => LOCAL_DATE,
            15 => "d-mmm-yy",
            16 => "d-mmm",
            17 => "mmm-yy",
            18 => "h:mm AM/PM",
            19 => "h:mm:ss AM/PM",
            20 => "h:mm",
            21 => "h:mm:ss",
            22 => "dd/mm/yyyy hh:mm",
            45 => "mm:ss",
            46 => "[h]:mm:ss",
            47 => "mm:ss.0",
            49 => "@",
            _ => "General",
        };
        Self::new(code, date1904)
    }

    pub fn new(code: &str, date1904: bool) -> Self {
        let code = if code.contains("[$-F800]") {
            LOCAL_DATE
        } else if code.contains("[$-F400]") {
            "hh:mm:ss"
        } else {
            code
        };
        if code == "@" {
            return Self::Text;
        }
        let sections = sections(code);
        let first = &sections[0];
        if first.iter().any(|token| matches!(token, Token::Unit(..))) {
            let first_day = if date1904 {
                FIRST_DAY_1904
            } else {
                FIRST_DAY_1900
            };
            return Self::Date {
                parts: date_parts(first),
                first_day,
            };
        }
        let sections: Option<Vec<Section>> = sections
            .iter()
            .take(3)
            .map(|section| Section::new(section))
            .collect();
        match sections {
            Some(sections) if sections[0].integer.contains(&None) || sections[0].decimals > 0 => {
                Self::Number(sections)
            }
            _ => Self::General,
        }
    }

    pub fn show(&self, value: f64) -> String {
        match self {
            Self::General | Self::Text => general(value),
            Self::Date { parts, first_day } => show_date(parts, value, *first_day),
            Self::Number(sections) => {
                let section = match sections.len() {
                    2.. if value < 0.0 => return sections[1].show(value.abs()),
                    3.. if value == 0.0 => &sections[2],
                    _ => &sections[0],
                };
                let text = section.show(value.abs());
                // A tiny negative number is shown as 0, not as -0.
                let negative = value < 0.0 && text.contains(|char: char| matches!(char, '1'..='9'));
                if negative { format!("-{text}") } else { text }
            }
        }
    }

    pub fn read_boolean(&self, text: &str) -> Option<bool> {
        match text.trim() {
            "TRUE" if !matches!(self, Self::Text) => Some(true),
            "FALSE" if !matches!(self, Self::Text) => Some(false),
            _ => None,
        }
    }

    /// The number behind a text, if the cell would show it like this. Codes such as "007" are not numbers.
    pub fn read(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        match self {
            Self::Text => return None,
            Self::Date { parts, first_day } => return read_date(parts, text, *first_day),
            Self::General | Self::Number(_) => {}
        }
        static PLAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+(\.\d+)?$").unwrap());
        let number = |text: &str| text.parse::<f64>().ok().filter(|_| PLAIN.is_match(text));
        let plain = number(text).filter(|&value| general(value) == text);
        let Self::Number(sections) = self else {
            return plain;
        };
        let section = &sections[0];
        let before: String = section
            .integer
            .iter()
            .map_while(|part| part.as_deref())
            .collect();
        let digits = text.strip_prefix('-').unwrap_or(text);
        let digits = digits.strip_prefix(before.as_str()).unwrap_or(digits);
        let digits = digits
            .strip_suffix(section.suffix.as_str())
            .unwrap_or(digits);
        let digits = digits.replace([' ', ',', '%'], "");
        let shown = number(&digits).map(|value| {
            let value = value * 1000f64.powi(section.thousands) / 100f64.powi(section.percent);
            if text.starts_with('-') { -value } else { value }
        });
        // In a cell for percentages, 95 means 95%.
        let same = |value: &f64| {
            let shown = self.show(*value);
            shown == text || shown.trim_end_matches('%') == text
        };
        let scaled = section.thousands != 0 || section.percent != 0;
        shown.filter(same).or(plain.filter(|_| !scaled))
    }
}

/// Up to 15 digits, like Excel, which hides that 0.1 + 0.2 is 0.30000000000000004.
fn general(value: f64) -> String {
    let rounded: f64 = format!("{value:.14e}").parse().unwrap_or(value);
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

enum Token {
    /// 0, # or ?
    Digit(char),
    Point,
    Comma,
    Percent,
    /// Unit of a date or time and number of letters.
    Unit(char, usize),
    HalfDay,
    Text(String),
    /// Something this code does not show, such as fractions.
    Other,
}

fn sections(code: &str) -> Vec<Vec<Token>> {
    let mut out = vec![Vec::new()];
    if code.eq_ignore_ascii_case("general") {
        return out;
    }
    let mut rest = code;
    while let Some(first) = rest.chars().next() {
        let mut length = first.len_utf8();
        let next = |count: usize| rest.chars().take(count).map(char::len_utf8).sum::<usize>();
        let token = match first {
            ';' => {
                out.push(Vec::new());
                rest = &rest[1..];
                continue;
            }
            '"' => {
                let end = rest[1..].find('"').map_or(rest.len(), |end| end + 2);
                length = end;
                Token::Text(rest[1..end].trim_end_matches('"').into())
            }
            '\\' => {
                length = next(2);
                Token::Text(rest[1..length].into())
            }
            // Space as wide as the next character, and a character that fills the cell.
            '_' | '*' => {
                length = next(2);
                Token::Text(if first == '_' {
                    " ".into()
                } else {
                    String::new()
                })
            }
            '[' => {
                length = rest.find(']').map_or(rest.len(), |end| end + 1);
                let inside = rest[1..length].trim_end_matches(']');
                match inside.strip_prefix('$') {
                    Some(currency) => {
                        Token::Text(currency.split('-').next().unwrap_or_default().into())
                    }
                    // Hours, minutes or seconds that go on beyond a day.
                    None if inside
                        .chars()
                        .all(|char| matches!(char.to_ascii_lowercase(), 'h' | 'm' | 's')) =>
                    {
                        Token::Unit(
                            inside.chars().next().unwrap_or('h').to_ascii_uppercase(),
                            inside.len(),
                        )
                    }
                    None => Token::Text(String::new()),
                }
            }
            '0' | '#' | '?' => Token::Digit(first),
            '.' => Token::Point,
            ',' => Token::Comma,
            '%' => Token::Percent,
            '/' if out[out.len() - 1]
                .iter()
                .any(|token| matches!(token, Token::Digit(_))) =>
            {
                Token::Other
            }
            'E' | 'e' if rest[1..].starts_with(['+', '-']) => Token::Other,
            'A' | 'a' if rest.to_ascii_uppercase().starts_with("AM/PM") => {
                length = 5;
                Token::HalfDay
            }
            'd' | 'm' | 'y' | 'h' | 's' | 'D' | 'M' | 'Y' | 'H' | 'S' => {
                length = rest
                    .find(|char: char| !char.eq_ignore_ascii_case(&first))
                    .unwrap_or(rest.len());
                Token::Unit(first.to_ascii_lowercase(), length)
            }
            _ => Token::Text(first.into()),
        };
        rest = &rest[length..];
        let section = out.last_mut().expect("there is always one section");
        section.push(token);
    }
    out
}

fn date_parts(tokens: &[Token]) -> Vec<DatePart> {
    let mut parts: Vec<DatePart> = tokens
        .iter()
        .map(|token| match token {
            Token::Unit(unit, length) => DatePart::Unit(*unit, *length),
            Token::HalfDay => DatePart::HalfDay,
            Token::Text(text) => DatePart::Text(text.clone()),
            Token::Point => DatePart::Text(".".into()),
            Token::Comma => DatePart::Text(",".into()),
            Token::Percent => DatePart::Text("%".into()),
            // Fractions of a second.
            Token::Digit(_) => DatePart::Text(String::new()),
            Token::Other => DatePart::Text("/".into()),
        })
        .collect();
    // "m" means minutes after hours and before seconds.
    let units: Vec<(usize, char)> = parts
        .iter()
        .enumerate()
        .filter_map(|(index, part)| match part {
            DatePart::Unit(unit, _) => Some((index, *unit)),
            _ => None,
        })
        .collect();
    for (position, &(index, unit)) in units.iter().enumerate() {
        let after_hours = position > 0 && matches!(units[position - 1].1, 'h' | 'H');
        let before_seconds = units
            .get(position + 1)
            .is_some_and(|&(_, next)| next == 's');
        if unit == 'm' && (after_hours || before_seconds) {
            let DatePart::Unit(unit, _) = &mut parts[index] else {
                continue;
            };
            *unit = 'n';
        }
    }
    parts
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
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn show_date(parts: &[DatePart], value: f64, first_day: i64) -> String {
    let seconds = (value * 86_400.0).round() as i64;
    let (day, second) = (
        seconds.div_euclid(86_400) + first_day,
        seconds.rem_euclid(86_400),
    );
    let (year, month, date) = civil(day);
    let half = parts.contains(&DatePart::HalfDay);
    let hour = second / 3600;
    let mut out = String::new();
    for part in parts {
        let (unit, length) = match part {
            DatePart::Unit(unit, length) => (*unit, *length),
            DatePart::HalfDay => {
                out.push_str(if hour < 12 { "AM" } else { "PM" });
                continue;
            }
            DatePart::Text(text) => {
                out.push_str(text);
                continue;
            }
        };
        let number = match unit {
            'y' if length <= 2 => year % 100,
            'y' => year,
            'm' if length >= 3 => {
                let name = MONTHS[month as usize - 1];
                out.push_str(if length == 3 { &name[..3] } else { name });
                continue;
            }
            'm' => month,
            'd' if length >= 3 => {
                let name = DAYS[(day + 3).rem_euclid(7) as usize];
                out.push_str(if length == 3 { &name[..3] } else { name });
                continue;
            }
            'd' => date,
            'h' if half => (hour + 11) % 12 + 1,
            'h' => hour,
            'n' => second / 60 % 60,
            's' => second % 60,
            // Time that goes on beyond a day.
            'H' => seconds / 3600,
            'M' => seconds / 60,
            _ => seconds,
        };
        let width = if unit == 'y' { length.max(2) } else { length };
        out.push_str(&format!("{number:0width$}"));
    }
    out.trim().to_string()
}

/// Reads a date with its parts in the order of the format. Also accepts 2026-03-15, which cannot be misread.
fn read_date(parts: &[DatePart], text: &str, first_day: i64) -> Option<f64> {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+|\p{L}+").unwrap());
    let mut order: Vec<char> = parts
        .iter()
        .filter_map(|part| match part {
            // The name of the weekday follows from the date.
            DatePart::Unit('d', 3..) => None,
            DatePart::Unit(unit, _) => Some(*unit),
            _ => None,
        })
        .collect();
    let (mut year, mut month, mut date) = (None, None, None);
    let (mut hour, mut minute, mut second) = (0, 0, 0);
    let mut afternoon = None;
    let mut numbers = Vec::new();
    for word in WORDS.find_iter(text) {
        let word = word.as_str();
        let lower = word.to_lowercase();
        if let Ok(number) = word.parse::<i64>() {
            numbers.push((number, word.len()));
        } else if let Some(index) = MONTHS
            .iter()
            .position(|name| lower.len() >= 3 && name.to_lowercase().starts_with(&lower))
        {
            month = Some(index as i64 + 1);
            order.retain(|&unit| unit != 'm');
        } else if matches!(lower.as_str(), "am" | "pm") {
            afternoon = Some(lower == "pm");
        } else if !DAYS
            .iter()
            .any(|name| lower.len() >= 3 && name.to_lowercase().starts_with(&lower))
        {
            return None;
        }
    }
    let dated = order.contains(&'y') && order.contains(&'d');
    if dated && month.is_none() {
        // The year shows where the text starts, whatever the format says.
        let year_first = order.iter().position(|&unit| unit == 'y') == Some(0);
        let times = order
            .iter()
            .copied()
            .filter(|unit| !matches!(unit, 'y' | 'm' | 'd'))
            .collect::<Vec<_>>();
        if numbers.first().is_some_and(|&(_, length)| length == 4) && !year_first {
            order = [vec!['y', 'm', 'd'], times].concat();
        } else if numbers.get(2).is_some_and(|&(_, length)| length == 4) && year_first {
            order = [vec!['d', 'm', 'y'], times].concat();
        }
    }
    if numbers.len() > order.len() {
        return None;
    }
    for (&(number, length), unit) in numbers.iter().zip(&order) {
        match unit {
            'y' if length <= 2 => year = Some(2000 + number),
            'y' => year = Some(number),
            'm' => month = Some(number),
            'd' => date = Some(number),
            'h' | 'H' => hour = number,
            'n' | 'M' => minute = number,
            _ => second = number,
        }
    }
    let day = if order.iter().any(|unit| matches!(unit, 'y' | 'm' | 'd')) {
        let (year, month, date) = (year?, month?, if order.contains(&'d') { date? } else { 1 });
        let day = days(year, month, date);
        if civil(day) != (year, month, date) || !(1900..=9999).contains(&year) {
            return None;
        }
        day - first_day
    } else if numbers.len() < order.len() {
        return None;
    } else {
        0
    };
    hour = match afternoon {
        Some(afternoon) => hour % 12 + if afternoon { 12 } else { 0 },
        None => hour,
    };
    if minute > 59 || second > 59 || (hour > 23 && !order.contains(&'H')) {
        return None;
    }
    Some(day as f64 + (hour * 3600 + minute * 60 + second) as f64 / 86_400.0)
}

/// Days since 1 January 1970 → year, month, day of month.
fn civil(day: i64) -> (i64, i64, i64) {
    let day = day + 719_468;
    let era = day.div_euclid(146_097);
    let of_era = day.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    // Years start in March here, so that the leap day comes last.
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, date)
}

fn days(year: i64, month: i64, date: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + date - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

impl Section {
    /// None for formats with fractions or powers of ten.
    fn new(tokens: &[Token]) -> Option<Self> {
        let mut section = Self::default();
        let mut decimal = false;
        let last_digit = tokens
            .iter()
            .rposition(|token| matches!(token, Token::Digit(_)));
        for (index, token) in tokens.iter().enumerate() {
            let after = last_digit.is_none_or(|last| index > last);
            match token {
                Token::Digit(digit) if decimal => {
                    section.decimals += 1;
                    if *digit == '0' {
                        section.min_decimals = section.decimals;
                    }
                }
                Token::Digit(digit) => {
                    section.integer.push(None);
                    // Every digit after a zero is shown as well.
                    if *digit == '0' || section.min_digits > 0 {
                        section.min_digits += 1;
                    }
                }
                Token::Point => decimal = true,
                Token::Comma if after => section.thousands += 1,
                Token::Comma => section.grouped = true,
                Token::Percent => {
                    section.percent += 1;
                    section.suffix.push('%');
                }
                Token::Text(text) if after => section.suffix.push_str(text),
                Token::Text(text) if !decimal => section.integer.push(Some(text.clone())),
                Token::Text(_) => {}
                Token::Other | Token::Unit(..) | Token::HalfDay => return None,
            }
        }
        if last_digit.is_none() {
            // Only text, such as "-" for zero.
            section.integer = vec![Some(std::mem::take(&mut section.suffix))];
        }
        Some(section)
    }

    fn show(&self, value: f64) -> String {
        let value = value * 100f64.powi(self.percent) / 1000f64.powi(self.thousands);
        // Excel rounds the 15 digits it works with. 1.005 is stored as 1.00499999999999989 but shown as 1.01.
        let value = format!("{value:.14e}").parse().unwrap_or(value).next_up();
        let number = format!("{value:.*}", self.decimals);
        let (integer, decimals) = number.split_once('.').unwrap_or((&number, ""));
        let mut digits: Vec<char> = integer.trim_start_matches('0').chars().collect();
        while digits.len() < self.min_digits {
            digits.insert(0, '0');
        }
        let places = self.integer.iter().filter(|part| part.is_none()).count();
        // Written from the right: the last digit goes to the last place, the first place takes what is left.
        let mut out: Vec<String> = Vec::new();
        let (mut place, mut written) = (0, 0);
        for part in self.integer.iter().rev() {
            if let Some(text) = part {
                out.push(text.clone());
                continue;
            }
            place += 1;
            let count = if place == places {
                digits.len()
            } else {
                1.min(digits.len())
            };
            for _ in 0..count {
                if self.grouped && written > 0 && written % 3 == 0 {
                    out.push(",".into());
                }
                out.push(digits.pop().expect("counted before").into());
                written += 1;
            }
        }
        let mut text: String = out.into_iter().rev().collect();
        let decimals = decimals
            .trim_end_matches('0')
            .len()
            .max(self.min_decimals)
            .min(decimals.len());
        if decimals > 0 {
            text.push('.');
            text.push_str(&number[integer.len() + 1..][..decimals]);
        }
        (text + &self.suffix).trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_numbers_like_excel_and_reads_them_back() {
        for (code, value, text) in [
            ("General", 12.0, "12"),
            ("General", 0.1 + 0.2, "0.3"),
            ("General", -1.5, "-1.5"),
            ("0", 7.0, "7"),
            ("000", 7.0, "007"),
            ("0.0", 1.0, "1.0"),
            ("0.00", 1.005, "1.01"),
            ("0.0#", 2.5, "2.5"),
            ("#,##0", 1_234_567.0, "1,234,567"),
            ("#,##0.00;(#,##0.00)", 1234.5, "1,234.50"),
            ("0%", 0.95, "95%"),
            ("0.0%", 0.125, "12.5%"),
            ("\"TC-\"000", 12.0, "TC-012"),
            ("\"TC\"\\-0", 5.0, "TC-5"),
            ("#,##0\\ [$₫-42A]", 15_000.0, "15,000 ₫"),
            ("_-* #,##0_-;\\-* #,##0_-;_-* \"-\"_-", 1200.0, "1,200"),
            ("0000\\ 000\\ 000", 912_345_678.0, "0912 345 678"),
            ("#,##0,", 15_000.0, "15"),
        ] {
            let format = Format::new(code, false);
            assert_eq!(format.show(value), text, "{code}");
            let read = format.read(text).unwrap_or(f64::NAN);
            assert_eq!(format.show(read), text, "{code}: {read}");
        }
        let accounting = Format::new("#,##0;(#,##0);\"-\"", false);
        assert_eq!(
            [5.0, -5.0, 0.0].map(|value| accounting.show(value)),
            ["5", "(5)", "-"]
        );
        assert_eq!(Format::new("0.0", false).show(-0.01), "0.0");
        // Formats that are not supported show the plain number.
        assert_eq!(Format::new("# ?/?", false).show(0.5), "0.5");
        assert_eq!(Format::new("0.00E+00", false).show(1500.0), "1500");
    }

    #[test]
    fn codes_and_words_are_not_numbers() {
        let general = Format::new("General", false);
        for text in [
            "007",
            "1.0",
            "1e5",
            "",
            "12 bước",
            "1/2",
            "+84",
            "NaN",
            "inf",
        ] {
            assert_eq!(general.read(text), None, "{text}");
        }
        assert_eq!(general.read(" 12.5 "), Some(12.5));
        assert_eq!(Format::new("0", false).read("12.5"), Some(12.5));
        assert_eq!(Format::new("000", false).read("7"), Some(7.0));
        assert_eq!(Format::new("0%", false).read("95"), Some(0.95));
    }

    #[test]
    fn shows_and_reads_dates() {
        // 15 March 2026, 14:30
        let day = 46_096.0 + 14.5 / 24.0;
        for (code, text) in [
            ("dd/mm/yyyy", "15/03/2026"),
            ("d/m/yy;@", "15/3/26"),
            ("[$-409]d\\-mmm\\-yy;@", "15-Mar-26"),
            ("[$-F800]dddd\\,\\ mmmm\\ dd\\,\\ yyyy", "15/03/2026"),
            ("m/d/yyyy", "3/15/2026"),
            ("yyyy\\-mm\\-dd", "2026-03-15"),
            ("dddd, dd mmmm yyyy", "Sunday, 15 March 2026"),
            ("dd/mm/yyyy hh:mm", "15/03/2026 14:30"),
            ("h:mm:ss AM/PM", "2:30:00 PM"),
            ("hh:mm", "14:30"),
        ] {
            let format = Format::new(code, false);
            assert_eq!(format.show(day), text, "{code}");
            let read = format.read(text).unwrap_or(f64::NAN);
            assert_eq!(format.show(read), text, "{code}: {read}");
        }
        assert_eq!(Format::new("[h]:mm", false).show(1.5), "36:00");
        assert_eq!(Format::builtin(14, false).show(46_096.0), "15/03/2026");
        assert_eq!(
            Format::builtin(14, true).show(46_096.0 - 1462.0),
            "15/03/2026"
        );
        assert_eq!(Format::builtin(14, false).show(1.0), "31/12/1899");
    }

    #[test]
    fn dates_are_read_in_the_order_of_the_format_unless_the_year_comes_first() {
        let read = |code: &str, text: &str| Format::new(code, false).read(text);
        assert_eq!(read("dd/mm/yyyy", "02/03/2026"), Some(46_083.0));
        assert_eq!(read("m/d/yyyy", "02/03/2026"), Some(46_056.0));
        for text in ["2026-03-02", "2/3/2026", "2-3-26", "02.03.2026"] {
            assert_eq!(read("dd/mm/yyyy", text), Some(46_083.0), "{text}");
        }
        assert_eq!(read("yyyy-mm-dd", "02/03/2026"), Some(46_083.0));
        for text in [
            "31/02/2026",
            "15/13/2026",
            "chưa rõ",
            "Quý 1/2026",
            "15/03",
            "15/03/2026 lúc 9h",
            "1/2/2026/4",
        ] {
            assert_eq!(read("dd/mm/yyyy", text), None, "{text}");
        }
        assert_eq!(read("hh:mm", "25:00"), None);
    }
}
