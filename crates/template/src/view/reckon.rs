//! Works out simple formulas: conditions for the look of cells, and results that a file does not have.

use std::{cell::RefCell, cmp::Ordering, collections::HashMap};

use crate::xlsx::formula::{Line, MAX_ROW, Reference, Token, tokens};

/// Formulas that need the results of others go at most this far.
const DEEPEST: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Error,
}

/// What stands in a cell.
#[derive(Clone, Debug)]
pub enum Slot {
    Known(Value),
    /// A formula without a result.
    Open(String),
}

/// The column and the row of a cell, from 1.
type Place = (u32, u32);

/// The cells of all sheets.
#[derive(Default)]
pub struct Values {
    /// By the name of the sheet in small letters.
    pub sheets: HashMap<String, HashMap<Place, Slot>>,
    /// Results so far. Nothing stands for a formula that is not understood, or that is worked out right now.
    found: RefCell<HashMap<(String, Place), Option<Value>>>,
}

impl Values {
    /// What a cell shows. Nothing if its formula is not understood here.
    pub fn of(&self, sheet: &str, place: Place) -> Option<Value> {
        self.at(sheet, place, 0)
    }

    /// The cells that a formula names, in their order. Charts are made of them.
    pub fn named(&self, formula: &str, most: usize) -> Vec<Value> {
        let mut found = Vec::new();
        for token in tokens(formula) {
            let Token::Reference(Reference {
                sheet: Some(sheet),
                from: Some(from),
                to,
            }) = token
            else {
                continue;
            };
            let (sheet, to) = (sheet.to_lowercase(), to.unwrap_or(from));
            let ends = [from.column, to.column, from.row, to.row].map(|end| end.map(|end| end.at));
            let [Some(left), Some(right), Some(top), Some(bottom)] = ends else {
                continue;
            };
            let places =
                (top..=bottom).flat_map(|row| (left..=right).map(move |column| (column, row)));
            let room = most.saturating_sub(found.len());
            let values = places.map(|place| self.of(&sheet, place).unwrap_or(Value::Empty));
            found.extend(values.take(room));
        }
        found
    }

    fn at(&self, sheet: &str, place: Place, depth: usize) -> Option<Value> {
        let formula = match self.sheets.get(sheet)?.get(&place) {
            None => return Some(Value::Empty),
            Some(Slot::Known(value)) => return Some(value.clone()),
            Some(Slot::Open(formula)) => formula,
        };
        let key = (sheet.to_string(), place);
        if let Some(found) = self.found.borrow().get(&key) {
            return found.clone();
        }
        if depth >= DEEPEST {
            return None;
        }
        self.found.borrow_mut().insert(key.clone(), None);
        let found = self.work_out(sheet, place, formula, (0, 0), depth + 1);
        self.found.borrow_mut().insert(key, found.clone());
        found
    }

    /// The result of a formula. `shift` tells how far the cell is from the one that the formula is written for.
    pub fn work_out(
        &self,
        sheet: &str,
        place: Place,
        formula: &str,
        shift: (i64, i64),
        depth: usize,
    ) -> Option<Value> {
        let mut work = Work {
            values: self,
            sheet,
            place,
            shift,
            depth,
            signs: signs(formula.trim_start_matches('='))?,
            next: 0,
        };
        let result = work.compared()?;
        (work.next == work.signs.len()).then(|| result.one())
    }
}

impl Value {
    fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true)) || matches!(self, Self::Number(number) if *number != 0.0)
    }

    fn number(&self) -> Option<f64> {
        match self {
            Self::Empty => Some(0.0),
            Self::Number(number) => Some(*number),
            Self::Bool(is) => Some(f64::from(u8::from(*is))),
            Self::Text(text) => text.trim().parse().ok(),
            Self::Error => None,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Number(number) => number.to_string(),
            Self::Text(text) => text.clone(),
            Self::Bool(is) => if *is { "TRUE" } else { "FALSE" }.into(),
            Self::Error => "#VALUE!".into(),
        }
    }

    /// As Excel sorts them: numbers, then texts, then whether something is true.
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        let rank = |value: &Self| match value {
            Self::Text(_) => 1,
            Self::Bool(_) => 2,
            _ => 0,
        };
        Some(match (self, other) {
            (Self::Error, _) | (_, Self::Error) => return None,
            (Self::Text(one), Self::Text(other)) => one.to_lowercase().cmp(&other.to_lowercase()),
            (Self::Empty, Self::Text(text)) => "".cmp(text),
            (Self::Text(text), Self::Empty) => text[..].cmp(""),
            (one, other) if rank(one) != rank(other) => rank(one).cmp(&rank(other)),
            (one, other) => one.number()?.partial_cmp(&other.number()?)?,
        })
    }
}

/// A value, or those of an area.
#[derive(Clone, Debug)]
enum Operand {
    One(Value),
    Many(Vec<Value>, Place),
}

impl Operand {
    fn one(self) -> Value {
        match self {
            Self::One(value) => value,
            Self::Many(values, _) => values.into_iter().next().unwrap_or(Value::Empty),
        }
    }

    fn all(self) -> Vec<Value> {
        match self {
            Self::One(value) => vec![value],
            Self::Many(values, _) => values,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Sign {
    Cells(Reference),
    Text(String),
    Number(f64),
    Name(String),
    Mark(char),
    /// `<=`, `>=` and `<>`.
    Pair(&'static str),
}

/// The parts of a formula. Nothing if it has something that is not known here.
fn signs(formula: &str) -> Option<Vec<Sign>> {
    let mut signs = Vec::new();
    for token in tokens(formula) {
        let mut rest = match token {
            Token::Reference(reference) => {
                signs.push(Sign::Cells(reference));
                continue;
            }
            Token::Quoted(text) => {
                signs.push(Sign::Text(text.replace("\"\"", "\"")));
                continue;
            }
            Token::Other(text) => text.trim_start(),
        };
        while let Some(first) = rest.chars().next() {
            let pair = ["<=", ">=", "<>"].into_iter();
            let length = if let Some(pair) = pair.clone().find(|pair| rest.starts_with(pair)) {
                signs.push(Sign::Pair(pair));
                2
            } else if first.is_ascii_digit() || first == '.' {
                let end = rest.find(|char: char| !char.is_ascii_digit() && char != '.');
                let end = end.unwrap_or(rest.len());
                signs.push(Sign::Number(rest[..end].parse().ok()?));
                end
            } else if first.is_alphabetic() || first == '_' {
                let end = rest.find(|char: char| !char.is_alphanumeric() && !"._".contains(char));
                let end = end.unwrap_or(rest.len());
                // Newer functions have their own mark in the file.
                let name = rest[..end].trim_start_matches("_xlfn.");
                signs.push(Sign::Name(name.to_uppercase()));
                end
            } else if "+-*/&=<>(),;%".contains(first) {
                signs.push(Sign::Mark(first));
                1
            } else {
                return None;
            };
            rest = rest[length..].trim_start();
        }
    }
    Some(signs)
}

struct Work<'v> {
    values: &'v Values,
    sheet: &'v str,
    place: Place,
    shift: (i64, i64),
    depth: usize,
    signs: Vec<Sign>,
    next: usize,
}

impl Work<'_> {
    fn eat(&mut self, sign: &Sign) -> bool {
        let is = self.signs.get(self.next) == Some(sign);
        self.next += usize::from(is);
        is
    }

    fn one_of(&mut self, marks: &str) -> Option<char> {
        marks.chars().find(|&mark| self.eat(&Sign::Mark(mark)))
    }

    fn compared(&mut self) -> Option<Operand> {
        let mut left = self.joined()?;
        loop {
            let pair = ["<=", ">=", "<>"].into_iter();
            let pair = pair.map(Sign::Pair).find(|pair| self.eat(pair));
            let mark = if pair.is_none() {
                self.one_of("=<>")
            } else {
                None
            };
            if pair.is_none() && mark.is_none() {
                return Some(left);
            }
            let right = self.joined()?.one();
            let order = left.one().compare(&right);
            left = Operand::One(order.map_or(Value::Error, |order| {
                Value::Bool(match (pair, mark) {
                    (Some(Sign::Pair("<=")), _) => order.is_le(),
                    (Some(Sign::Pair(">=")), _) => order.is_ge(),
                    (Some(_), _) => order.is_ne(),
                    (_, Some('<')) => order.is_lt(),
                    (_, Some('>')) => order.is_gt(),
                    _ => order.is_eq(),
                })
            }));
        }
    }

    fn joined(&mut self) -> Option<Operand> {
        let mut left = self.sum()?;
        while self.one_of("&").is_some() {
            let right = self.sum()?.one().text();
            left = Operand::One(Value::Text(left.one().text() + &right));
        }
        Some(left)
    }

    fn sum(&mut self) -> Option<Operand> {
        let mut left = self.product()?;
        while let Some(mark) = self.one_of("+-") {
            let right = self.product()?;
            left = counted(left, right, |one, other| match mark {
                '+' => one + other,
                _ => one - other,
            });
        }
        Some(left)
    }

    fn product(&mut self) -> Option<Operand> {
        let mut left = self.single()?;
        while let Some(mark) = self.one_of("*/") {
            let right = self.single()?;
            left = counted(left, right, |one, other| match mark {
                '*' => one * other,
                _ => one / other,
            });
        }
        Some(left)
    }

    fn single(&mut self) -> Option<Operand> {
        let sign = self.signs.get(self.next)?.clone();
        self.next += 1;
        let mut found = match sign {
            Sign::Number(number) => Operand::One(Value::Number(number)),
            Sign::Text(text) => Operand::One(Value::Text(text)),
            Sign::Cells(reference) => self.cells(&reference)?,
            Sign::Mark('+') => self.single()?,
            Sign::Mark('-') => {
                let zero = Operand::One(Value::Number(0.0));
                counted(zero, self.single()?, |zero, number| zero - number)
            }
            Sign::Mark('(') => {
                let inside = self.compared()?;
                if !self.eat(&Sign::Mark(')')) {
                    return None;
                }
                inside
            }
            Sign::Name(name) if self.eat(&Sign::Mark('(')) => {
                let mut inside = Vec::new();
                while !self.eat(&Sign::Mark(')')) {
                    // An argument can be left out.
                    if self.one_of(",;").is_some() {
                        continue;
                    }
                    inside.push(self.compared()?);
                }
                Operand::One(self.function(&name, inside)?)
            }
            Sign::Name(name) => Operand::One(match &name[..] {
                "TRUE" => Value::Bool(true),
                "FALSE" => Value::Bool(false),
                _ => return None,
            }),
            _ => return None,
        };
        while self.one_of("%").is_some() {
            let hundred = Operand::One(Value::Number(100.0));
            found = counted(found, hundred, |number, hundred| number / hundred);
        }
        Some(found)
    }

    fn cells(&self, reference: &Reference) -> Option<Operand> {
        let from = reference.from?;
        let to = reference.to.unwrap_or(from);
        let moved = |line: Option<Line>, by: i64, whole: u32| {
            let Some(line) = line else { return Some(whole) };
            let by = if line.fixed { 0 } else { by };
            u32::try_from(i64::from(line.at) + by).ok()
        };
        let left = moved(from.column, self.shift.0, 1)?;
        let top = moved(from.row, self.shift.1, 1)?;
        let right = moved(to.column, self.shift.0, u32::MAX)?;
        let bottom = moved(to.row, self.shift.1, MAX_ROW)?;
        let named = reference.sheet.as_ref().map(|sheet| sheet.to_lowercase());
        let sheet = named.as_deref().unwrap_or(self.sheet);
        if (left, top) == (right, bottom) {
            return Some(Operand::One(self.values.at(
                sheet,
                (left, top),
                self.depth,
            )?));
        }
        // Only cells that the file has. All others are empty.
        let cells = self.values.sheets.get(sheet)?;
        let mut places: Vec<Place> = cells
            .keys()
            .copied()
            .filter(|(column, row)| (left..=right).contains(column) && (top..=bottom).contains(row))
            .collect();
        places.sort_by_key(|&(column, row)| (row, column));
        let values = places.into_iter();
        let values = values.map(|place| self.values.at(sheet, place, self.depth));
        Some(Operand::Many(values.collect::<Option<_>>()?, (left, top)))
    }

    fn function(&self, name: &str, inside: Vec<Operand>) -> Option<Value> {
        let count = inside.len();
        let is = |is: bool| Some(Value::Bool(is));
        let number = |number: f64| Some(Value::Number(number));
        let length = |count: usize| number(count as f64);
        let one = |at: usize| inside.get(at).cloned().map(Operand::one);
        let text = |at: usize| Some(one(at)?.text());
        let amount = |at: usize| one(at)?.number();
        // Texts between numbers do not count.
        let numbers = |from: usize| {
            let values = inside.iter().skip(from).cloned().flat_map(Operand::all);
            values.filter_map(|value| match value {
                Value::Number(number) => Some(number),
                _ => None,
            })
        };
        let all = || inside.iter().cloned().flat_map(Operand::all);
        let filled = || all().filter(|value| *value != Value::Empty);
        let chars = |text: &str, from: usize, count: usize| {
            Some(Value::Text(text.chars().skip(from).take(count).collect()))
        };
        match name {
            "TRUE" => is(true),
            "FALSE" => is(false),
            "AND" => is(filled().all(|value| value.is_true())),
            "OR" => is(filled().any(|value| value.is_true())),
            "NOT" => is(!one(0)?.is_true()),
            "IF" => match one(0)? {
                Value::Error => Some(Value::Error),
                value if value.is_true() => one(1),
                _ => Some(one(2).unwrap_or(Value::Bool(false))),
            },
            "IFERROR" | "IFNA" => match one(0)? {
                Value::Error => one(1),
                value => Some(value),
            },
            "ISBLANK" => is(one(0)? == Value::Empty),
            "ISNUMBER" => is(matches!(one(0)?, Value::Number(_))),
            "ISTEXT" => is(matches!(one(0)?, Value::Text(_))),
            "ISERROR" | "ISERR" | "ISNA" => is(one(0)? == Value::Error),
            "LEN" => length(text(0)?.chars().count()),
            "TRIM" => Some(Value::Text(
                text(0)?.split_whitespace().collect::<Vec<_>>().join(" "),
            )),
            "UPPER" => Some(Value::Text(text(0)?.to_uppercase())),
            "LOWER" => Some(Value::Text(text(0)?.to_lowercase())),
            "LEFT" => chars(&text(0)?, 0, amount(1).unwrap_or(1.0) as usize),
            "RIGHT" => {
                let text = text(0)?;
                let count = amount(1).unwrap_or(1.0) as usize;
                chars(&text, text.chars().count().saturating_sub(count), count)
            }
            "MID" => chars(&text(0)?, amount(1)? as usize - 1, amount(2)? as usize),
            "CONCATENATE" | "CONCAT" => {
                Some(Value::Text(all().map(|value| value.text()).collect()))
            }
            "EXACT" => is(text(0)? == text(1)?),
            "SEARCH" | "FIND" => {
                let (mut wanted, mut text) = (text(0)?, text(1)?);
                if name == "SEARCH" {
                    (wanted, text) = (wanted.to_lowercase(), text.to_lowercase());
                }
                let at = text.find(&wanted);
                let at = at.map(|at| text[..at].chars().count() as f64 + 1.0);
                Some(at.map_or(Value::Error, Value::Number))
            }
            "ROW" | "COLUMN" => {
                let place = match inside.first() {
                    None => self.place,
                    Some(Operand::Many(_, place)) => *place,
                    Some(Operand::One(_)) => return None,
                };
                number(f64::from(if name == "ROW" { place.1 } else { place.0 }))
            }
            "MOD" => {
                let (one, other) = (amount(0)?, amount(1)?);
                let rest = one - other * (one / other).floor();
                Some(if other == 0.0 {
                    Value::Error
                } else {
                    Value::Number(rest)
                })
            }
            "ABS" => number(amount(0)?.abs()),
            "INT" => number(amount(0)?.floor()),
            "ROUND" => {
                let ten = 10_f64.powf(amount(1).unwrap_or(0.0));
                number((amount(0)? * ten).round() / ten)
            }
            "SUM" => number(numbers(0).sum()),
            "SUBTOTAL" => match amount(0)? as u32 % 100 {
                9 => number(numbers(1).sum()),
                2 => length(numbers(1).count()),
                3 => length(filled().count() - 1),
                _ => None,
            },
            "MAX" => number(numbers(0).reduce(f64::max).unwrap_or(0.0)),
            "MIN" => number(numbers(0).reduce(f64::min).unwrap_or(0.0)),
            "AVERAGE" => {
                let count = numbers(0).count();
                let whole: f64 = numbers(0).sum();
                Some(if count == 0 {
                    Value::Error
                } else {
                    Value::Number(whole / count as f64)
                })
            }
            "COUNT" => length(numbers(0).count()),
            "COUNTA" => length(filled().count()),
            "COUNTIF" if count == 2 => {
                let wanted = Wanted::new(&one(1)?);
                length(
                    inside[0]
                        .clone()
                        .all()
                        .iter()
                        .filter(|value| wanted.fits(value))
                        .count(),
                )
            }
            "HYPERLINK" => one(1).or(one(0)),
            _ => None,
        }
    }
}

fn counted(left: Operand, right: Operand, how: impl Fn(f64, f64) -> f64) -> Operand {
    let result = left.one().number().zip(right.one().number());
    let result = result.map(|(left, right)| how(left, right));
    let result = result.filter(|result| result.is_finite());
    Operand::One(result.map_or(Value::Error, Value::Number))
}

/// What `COUNTIF` looks for, such as `Pass`, `>=5` or `*error*`.
struct Wanted {
    sign: &'static str,
    value: Value,
}

impl Wanted {
    fn new(value: &Value) -> Self {
        let Value::Text(text) = value else {
            return Self {
                sign: "=",
                value: value.clone(),
            };
        };
        let mut known = ["<=", ">=", "<>", "=", "<", ">"].into_iter();
        let sign = known.find(|sign| text.starts_with(sign));
        let rest = &text[sign.map_or(0, str::len)..];
        let number = rest.parse().map(Value::Number);
        Self {
            sign: sign.unwrap_or("="),
            value: number.unwrap_or_else(|_| Value::Text(rest.into())),
        }
    }

    fn fits(&self, value: &Value) -> bool {
        let order = match (&self.value, value) {
            (Value::Text(wanted), Value::Text(text)) if wanted.contains(['*', '?']) => {
                let wanted: Vec<char> = wanted.to_lowercase().chars().collect();
                let text: Vec<char> = text.to_lowercase().chars().collect();
                return like(&wanted, &text) == (self.sign == "=");
            }
            (Value::Text(_), Value::Number(_) | Value::Bool(_)) => None,
            (Value::Number(_), Value::Empty) => None,
            (wanted, value) => value.compare(wanted),
        };
        let Some(order) = order else {
            return self.sign == "<>";
        };
        match self.sign {
            "<=" => order.is_le(),
            ">=" => order.is_ge(),
            "<>" => order.is_ne(),
            "<" => order.is_lt(),
            ">" => order.is_gt(),
            _ => order.is_eq(),
        }
    }
}

fn like(wanted: &[char], text: &[char]) -> bool {
    match (wanted.split_first(), text.split_first()) {
        (None, None) => true,
        (Some(('*', rest)), _) if like(rest, text) => true,
        (Some(('*', _)), Some((_, left))) => like(wanted, left),
        (Some((one, rest)), Some((char, left))) if *one == '?' || one == char => like(rest, left),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> Values {
        let known = |value: Value| Slot::Known(value);
        let text = |text: &str| known(Value::Text(text.into()));
        let main = [
            ((1, 1), text("Pass")),
            ((1, 2), text("fail")),
            ((1, 3), text("Pass")),
            ((2, 1), known(Value::Number(3.0))),
            ((2, 2), known(Value::Number(4.5))),
            ((3, 1), Slot::Open("SUM(B1:B2)*2".into())),
            ((3, 2), Slot::Open("C3+1".into())),
            ((3, 3), Slot::Open("C2+1".into())),
        ];
        let other = [(
            (1, 1),
            Slot::Open("COUNTIF('Kết quả'!$A$1:$A$9,\"Pass\")".into()),
        )];
        let mut values = Values::default();
        values.sheets.insert("kết quả".into(), main.into());
        values.sheets.insert("tổng hợp".into(), other.into());
        values
    }

    fn result(formula: &str) -> Option<Value> {
        values().work_out("kết quả", (1, 2), formula, (0, 0), 0)
    }

    #[test]
    fn simple_formulas_have_results() {
        let number = |number: f64| Some(Value::Number(number));
        let is = |is: bool| Some(Value::Bool(is));
        for (formula, wanted) in [
            ("1+2*3", number(7.0)),
            ("-(2+3)%", number(-0.05)),
            ("A1=\"PASS\"", is(true)),
            ("$A2<>\"Pass\"", is(true)),
            ("AND(A1=\"Pass\",B2>=4.5)", is(true)),
            ("ISNUMBER(SEARCH(\"AI\",A2))", is(true)),
            ("LEN(TRIM(D9))=0", is(true)),
            ("MOD(ROW(),2)=0", is(true)),
            ("COUNTIF(A1:A3,\"p*\")", number(2.0)),
            ("COUNTIF(B1:B9,\">3\")", number(1.0)),
            ("COUNTA(A:A)", number(3.0)),
            ("IF(B1>5,\"nhiều\",\"ít\")", Some(Value::Text("ít".into()))),
            ("IFERROR(1/0,0)", number(0.0)),
            ("C1", number(15.0)),
            ("\"Có \"&C1&\" lỗi\"", Some(Value::Text("Có 15 lỗi".into()))),
            ("VLOOKUP(A1,B:C,2)", None),
            ("Tên", None),
        ] {
            assert_eq!(result(formula), wanted, "{formula}");
        }
    }

    #[test]
    fn results_come_from_other_sheets_but_not_from_circles() {
        let values = values();
        assert_eq!(values.of("tổng hợp", (1, 1)), Some(Value::Number(2.0)));
        assert_eq!(values.of("kết quả", (3, 2)), None);
        assert_eq!(values.of("kết quả", (9, 9)), Some(Value::Empty));
    }

    #[test]
    fn a_chart_gets_the_cells_that_it_names() {
        let values = values();
        let named = |formula: &str, most: usize| {
            let named = values.named(formula, most).into_iter();
            named.map(|value| value.text()).collect::<Vec<_>>()
        };
        assert_eq!(named("'Kết quả'!$B$1:$C$2", 9), ["3", "15", "4.5", ""]);
        assert_eq!(
            named("('Kết quả'!$A$1,'Kết quả'!$A$2)", 9),
            ["Pass", "fail"]
        );
        assert_eq!(named("'Kết quả'!$A$1:$A$3", 2).len(), 2);
        assert!(named("Tên", 9).is_empty());
    }

    #[test]
    fn a_condition_goes_along_with_its_cell() {
        let values = values();
        let result = |row: u32| {
            let shift = (0, i64::from(row) - 1);
            values.work_out("kết quả", (2, row), "$A1=\"Pass\"", shift, 0)
        };
        assert_eq!(result(1), Some(Value::Bool(true)));
        assert_eq!(result(2), Some(Value::Bool(false)));
    }
}
