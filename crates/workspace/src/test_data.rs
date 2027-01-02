//! Values and combinations to test with. They are computed, because a model that lists them by itself forgets some.

use std::{collections::HashSet, fmt::Write as _};

use schemars::JsonSchema;
use serde::Deserialize;

use crate::Result;

const MOST_FIELDS: usize = 40;
const MOST_FACTORS: usize = 12;
const MOST_VALUES: usize = 12;
const MOST_IMPOSSIBLE: usize = 30;
/// Nobody runs more tests than this for one function.
const MOST_ROWS: usize = 256;
const ORDERS: usize = 4;
const STARTS: usize = 20;
/// Longer texts are made in Excel instead of being written out.
const LONGEST_TEXT: usize = 300;
const LONGEST: i128 = 1_000_000;
const DECIMALS: usize = 6;
pub(crate) const LETTERS: &str = "Nguyễn Thị Ánh Tuyết ở phường Đống Đa ";
const DIGITS: &str = "0987654321";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A number, maybe with decimals
    Number,
    /// Text; limits are numbers of characters
    Text,
    /// Only digits, such as a phone number, an ID card number or an OTP; limits are numbers of digits
    Digits,
    /// A date; limits as dd/mm/yyyy
    Date,
    /// A time of day; limits as HH:MM
    Time,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Field {
    /// Name of the field as in the requirements
    pub name: String,
    pub kind: Kind,
    /// The smallest value that is accepted, for example 1 or 0.5 or 01/01/2026. Numbers have a decimal point and no thousands separator. Empty if the requirements do not say it
    #[serde(default)]
    pub min: String,
    /// The largest value that is accepted. Empty if the requirements do not say it
    #[serde(default)]
    pub max: String,
    /// The smallest step: for numbers for example 0.01 or 1000, for times a number of minutes. If empty, it is 1 or follows the decimals of the limits
    #[serde(default)]
    pub step: String,
    /// Whether the field must be filled in
    pub required: bool,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Factor {
    /// Name of the condition, for example Loại bạn đọc
    pub name: String,
    /// Valid values, each for a different case
    pub values: Vec<String>,
    /// Values that must be refused. Each gets a row of its own, so that a failed test shows its cause at once
    #[serde(default)]
    pub invalid: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Choice {
    /// Name of the condition
    pub factor: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    /// All combinations, for a decision table
    All,
    /// Every pair of values of any two conditions, with far fewer rows
    Pairs,
}

/// A table for the document and what the agent should know about it.
#[derive(Debug, PartialEq)]
pub struct Table {
    pub table: String,
    pub notes: Vec<String>,
    /// What is said about the table once it is written down. Without it, the agent sees the whole table.
    pub written: String,
}

/// The values around the limits of each field.
pub fn boundaries(fields: &[Field]) -> Result<Table> {
    if fields.is_empty() || fields.len() > MOST_FIELDS {
        return Err(format!("Give 1 to {MOST_FIELDS} fields at a time."));
    }
    let mut table =
        String::from("| Trường | Trường hợp | Giá trị | Mong đợi |\n|---|---|---|---|\n");
    let mut notes = Vec::new();
    for field in fields {
        let name = field.name.trim();
        if name.is_empty() {
            return Err("One of the fields has no name.".into());
        }
        let cases = cases(field).map_err(|problem| format!("Field “{name}”: {problem}"))?;
        for Case { what, value, valid } in cases {
            let expected = if valid {
                "Chấp nhận"
            } else {
                "Từ chối"
            };
            row(&mut table, &[name, &what, &value, expected]);
        }
        let missing = match (field.min.trim(), field.max.trim()) {
            ("", "") => "lower and upper limit",
            ("", _) => "lower limit",
            (_, "") => "upper limit",
            _ => continue,
        };
        notes.push(format!(
            "The {missing} of the field “{name}” is not known, so there are no values around it. Look for it in the sources or ask the user."
        ));
    }
    Ok(Table {
        table,
        notes,
        written: String::new(),
    })
}

pub(crate) struct Case {
    pub what: String,
    pub value: String,
    pub valid: bool,
}

/// The values around the limits, and nothing else.
pub(crate) fn around(field: &Field) -> Result<Vec<Case>> {
    points(field, &Scale::of(field)?).map(|(cases, ..)| cases)
}

type Limits = (Option<i128>, Option<i128>);

fn points(field: &Field, scale: &Scale) -> Result<(Vec<Case>, Limits)> {
    let limit = |text: &str| match text.trim() {
        "" => Ok(None),
        text => scale.read(text).map(Some),
    };
    let (min, max) = (limit(&field.min)?, limit(&field.max)?);
    if let (Some(min), Some(max)) = (min, max)
        && min > max
    {
        return Err("the lower limit is above the upper limit.".into());
    }
    let step = scale.step;
    let mut points = Vec::new();
    if let Some(min) = min {
        points.extend([
            ("Ngay dưới mức nhỏ nhất", min - step),
            ("Nhỏ nhất", min),
            ("Ngay trên mức nhỏ nhất", min + step),
        ]);
    }
    if let (Some(min), Some(max)) = (min, max) {
        points.push(("Ở giữa", min + (max - min) / step / 2 * step));
    }
    if let Some(max) = max {
        points.extend([
            ("Ngay dưới mức lớn nhất", max - step),
            ("Lớn nhất", max),
            ("Ngay trên mức lớn nhất", max + step),
        ]);
    }
    let mut cases: Vec<Case> = Vec::new();
    let mut seen = HashSet::new();
    // When points fall together, the limits have the most telling names, then what lies outside.
    points.sort_by_key(|(what, point)| {
        let outside = min.is_some_and(|min| *point < min) || max.is_some_and(|max| *point > max);
        match *what {
            "Nhỏ nhất" | "Lớn nhất" => 0,
            "Ngay dưới mức nhỏ nhất" | "Ngay trên mức lớn nhất" if outside => 1,
            _ => 2,
        }
    });
    points.retain(|(_, point)| scale.exists(*point) && seen.insert(*point));
    points.sort_by_key(|(_, point)| *point);
    for (what, point) in points {
        let what = if min == max && Some(point) == min {
            "Giá trị duy nhất"
        } else {
            what
        };
        let valid = min.is_none_or(|min| point >= min) && max.is_none_or(|max| point <= max);
        let what = match field.kind {
            Kind::Text => format!("{what}: {point} ký tự"),
            Kind::Digits => format!("{what}: {point} chữ số"),
            _ => what.into(),
        };
        let value = scale.write(point);
        cases.push(Case { what, value, valid });
    }
    Ok((cases, (min, max)))
}

pub(crate) fn cases(field: &Field) -> Result<Vec<Case>> {
    let scale = Scale::of(field)?;
    let (mut cases, (min, max)) = points(field, &scale)?;
    let mut add = |what: &str, value: &str, valid| {
        let (what, value) = (what.into(), value.into());
        cases.push(Case { what, value, valid });
    };
    add("Để trống", "(để trống)", !field.required);
    match field.kind {
        Kind::Number => {
            add("Không phải số", "abc", false);
            if scale.decimals == 0 {
                add(
                    "Có phần thập phân",
                    &format!("{}.5", min.or(max).unwrap_or(1)),
                    false,
                );
            }
        }
        Kind::Text => {
            if field.required {
                add("Chỉ có dấu cách", "(3 dấu cách)", false);
            }
        }
        Kind::Digits => {
            // As long as allowed, so that only the kind of character is wrong.
            let length = max.or(min).unwrap_or(10).clamp(2, 100);
            let digits = cycle(DIGITS, length as usize - 1);
            add("Lẫn chữ cái", &format!("{digits}A"), false);
        }
        Kind::Date => {
            let year = min.or(max).map_or(2026, |day| civil(day).0);
            let leap = (year..).find(|year| is_leap(*year)).unwrap_or(2028);
            let inside =
                |day: i128| min.is_none_or(|min| day >= min) && max.is_none_or(|max| day <= max);
            let common = (year..).find(|year| !is_leap(*year)).unwrap_or(2027);
            if inside(days(leap, 2, 29)) {
                add("29/02 của năm nhuận", &format!("29/02/{leap}"), true);
            }
            add(
                "29/02 của năm không nhuận",
                &format!("29/02/{common}"),
                false,
            );
            add("Ngày không có thật", &format!("31/04/{year}"), false);
        }
        Kind::Time => {
            add("Giờ không có thật", "24:30", false);
            add("Phút không có thật", "10:60", false);
        }
    }
    Ok(cases)
}

/// How the limits of a field are counted: numbers in their smallest decimal, texts in characters, dates in days.
struct Scale {
    kind: Kind,
    decimals: usize,
    step: i128,
}

impl Scale {
    fn of(field: &Field) -> Result<Self> {
        let kind = field.kind;
        let step = field.step.trim();
        let decimals = if kind == Kind::Number {
            let count = |text: &str| {
                text.trim()
                    .split_once('.')
                    .map_or(0, |(_, part)| part.len())
            };
            count(&field.min).max(count(&field.max)).max(count(step))
        } else {
            0
        };
        let mut scale = Self {
            kind,
            decimals,
            step: 1,
        };
        if !step.is_empty() && matches!(kind, Kind::Number | Kind::Time) {
            scale.step = number(step, decimals)?;
            if scale.step <= 0 {
                return Err("the step has to be greater than 0.".into());
            }
        }
        Ok(scale)
    }

    fn read(&self, text: &str) -> Result<i128> {
        match self.kind {
            Kind::Number => number(text, self.decimals),
            Kind::Text | Kind::Digits => match number(text, 0)? {
                length @ 0..=LONGEST => Ok(length),
                _ => Err(format!("the length has to be from 0 to {LONGEST}.")),
            },
            Kind::Date => {
                date(text).ok_or_else(|| format!("“{text}” is not a date as dd/mm/yyyy."))
            }
            Kind::Time => time(text).ok_or_else(|| format!("“{text}” is not a time as HH:MM.")),
        }
    }

    /// An empty text is a case of its own.
    fn exists(&self, point: i128) -> bool {
        match self.kind {
            Kind::Number => true,
            Kind::Text | Kind::Digits => point > 0,
            Kind::Date => (days(1, 1, 1)..=days(9999, 12, 31)).contains(&point),
            Kind::Time => (0..24 * 60).contains(&point),
        }
    }

    fn write(&self, point: i128) -> String {
        match self.kind {
            Kind::Number => decimal(point, self.decimals),
            Kind::Text => long(LETTERS, point as usize),
            Kind::Digits => long(DIGITS, point as usize),
            Kind::Date => {
                let (year, month, day) = civil(point);
                format!("{day:02}/{month:02}/{year:04}")
            }
            Kind::Time => format!("{:02}:{:02}", point / 60, point % 60),
        }
    }
}

pub(crate) fn long(pattern: &str, length: usize) -> String {
    if length <= LONGEST_TEXT {
        return cycle(pattern, length);
    }
    let one = if pattern == DIGITS { '9' } else { 'ạ' };
    format!("{length} ký tự “{one}”, tạo trong Excel bằng REPT(\"{one}\",{length})")
}

/// Exactly this many characters. A space at the end would be cut off by many forms.
fn cycle(pattern: &str, length: usize) -> String {
    let mut text: Vec<char> = pattern.chars().cycle().take(length).collect();
    if let Some(last) = text.last_mut()
        && *last == ' '
    {
        *last = 'ạ';
    }
    text.into_iter().collect()
}

fn number(text: &str, decimals: usize) -> Result<i128> {
    let wrong = || format!("“{text}” is not a number. Write it like 1000 or 0.5.");
    let (sign, digits) = text.strip_prefix('-').map_or((1, text), |rest| (-1, rest));
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let plain = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty()
        || whole.len() > 18
        || !plain(whole)
        || !plain(part)
        || digits.ends_with('.')
    {
        return Err(wrong());
    }
    if decimals > DECIMALS || part.len() > decimals {
        return Err(format!("“{text}” has too many decimals."));
    }
    let all: i128 = format!("{whole}{part:0<decimals$}")
        .parse()
        .map_err(|_| wrong())?;
    Ok(sign * all)
}

fn decimal(value: i128, decimals: usize) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let digits = format!("{:0>width$}", value.unsigned_abs(), width = decimals + 1);
    let (whole, part) = digits.split_at(digits.len() - decimals);
    let dot = if decimals > 0 { "." } else { "" };
    format!("{sign}{whole}{dot}{part}")
}

fn time(text: &str) -> Option<i128> {
    let (hour, minute) = text.split_once(':')?;
    let (hour, minute): (u8, u8) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then(|| i128::from(hour) * 60 + i128::from(minute))
}

fn date(text: &str) -> Option<i128> {
    let mut parts = text
        .split('/')
        .map(|part| part.parse::<u16>().ok().map(i128::from));
    let (day, month, year) = (parts.next()??, parts.next()??, parts.next()??);
    let known = parts.next().is_none() && (1..=12).contains(&month) && (1..=9999).contains(&year);
    // A day that does not exist comes back as another one.
    (known && civil(days(year, month, day)) == (year, month, day)).then(|| days(year, month, day))
}

fn is_leap(year: i128) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Days since 01/03/0000. Years that begin in March have their odd day at the end.
fn days(year: i128, month: i128, day: i128) -> i128 {
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1
}

fn civil(days: i128) -> (i128, i128, i128) {
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let year = year + era * 400;
    if month < 10 {
        (year, month + 3, date)
    } else {
        (year + 1, month - 9, date)
    }
}

/// Which value each condition has, or nothing yet.
type Partial = Vec<Option<usize>>;
type Whole = Vec<usize>;
/// Two conditions with their values.
type Pair = [(usize, usize); 2];

struct Plan<'a> {
    factors: &'a [Factor],
    /// Values that cannot be together.
    impossible: Vec<Vec<(usize, usize)>>,
}

/// The combinations of conditions that have to be tested.
pub fn combinations(factors: &[Factor], impossible: &[Vec<Choice>], cover: Cover) -> Result<Table> {
    let plan = Plan::new(factors, impossible)?;
    let mut notes = Vec::new();
    let rows = match cover {
        Cover::All => plan.all()?,
        Cover::Pairs => {
            let (rows, never) = plan.pairs();
            if !never.is_empty() {
                let names: Vec<_> = never.iter().map(|pair| plan.describe(pair)).collect();
                notes.push(format!(
                    "Pairs that cannot happen and so have no row: {}.",
                    names.join("; ")
                ));
            }
            rows
        }
    };
    let Some(first) = rows.first() else {
        return Err("The exclusions leave no combination. Look at impossible again.".into());
    };
    let wrong: usize = factors.iter().map(|factor| factor.invalid.len()).sum();
    if rows.len() + wrong > MOST_ROWS {
        return Err(too_many());
    }
    let mut table = String::new();
    let names = factors.iter().map(|factor| factor.name.trim());
    let mut heads = vec!["STT"];
    heads.extend(names);
    if wrong > 0 {
        heads.push("Loại");
    }
    row(&mut table, &heads);
    table += &"|---".repeat(heads.len());
    table += "|\n";
    let mut count = 0;
    let mut line = |values: &[&str], kind| {
        count += 1;
        let number = count.to_string();
        let mut cells = vec![&number[..]];
        cells.extend(values);
        cells.extend((wrong > 0).then_some(kind));
        row(&mut table, &cells);
    };
    let values = |row: &Whole| -> Vec<&str> {
        let chosen = factors.iter().zip(row);
        chosen
            .map(|(factor, value)| &factor.values[*value][..])
            .collect()
    };
    for row in &rows {
        line(&values(row), "Hợp lệ");
    }
    // One wrong value at a time, with everything else as it should be.
    for (index, factor) in factors.iter().enumerate() {
        for invalid in &factor.invalid {
            let mut cells = values(first);
            cells[index] = invalid;
            line(&cells, "Không hợp lệ");
        }
    }
    let every: usize = factors
        .iter()
        .map(|factor| factor.values.len())
        .fold(1, usize::saturating_mul);
    let covers = match cover {
        Cover::All => "all combinations that can happen",
        Cover::Pairs => "all pairs of values that can happen",
    };
    notes.insert(
        0,
        format!(
            "{} valid rows cover {covers}, out of {every} combinations. {wrong} invalid rows.",
            rows.len()
        ),
    );
    Ok(Table {
        table,
        notes,
        written: String::new(),
    })
}

fn too_many() -> String {
    format!(
        "More than {MOST_ROWS} rows. Use cover = \"pairs\", or leave out conditions and merge values that are handled alike."
    )
}

impl<'a> Plan<'a> {
    fn new(factors: &'a [Factor], impossible: &[Vec<Choice>]) -> Result<Self> {
        if factors.len() < 2 || factors.len() > MOST_FACTORS {
            return Err(format!("Give 2 to {MOST_FACTORS} conditions."));
        }
        if impossible.len() > MOST_IMPOSSIBLE {
            return Err(format!(
                "Give at most {MOST_IMPOSSIBLE} combinations that cannot happen."
            ));
        }
        let mut names = HashSet::new();
        for Factor {
            name,
            values,
            invalid,
        } in factors
        {
            if name.trim().is_empty() || !names.insert(name.trim()) {
                return Err("Every condition needs a name of its own.".into());
            }
            let all: HashSet<_> = values.iter().chain(invalid).collect();
            let count = values.len() + invalid.len();
            if values.is_empty() || count > MOST_VALUES || all.len() < count {
                return Err(format!(
                    "The condition “{name}” needs at least one valid value and at most {MOST_VALUES} values, all different."
                ));
            }
        }
        let find = |choice: &Choice| {
            let factor = factors
                .iter()
                .position(|one| one.name.trim() == choice.factor.trim())?;
            let value = factors[factor]
                .values
                .iter()
                .position(|one| *one == choice.value)?;
            Some((factor, value))
        };
        let mut known = Vec::new();
        for rule in impossible {
            if rule.len() < 2 {
                return Err(
                    "Every entry of impossible needs at least two values that cannot occur together.".into(),
                );
            }
            let mut choices = Vec::new();
            for choice in rule {
                choices.push(find(choice).ok_or_else(|| {
                    format!(
                        "impossible mentions “{} = {}”, but there is no such valid value.",
                        choice.factor, choice.value
                    )
                })?);
            }
            known.push(choices);
        }
        Ok(Self {
            factors,
            impossible: known,
        })
    }

    fn describe(&self, pair: &Pair) -> String {
        let name = |(factor, value): (usize, usize)| {
            let factor = &self.factors[factor];
            format!("{} = {}", factor.name.trim(), factor.values[value])
        };
        format!("{} with {}", name(pair[0]), name(pair[1]))
    }

    fn allows(&self, row: &Partial) -> bool {
        !self.impossible.iter().any(|rule| {
            rule.iter()
                .all(|(factor, value)| row[*factor] == Some(*value))
        })
    }

    /// Whether the rest can be filled in. Conditions without rules always can.
    fn can_be_whole(&self, row: &mut Partial) -> bool {
        if !self.allows(row) {
            return false;
        }
        let open = self.impossible.iter().flatten().map(|(factor, _)| *factor);
        let Some(factor) = open.into_iter().find(|factor| row[*factor].is_none()) else {
            return true;
        };
        let found = (0..self.factors[factor].values.len()).any(|value| {
            row[factor] = Some(value);
            self.can_be_whole(row)
        });
        row[factor] = None;
        found
    }

    fn all(&self) -> Result<Vec<Whole>> {
        let mut rows = vec![Partial::new()];
        for factor in self.factors {
            let mut longer = Vec::new();
            for row in rows {
                for value in 0..factor.values.len() {
                    let mut row = row.clone();
                    row.push(Some(value));
                    let mut full = row.clone();
                    full.resize(self.factors.len(), None);
                    if self.can_be_whole(&mut full) {
                        longer.push(row);
                    }
                }
                // Every row that is kept becomes at least one whole row.
                if longer.len() > MOST_ROWS {
                    return Err(too_many());
                }
            }
            rows = longer;
        }
        Ok(rows.into_iter().map(whole).collect())
    }

    /// Few rows with every pair of values, and the pairs that can never be.
    fn pairs(&self) -> (Vec<Whole>, Vec<Pair>) {
        let count = self.factors.len();
        let values = |factor: usize| 0..self.factors[factor].values.len();
        let mut open: Vec<Pair> = Vec::new();
        let mut never = Vec::new();
        for first in 0..count {
            for second in first + 1..count {
                for one in values(first) {
                    for other in values(second) {
                        let pair = [(first, one), (second, other)];
                        let mut row = vec![None; count];
                        put(&mut row, &pair);
                        if self.can_be_whole(&mut row) {
                            &mut open
                        } else {
                            &mut never
                        }
                        .push(pair);
                    }
                }
            }
        }
        // Which of two equally good values comes first changes the length by a few rows.
        let rows = (0..ORDERS)
            .map(|order| self.cover(open.clone(), order))
            .min_by_key(Vec::len)
            .expect("there is an order");
        (rows, never)
    }

    fn cover(&self, mut open: Vec<Pair>, order: usize) -> Vec<Whole> {
        let mut missing = vec![false; (MOST_FACTORS * MOST_VALUES).pow(2)];
        for pair in &open {
            missing[place(pair)] = true;
        }
        let mut rows = Vec::new();
        while !open.is_empty() {
            // The best of several rows, each begun with another pair that is still missing.
            let starts = open.iter().step_by(open.len().div_ceil(STARTS));
            let (_, row) = starts
                .map(|pair| self.complete(pair, &missing, order))
                .max_by_key(|(gain, _)| *gain)
                .expect("there is a pair to start with");
            open.retain(|pair| !has(&row, pair));
            let row = whole(row);
            for (second, other) in row.iter().enumerate() {
                for (first, one) in row[..second].iter().enumerate() {
                    missing[place(&[(first, *one), (second, *other)])] = false;
                }
            }
            rows.push(row);
        }
        rows
    }

    /// Fills a row up with the values that cover the most missing pairs, and counts these.
    fn complete(&self, start: &Pair, missing: &[bool], order: usize) -> (usize, Partial) {
        let count = self.factors.len();
        let mut row = vec![None; count];
        put(&mut row, start);
        let mut total = 1;
        while row.contains(&None) {
            let mut best: Option<(usize, Partial)> = None;
            let turned = (0..count).map(|at| (at + order) % count);
            for factor in turned.filter(|factor| row[*factor].is_none()) {
                let values = self.factors[factor].values.len();
                for value in (0..values).map(|at| (at + order) % values) {
                    let new = (factor, value);
                    let chosen = row.iter().enumerate();
                    let gain = chosen
                        .filter_map(|(other, value)| value.map(|value| (other, value)))
                        .filter(|old| missing[place(&[*old.min(&new), *old.max(&new)])])
                        .count();
                    if best.as_ref().is_some_and(|(most, _)| gain <= *most) {
                        continue;
                    }
                    let mut next = row.clone();
                    next[factor] = Some(value);
                    if self.can_be_whole(&mut next) {
                        best = Some((gain, next));
                    }
                }
            }
            let (gain, next) = best.expect("a row that can be whole has a next value");
            total += gain;
            row = next;
        }
        (total, row)
    }
}

/// Where a pair is noted in a list of all pairs.
fn place(pair: &Pair) -> usize {
    let [one, other] = pair.map(|(factor, value)| factor * MOST_VALUES + value);
    one * MOST_FACTORS * MOST_VALUES + other
}

fn put(row: &mut Partial, pair: &Pair) {
    for (factor, value) in pair {
        row[*factor] = Some(*value);
    }
}

fn has(row: &Partial, pair: &Pair) -> bool {
    pair.iter()
        .all(|(factor, value)| row[*factor] == Some(*value))
}

fn whole(row: Partial) -> Whole {
    row.into_iter()
        .map(|value| value.expect("the row is whole"))
        .collect()
}

pub(crate) fn row(table: &mut String, cells: &[&str]) {
    for cell in cells {
        // Between backticks everything stands as it is written.
        let code = cell.matches('`').count() % 2 == 0;
        let parts = cell.split('`').enumerate().map(|(at, part)| {
            if code && at % 2 == 1 {
                part.to_string()
            } else {
                part.replace('\\', "\\\\")
            }
        });
        let cell = parts.collect::<Vec<_>>().join("`");
        let cell = cell.replace('|', "\\|").replace('\n', "<br>");
        let _ = write!(table, "| {} ", cell.trim());
    }
    *table += "|\n";
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: Kind, min: &str, max: &str) -> Field {
        Field {
            name: "Trường".into(),
            kind,
            min: min.into(),
            max: max.into(),
            step: String::new(),
            required: true,
        }
    }

    /// Values that are taken and values that are not.
    fn split(field: &Field) -> (Vec<String>, Vec<String>) {
        let (good, bad): (Vec<_>, Vec<_>) = cases(field)
            .unwrap()
            .into_iter()
            .partition(|case| case.valid);
        let values = |cases: Vec<Case>| cases.into_iter().map(|case| case.value).collect();
        (values(good), values(bad))
    }

    #[test]
    fn numbers_are_tested_around_their_limits() {
        let (good, bad) = split(&field(Kind::Number, "1", "10"));
        assert_eq!(good, ["1", "2", "5", "9", "10"]);
        assert_eq!(bad, ["0", "11", "(để trống)", "abc", "1.5"]);
        let (good, bad) = split(&field(Kind::Number, "-0.5", "0.25"));
        assert_eq!(good, ["-0.50", "-0.49", "-0.13", "0.24", "0.25"]);
        assert_eq!(bad[..2], ["-0.51", "0.26"]);
        let step = "1000".into();
        let (good, _) = split(&Field {
            step,
            ..field(Kind::Number, "10000", "50000")
        });
        assert_eq!(good, ["10000", "11000", "30000", "49000", "50000"]);
        // Nothing twice when there is no room between the limits.
        assert_eq!(split(&field(Kind::Number, "3", "3")).0, ["3"]);
        assert_eq!(split(&field(Kind::Number, "3", "4")).0, ["3", "4"]);
        for (min, max) in [
            ("5", "1"),
            ("1.000,5", ""),
            ("", "x"),
            ("1.", ""),
            ("0.1234567", ""),
        ] {
            assert!(
                cases(&field(Kind::Number, min, max)).is_err(),
                "{min} {max}"
            );
        }
    }

    #[test]
    fn texts_are_exactly_as_long_as_they_say() {
        for (kind, one) in [(Kind::Text, "ký tự"), (Kind::Digits, "chữ số")] {
            for case in cases(&field(kind, "1", "256")).unwrap() {
                let Some((_, length)) = case.what.split_once(": ") else {
                    continue;
                };
                let length: usize = length.trim_end_matches(one).trim().parse().unwrap();
                assert_eq!(case.value.chars().count(), length);
                assert_eq!(case.value.trim(), case.value);
                assert_eq!(case.valid, length <= 256);
            }
        }
        let (good, bad) = split(&field(Kind::Digits, "10", "10"));
        assert_eq!(good, ["0987654321"]);
        assert_eq!(
            bad,
            ["098765432", "09876543210", "(để trống)", "098765432A"]
        );
        let names = cases(&field(Kind::Digits, "10", "10")).unwrap();
        let names: Vec<_> = names[..3].iter().map(|case| &case.what[..]).collect();
        assert_eq!(
            names,
            [
                "Ngay dưới mức nhỏ nhất: 9 chữ số",
                "Giá trị duy nhất: 10 chữ số",
                "Ngay trên mức lớn nhất: 11 chữ số"
            ]
        );
        assert!(split(&field(Kind::Text, "", "2000")).1[0].contains("REPT(\"ạ\",2001)"));
    }

    #[test]
    fn days_and_times_exist_or_are_meant_not_to() {
        let (good, bad) = split(&field(Kind::Date, "01/01/2028", "31/12/2028"));
        assert_eq!(
            good,
            [
                "01/01/2028",
                "02/01/2028",
                "01/07/2028",
                "30/12/2028",
                "31/12/2028",
                "29/02/2028"
            ]
        );
        assert_eq!(
            bad,
            [
                "31/12/2027",
                "01/01/2029",
                "(để trống)",
                "29/02/2029",
                "31/04/2028"
            ]
        );
        // Every day of 400 years, which is how often the calendar repeats.
        for day in days(1900, 1, 1)..days(2300, 1, 1) {
            let (year, month, date) = civil(day);
            assert_eq!(super::date(&format!("{date}/{month}/{year}")), Some(day));
        }
        assert_eq!(days(2300, 1, 1) - days(1900, 1, 1), 146_097);
        for wrong in [
            "30/02/2028",
            "29/02/2100",
            "1/13/2026",
            "2026-01-01",
            "0/1/2026",
        ] {
            assert_eq!(super::date(wrong), None, "{wrong}");
        }
        let step = "15".into();
        let (good, bad) = split(&Field {
            step,
            ..field(Kind::Time, "00:00", "17:30")
        });
        assert_eq!(good, ["00:00", "00:15", "08:45", "17:15", "17:30"]);
        assert_eq!(bad, ["17:45", "(để trống)", "24:30", "10:60"]);
    }

    #[test]
    fn unknown_limits_are_told() {
        let table = boundaries(&[field(Kind::Number, "0", "")]).unwrap();
        assert!(table.notes[0].contains("upper limit"));
        assert!(
            table
                .table
                .contains("| Trường | Ngay dưới mức nhỏ nhất | -1 | Từ chối |\n")
        );
    }

    fn factors(counts: &[usize]) -> Vec<Factor> {
        let factor = |(index, count): (usize, &usize)| Factor {
            name: format!("F{index}"),
            values: (0..*count).map(|value| format!("v{value}")).collect(),
            invalid: vec![],
        };
        counts.iter().enumerate().map(factor).collect()
    }

    fn rule(choices: &[(usize, usize)]) -> Vec<Choice> {
        let choice = |(factor, value): &(usize, usize)| Choice {
            factor: format!("F{factor}"),
            value: format!("v{value}"),
        };
        choices.iter().map(choice).collect()
    }

    #[test]
    fn every_pair_that_can_be_is_covered_by_few_rows() {
        let rules = [
            rule(&[(0, 0), (1, 1)]),
            rule(&[(0, 1), (2, 0), (3, 1)]),
            rule(&[(1, 0), (2, 1)]),
        ];
        for (counts, rules, most) in [
            (&[3, 3, 3, 3][..], &[][..], 11),
            (&[2; 10], &[], 10),
            (&[4, 3, 2, 5, 2], &[], 23),
            (&[2, 2, 3, 2], &rules, 9),
        ] {
            let factors = factors(counts);
            let plan = Plan::new(&factors, rules).unwrap();
            let (rows, never) = plan.pairs();
            assert!(rows.len() <= most, "{counts:?}: {} rows", rows.len());
            // Compared with what is found by trying out everything.
            let mut every = vec![vec![]];
            for count in counts {
                every = every
                    .iter()
                    .flat_map(|row: &Partial| {
                        (0..*count).map(|value| [&row[..], &[Some(value)]].concat())
                    })
                    .collect();
            }
            every.retain(|row| plan.allows(row));
            let rows: Vec<Partial> = rows
                .into_iter()
                .map(|row| row.into_iter().map(Some).collect())
                .collect();
            assert!(rows.iter().all(|row| every.contains(row)));
            for (first, one) in counts.iter().enumerate() {
                for (second, other) in counts.iter().enumerate().skip(first + 1) {
                    for pair in
                        (0..*one).flat_map(|a| (0..*other).map(move |b| [(first, a), (second, b)]))
                    {
                        let possible = every.iter().any(|row| has(row, &pair));
                        assert_eq!(rows.iter().any(|row| has(row, &pair)), possible, "{pair:?}");
                        assert_eq!(never.contains(&pair), !possible);
                    }
                }
            }
            if every.len() <= MOST_ROWS {
                assert_eq!(plan.all().unwrap().len(), every.len());
            }
        }
    }

    #[test]
    fn the_largest_table_does_not_take_long() {
        let start = std::time::Instant::now();
        let factors = factors(&[MOST_VALUES; MOST_FACTORS]);
        let result = combinations(&factors, &[rule(&[(0, 0), (1, 0)])], Cover::Pairs);
        // Either a table or advice, but soon.
        println!(
            "{} rows, {:?}",
            result.map_or(0, |table| table.table.lines().count()),
            start.elapsed()
        );
        assert!(start.elapsed().as_secs() < 60);
    }

    #[test]
    fn wrong_values_stand_alone_and_mistakes_are_explained() {
        let mut two = factors(&[2, 2]);
        two[0].invalid = vec!["x|y".into()];
        let rules = [rule(&[(0, 0), (1, 0)])];
        let table = combinations(&two, &rules, Cover::All).unwrap();
        assert_eq!(
            table.table,
            "| STT | F0 | F1 | Loại |\n|---|---|---|---|\n| 1 | v0 | v1 | Hợp lệ |\n| 2 | v1 | v0 | Hợp lệ |\n| 3 | v1 | v1 | Hợp lệ |\n| 4 | x\\|y | v1 | Không hợp lệ |\n"
        );
        assert!(
            combinations(&factors(&[2; 9]), &[], Cover::All)
                .unwrap_err()
                .contains("pairs")
        );
        assert!(combinations(&two, &[rule(&[(0, 0), (1, 7)])], Cover::All).is_err());
        let none: Vec<_> = (0..4).map(|at| rule(&[(0, at / 2), (1, at % 2)])).collect();
        for cover in [Cover::All, Cover::Pairs] {
            assert!(
                combinations(&two, &none, cover)
                    .unwrap_err()
                    .contains("impossible")
            );
        }
    }
}
