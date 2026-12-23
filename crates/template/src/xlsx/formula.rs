//! References to cells, alone and inside formulas.

use std::fmt::{self, Display, Write};

pub const MAX_ROW: u32 = 1 << 20;
const MAX_COLUMN: u32 = 1 << 14;

/// Column number from 1 → "A", "AB"...
pub fn column_name(mut column: u32) -> String {
    let mut letters = Vec::new();
    while column > 0 {
        letters.push(char::from(b'A' + ((column - 1) % 26) as u8));
        column = (column - 1) / 26;
    }
    letters.iter().rev().collect()
}

fn column_number(letters: &str) -> Option<u32> {
    let mut number = 0;
    for letter in letters.bytes() {
        number = number * 26 + u32::from(letter.to_ascii_uppercase() - b'A') + 1;
        if number > MAX_COLUMN {
            return None;
        }
    }
    (number > 0).then_some(number)
}

/// The row or column of a reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub at: u32,
    /// Written with "$": copies of the formula keep pointing to the same place.
    pub fixed: bool,
}

/// One corner of a reference. Whole columns such as B:D have no row, whole rows have no column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub column: Option<Line>,
    pub row: Option<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// Name of the sheet when the formula names one. "A:B" means all sheets from A to B.
    pub sheet: Option<String>,
    /// Missing when a sheet name is followed by something else, such as a defined name.
    pub from: Option<Corner>,
    pub to: Option<Corner>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token<'f> {
    Reference(Reference),
    /// Text between quotes, still escaped.
    Quoted(&'f str),
    Other(&'f str),
}

/// Splits a formula. Putting the tokens back together gives an equivalent formula.
pub fn tokens(formula: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    // Where the text starts that is not part of a token yet.
    let mut plain = 0;
    while let Some(first) = formula[at..].chars().next() {
        let rest = &formula[at..];
        let (token, length) = match first {
            '"' => match quoted_length(rest, '"') {
                Some(length) => (Some(Token::Quoted(&rest[1..length - 1])), length),
                None => (None, rest.len()),
            },
            // Errors: #REF!, #DIV/0!
            '#' => (
                None,
                1 + rest[1..]
                    .find(|char: char| !is_error(char))
                    .unwrap_or(rest.len() - 1),
            ),
            _ => match reference(rest) {
                Ok((reference, length)) => (Some(Token::Reference(reference)), length),
                Err(length) => (None, length),
            },
        };
        if let Some(token) = token {
            if plain < at {
                out.push(Token::Other(&formula[plain..at]));
            }
            out.push(token);
            plain = at + length;
        }
        at += length;
    }
    if plain < formula.len() {
        out.push(Token::Other(&formula[plain..]));
    }
    out
}

fn is_error(char: char) -> bool {
    char.is_ascii_uppercase() || matches!(char, '/' | '0' | '!' | '?')
}

/// Changes the references of a formula. A reference that has nothing left to point to becomes #REF!.
pub fn edit(formula: &str, mut change: impl FnMut(Reference) -> Option<Reference>) -> String {
    let mut out = String::new();
    for token in tokens(formula) {
        let written = match token {
            Token::Reference(reference) => match change(reference) {
                Some(reference) => write!(out, "{reference}"),
                None => write!(out, "#REF!"),
            },
            // HYPERLINK("#'Test case'!A1") leads to another sheet.
            Token::Quoted(text) if text.starts_with('#') => match tokens(&text[1..]).as_slice() {
                [Token::Reference(target)] => match change(target.clone()) {
                    Some(target) => write!(out, "\"#{target}\""),
                    None => write!(out, "\"#REF!\""),
                },
                _ => write!(out, "\"{text}\""),
            },
            Token::Quoted(text) => write!(out, "\"{text}\""),
            Token::Other(text) => write!(out, "{text}"),
        };
        written.expect("writing to a string cannot fail");
    }
    out
}

/// Changes the texts between quotes.
pub fn edit_texts(formula: &str, mut change: impl FnMut(&str) -> String) -> String {
    /// Excel does not accept longer texts in formulas.
    const LONGEST: usize = 255;
    let mut out = String::new();
    for token in tokens(formula) {
        let written = match token {
            Token::Reference(reference) => write!(out, "{reference}"),
            Token::Other(text) => write!(out, "{text}"),
            Token::Quoted(text) => {
                let text: Vec<char> = change(&text.replace("\"\"", "\"")).chars().collect();
                let pieces: Vec<String> = text
                    .chunks(LONGEST)
                    .map(|piece| piece.iter().collect::<String>().replace('"', "\"\""))
                    .collect();
                write!(out, "\"{}\"", pieces.join("\"&\""))
            }
        };
        written.expect("writing to a string cannot fail");
    }
    out
}

/// The formula as it would be after copying it to another cell.
pub fn copy_to(formula: &str, rows: i64, columns: i64) -> String {
    edit(formula, |mut reference| {
        for corner in [&mut reference.from, &mut reference.to]
            .into_iter()
            .flatten()
        {
            for (line, by, max) in [
                (&mut corner.row, rows, MAX_ROW),
                (&mut corner.column, columns, MAX_COLUMN),
            ] {
                if let Some(line) = line.as_mut().filter(|line| !line.fixed) {
                    line.at = moved(line.at, by, max)?;
                }
            }
        }
        Some(reference)
    })
}

/// A row or column number after moving it, unless it leaves the sheet.
pub fn moved(at: u32, by: i64, max: u32) -> Option<u32> {
    u32::try_from(i64::from(at) + by)
        .ok()
        .filter(|at| (1..=max).contains(at))
}

/// Reads a reference at the start of the text, or returns how much of the text to skip.
fn reference(text: &str) -> Result<(Reference, usize), usize> {
    let (sheet, start) = match sheet_prefix(text) {
        // Cells of other workbooks.
        Some((sheet, length)) if sheet.contains('[') => {
            return Err(length + area(&text[length..]).map_or(0, |(_, _, length)| length));
        }
        Some((sheet, length)) => (Some(sheet), length),
        None => (None, 0),
    };
    match area(&text[start..]) {
        Some((from, to, length)) => Ok((
            Reference {
                sheet,
                from: Some(from),
                to,
            },
            start + length,
        )),
        None if start > 0 => Ok((
            Reference {
                sheet,
                from: None,
                to: None,
            },
            start,
        )),
        None => Err(word_length(text).max(text.chars().next().map_or(0, char::len_utf8))),
    }
}

/// "Sheet1!", "'Test case'!" or "Sheet1:Sheet3!".
fn sheet_prefix(text: &str) -> Option<(String, usize)> {
    if text.starts_with('\'') {
        let length = quoted_length(text, '\'')?;
        return text[length..]
            .starts_with('!')
            .then(|| (text[1..length - 1].replace("''", "'"), length + 1));
    }
    let mut length = word_length(text);
    if length > 0 && text[length..].starts_with(':') {
        let second = word_length(&text[length + 1..]);
        if second > 0 && text[length + 1 + second..].starts_with('!') {
            length += 1 + second;
        }
    }
    (length > 0 && text[length..].starts_with('!'))
        .then(|| (text[..length].to_string(), length + 1))
}

fn area(text: &str) -> Option<(Corner, Option<Corner>, usize)> {
    let length = word_length(text);
    let (word, rest) = text.split_at(length);
    let from = corner(word)?;
    let whole = from.column.is_none() || from.row.is_none();
    if let Some(after) = rest.strip_prefix(':') {
        let second = word_length(after);
        if let Some(to) = corner(&after[..second])
            && (to.column.is_some(), to.row.is_some())
                == (from.column.is_some(), from.row.is_some())
            && !after[second..].starts_with(['(', '!'])
        {
            return Some((from, Some(to), length + 1 + second));
        }
    }
    // A number or a name alone is not a reference, and LOG10( is a function.
    (!whole && !rest.starts_with('(')).then_some((from, None, length))
}

/// Reads "B5", "$B$5", "B" or "5".
pub fn corner(word: &str) -> Option<Corner> {
    /// The letters or digits at the start, and whether they are fixed. Called for every cell again and again,
    /// so this is not a regular expression.
    fn line<'w>(rest: &mut &'w str, most: usize, is: fn(&u8) -> bool) -> Option<(&'w str, bool)> {
        let name = rest.strip_prefix('$').unwrap_or(rest);
        let length = name.bytes().take_while(is).count();
        if !(1..=most).contains(&length) {
            return None;
        }
        let fixed = name.len() < rest.len();
        let (name, after) = name.split_at(length);
        *rest = after;
        Some((name, fixed))
    }
    let mut rest = word;
    let column = match line(&mut rest, 3, u8::is_ascii_alphabetic) {
        Some((letters, fixed)) => Some(Line {
            at: column_number(letters)?,
            fixed,
        }),
        None => None,
    };
    let row = match line(&mut rest, 7, u8::is_ascii_digit) {
        Some((digits, fixed)) => {
            let row = digits.parse().ok();
            Some(Line {
                at: row.filter(|row| (1..=MAX_ROW).contains(row))?,
                fixed,
            })
        }
        None => None,
    };
    (rest.is_empty() && (column.is_some() || row.is_some())).then_some(Corner { column, row })
}

/// A block of cells such as A5:H9. Whole columns have no rows, whole rows have no columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub columns: Option<(u32, u32)>,
    pub rows: Option<(u32, u32)>,
}

impl Area {
    pub fn parse(text: &str) -> Option<Self> {
        let (from, to) = text.split_once(':').unwrap_or((text, text));
        let (from, to) = (corner(from)?, corner(to)?);
        let pair = |a: Option<Line>, b: Option<Line>| Some((a?.at.min(b?.at), a?.at.max(b?.at)));
        Some(Self {
            columns: pair(from.column, to.column),
            rows: pair(from.row, to.row),
        })
    }

    /// Whole columns count as all rows.
    pub fn all_rows(&self) -> (u32, u32) {
        self.rows.unwrap_or((1, MAX_ROW))
    }

    pub fn with_rows(self, from: u32, to: u32) -> Self {
        Self {
            rows: self.rows.map(|_| (from, to)),
            ..self
        }
    }

    /// The same columns, from one row to another.
    pub fn at_rows(self, from: u32, to: u32) -> Self {
        Self {
            rows: Some((from, to)),
            ..self
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let meet = |a: Option<(u32, u32)>, b: Option<(u32, u32)>| match (a, b) {
            (Some((a, b)), Some((c, d))) => a <= d && c <= b,
            _ => true,
        };
        meet(self.columns, other.columns) && meet(self.rows, other.rows)
    }

    pub fn contains(&self, column: u32, row: u32) -> bool {
        let within = |range: Option<(u32, u32)>, at| {
            range.is_none_or(|(from, to)| (from..=to).contains(&at))
        };
        within(self.columns, column) && within(self.rows, row)
    }

    pub fn is_single(&self) -> bool {
        let one = |range: Option<(u32, u32)>| range.is_some_and(|(from, to)| from == to);
        one(self.columns) && one(self.rows)
    }
}

impl Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let corner = |column: Option<u32>, row: Option<u32>| {
            let row = row.map_or(String::new(), |row| row.to_string());
            column.map_or(String::new(), column_name) + &row
        };
        let (left, right) = self.columns.unzip();
        let (top, bottom) = self.rows.unzip();
        write!(f, "{}", corner(left, top))?;
        if self.is_single() {
            return Ok(());
        }
        write!(f, ":{}", corner(right, bottom))
    }
}

/// Length of a name, number, table column or unquoted reference at the start of the text.
fn word_length(text: &str) -> usize {
    // References to other workbooks: [1]Sheet1!A1
    let book = if text.starts_with('[') {
        bracket_length(text)
    } else {
        0
    };
    let end = text[book..].find(|char: char| {
        !(char.is_alphanumeric() || matches!(char, '_' | '.' | '$' | '\\' | '?'))
    });
    end.map_or(text.len(), |end| book + end)
}

/// Length of a quoted text, in which doubled quotes stand for one.
fn quoted_length(text: &str, quote: char) -> Option<usize> {
    let mut at = 1;
    loop {
        at += text[at..].find(quote)? + 1;
        if !text[at..].starts_with(quote) {
            return Some(at);
        }
        at += 1;
    }
}

/// Length of text in nested brackets, in which an apostrophe escapes the next character.
fn bracket_length(text: &str) -> usize {
    let mut depth = 0;
    let mut chars = text.char_indices();
    while let Some((at, char)) = chars.next() {
        match char {
            '\'' => drop(chars.next()),
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at + char.len_utf8();
        }
    }
    text.len()
}

impl Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", if self.fixed { "$" } else { "" }, self.at)
    }
}

impl Display for Corner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(column) = self.column {
            write!(
                f,
                "{}{}",
                if column.fixed { "$" } else { "" },
                column_name(column.at)
            )?;
        }
        self.row.map_or(Ok(()), |row| write!(f, "{row}"))
    }
}

impl Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(sheet) = &self.sheet {
            write!(f, "{}!", quote_sheet(sheet))?;
        }
        if let Some(from) = self.from {
            write!(f, "{from}")?;
        }
        self.to.map_or(Ok(()), |to| write!(f, ":{to}"))
    }
}

/// Quotes a sheet name unless it is certainly fine without.
pub fn quote_sheet(name: &str) -> String {
    let plain = name.starts_with(|char: char| char.is_ascii_alphabetic() || char == '_')
        && name.chars().all(|char| char.is_ascii_alphanumeric() || char == '_')
        // "TC1" and "R1C1" are cells.
        && !name.contains(|char: char| char.is_ascii_digit())
        && !matches!(name.to_ascii_uppercase().as_str(), "R" | "C" | "RC" | "TRUE" | "FALSE");
    if plain {
        name.into()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn references(formula: &str) -> Vec<String> {
        tokens(formula)
            .into_iter()
            .filter_map(|token| match token {
                Token::Reference(reference) => Some(reference.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn finds_references_and_nothing_else() {
        for (formula, expected) in [
            (
                r###"IF(OR(B10<>"",D$10<>"A1"),"["&TEXT($B$2,"##")&"-"&TEXT(ROW()-10,"##")&"]","")"###,
                &["B10", "D$10", "$B$2"][..],
            ),
            (
                "COUNTIF('Test case'!$F$5:$F$20,\"Pass\")",
                &["'Test case'!$F$5:$F$20"],
            ),
            (
                "SUM(Module1!A6,'It''s'!B2)",
                &["'Module1'!A6", "'It''s'!B2"],
            ),
            (
                "COUNTIFS('TC'!B:B,A5,TC!$5:$7,1)",
                &["TC!B:B", "A5", "TC!$5:$7"],
            ),
            ("SUM(Module1:Module4!D4)", &["'Module1:Module4'!D4"]),
            (
                "LOG10(A1)+Q1_total+ATAN2(1,2)+1.5E+3+TRUE+ABCD12+A1048577",
                &["A1"],
            ),
            (
                "SUM(Results[[#All],[A1]])+[1]Data!A1+'C:\\x\\[b.xlsx]S'!B2+'Test case'!Names",
                &["'Test case'!"],
            ),
            ("A1:INDEX(B:B,3)+#REF!+#DIV/0!+A2#", &["A1", "B:B", "A2"]),
            ("Báo_cáo!C3+{1,\"A1\";2,3}", &["'Báo_cáo'!C3"]),
            ("\"é", &[]),
            ("'é", &[]),
        ] {
            assert_eq!(references(formula), expected, "{formula}");
            let again = edit(formula, Some);
            assert_eq!(edit(&again, Some), again, "{formula}");
            assert_eq!(
                again.replace('\'', ""),
                formula.replace('\'', ""),
                "{formula}"
            );
        }
    }

    #[test]
    fn copies_formulas_like_excel() {
        assert_eq!(copy_to("A4+$B$2*C$3-$D4", 2, 1), "B6+$B$2*D$3-$D6");
        assert_eq!(copy_to("SUM(B$5:B5)+TC!A:A", 3, 0), "SUM(B$5:B8)+TC!A:A");
        assert_eq!(copy_to("A1+B2", -1, 0), "#REF!+B1");
    }

    #[test]
    fn reads_areas() {
        for text in ["A5:H9", "B7", "C:D", "3:3", "A1:XFD1048576"] {
            assert_eq!(Area::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Area::parse("$H$9:A5").unwrap().to_string(), "A5:H9");
        assert_eq!(Area::parse("Tên"), None);
        let area = Area::parse("B2:C9").unwrap();
        assert!(area.contains(2, 9) && !area.contains(4, 9) && !area.contains(2, 10));
        assert_eq!(area.with_rows(4, 4).to_string(), "B4:C4");
        assert_eq!(
            Area::parse("B:C").unwrap().with_rows(4, 4).to_string(),
            "B:C"
        );
    }

    #[test]
    fn names_columns() {
        for (number, name) in [
            (1, "A"),
            (26, "Z"),
            (27, "AA"),
            (702, "ZZ"),
            (703, "AAA"),
            (MAX_COLUMN, "XFD"),
        ] {
            assert_eq!(
                (column_name(number).as_str(), column_number(name)),
                (name, Some(number))
            );
        }
        assert_eq!(column_number("XFE"), None);
    }
}
