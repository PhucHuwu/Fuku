//! What comes back from somebody who got a file of a document: their notes, what they changed, and what they filled in.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    sync::LazyLock,
};

use fuku_template::{
    Item, Kind, Outline, Remark, Remarks, Spot, house::begin_of, read_outline, read_remarks,
};
use regex::Regex;
use rust_xlsxwriter::utility::column_number_to_name;
use serde::{Deserialize, Serialize};
use similar::{Algorithm, DiffOp, capture_diff_slices};

use crate::{
    Comment, Correction, Point, Project, Result,
    checks::lines_of,
    comments::{Reader, seen, tokens, written},
    markdown::{self, without_sources},
    pdf_notes,
    preface::without_front,
    spelled::{Spelled, letters},
};

/// Everything in a file that is not in the document that it was made from.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Returned {
    /// The version that they had. Nothing when the file cannot be compared.
    pub version: Option<u32>,
    pub comments: Vec<Comment>,
    pub replies: Vec<Reply>,
    pub filled: Vec<Filled>,
}

/// An answer to something that is open in the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    /// The words of the open point.
    pub question: String,
    pub answer: String,
    pub by: Option<String>,
}

/// Something in a cell that was empty.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filled {
    /// What the row says without it.
    pub row: String,
    /// The name of the column.
    pub column: String,
    pub text: String,
}

/// Older versions are not looked at.
const MOST_VERSIONS: usize = 60;
/// Percent of a version that has to be in a file which was made from it.
const LEAST_COMMON: usize = 30;
/// How far a row can move among others that have changed.
const REACH: usize = 30;
/// More changes in one place are told as the new text.
const MOST_CHANGES: usize = 3;
/// Characters of a quote for the agent.
const LONGEST_QUOTE: usize = 160;
/// Bytes that the agent gets at once.
const LONGEST_REPORT: usize = 30_000;
/// Who has changed something, when the file does not tell.
const SOMEBODY: &str = "người góp ý";
const SOURCES: &str = "Nguồn trích dẫn";

/// A paragraph, or a row of a table.
pub(crate) struct Piece {
    pub cells: Vec<String>,
    pub row: bool,
    /// Its sheet and number, in Excel.
    pub at: Option<(String, u32)>,
    letters: String,
}

pub(crate) fn pieces(outline: &Outline) -> Vec<Piece> {
    // Sources are numbered in the text of an exported file.
    static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\[\d+, [^\[\]]*\]").unwrap());
    let sheets = outline.kind == Kind::Xlsx;
    let mut found = Vec::new();
    let mut add = |cells: Vec<String>, row, at| {
        let clean = |cell: String| {
            let cell = cell.replace(" ⏎ ", "\n");
            MARK.replace_all(&cell, "").trim().to_string()
        };
        let cells: Vec<String> = cells.into_iter().map(clean).collect();
        let letters = letters(&cells.concat());
        if !letters.is_empty() {
            found.push(Piece {
                cells,
                row,
                at,
                letters,
            });
        }
    };
    // The others are headers, footers, notes and boxes.
    let body = outline.parts.iter().filter(|part| sheets || part.id == "b");
    for item in body.flat_map(|part| &part.items) {
        match item {
            Item::Paragraph(paragraph) if paragraph.fixed.is_none() => {
                add(vec![paragraph.plain()], false, None);
            }
            Item::Table(table) => {
                let name = table.rows.first().filter(|_| sheets).map(Item::plain);
                for row in &table.rows {
                    let Item::Row(row) = row else { continue };
                    let number = row.id.rsplit('!').next().and_then(|id| id.parse().ok());
                    let cells = row.cells.iter().map(|cell| cell.plain()).collect();
                    add(cells, true, name.clone().zip(number));
                }
            }
            _ => {}
        }
    }
    found
}

/// The pieces from where the document begins in a file, and whether something else stands before it, such as the cover
/// of a company.
fn content(mut outline: Outline, data: &[u8]) -> (Vec<Piece>, bool) {
    let begin = begin_of(data);
    if let Some(begin) = &begin {
        let items = &mut outline.parts[0].items;
        let at = items.iter().position(|item| item.id() == begin);
        items.drain(..at.unwrap_or_default());
    }
    (pieces(&outline), begin.is_some())
}

/// Lines that can stand on the first pages. By their letters.
fn front_lines(text: &str) -> HashSet<String> {
    let left = without_front(text);
    let left: HashSet<&str> = left.lines().collect();
    let lines = text.lines().filter(|line| !left.contains(line));
    lines.map(letters).filter(|line| !line.is_empty()).collect()
}

/// Whether two pieces are the same one, before and after a change.
fn alike(before: &Piece, after: &Piece) -> bool {
    if before.row != after.row {
        return false;
    }
    let id = |piece: &Piece| {
        let id = letters(&piece.cells[0]);
        let named = piece.row && id.chars().any(char::is_alphabetic);
        (named && id.chars().any(char::is_numeric)).then_some(id)
    };
    if let (Some(before), Some(after)) = (id(before), id(after)) {
        return before == after;
    }
    let words = |piece: &Piece| {
        let words = piece.cells.iter().flat_map(|cell| cell.split_whitespace());
        let words = words.map(letters).filter(|word| !word.is_empty());
        words.collect::<Vec<_>>()
    };
    let (old, mut new) = (words(before), words(after));
    let longest = old.len().max(new.len());
    let common = old.iter().filter(|word| {
        let at = new.iter().position(|one| one == *word);
        at.map(|at| new.swap_remove(at)).is_some()
    });
    let common = common.count();
    // Somebody may have filled in much more than there was.
    common * 2 >= longest || (before.row && old.len() > 2 && common == old.len())
}

type Pair = (Option<usize>, Option<usize>);

/// What was there with what is there now. Nothing on one side for what is new or gone.
fn paired(old: &[Piece], new: &[Piece]) -> Vec<Pair> {
    let keys = |pieces: &'_ [Piece]| -> Vec<String> {
        pieces.iter().map(|piece| piece.letters.clone()).collect()
    };
    let mut pairs = Vec::new();
    for change in capture_diff_slices(Algorithm::Patience, &keys(old), &keys(new)) {
        let (before, after) = (change.old_range(), change.new_range());
        if let DiffOp::Equal { .. } = change {
            pairs.extend(before.zip(after).map(|(old, new)| (Some(old), Some(new))));
            continue;
        }
        let one = before.len() == 1 && after.len() == 1;
        let mut next = after.start;
        for at in before {
            let same = |&other: &usize| {
                alike(&old[at], &new[other]) || (one && old[at].row == new[other].row)
            };
            let Some(found) = (next..after.end).take(REACH).find(same) else {
                pairs.push((Some(at), None));
                continue;
            };
            pairs.extend((next..found).map(|new| (None, Some(new))));
            pairs.push((Some(at), Some(found)));
            next = found + 1;
        }
        pairs.extend((next..after.end).map(|new| (None, Some(new))));
    }
    pairs
}

/// What became of a text, in words.
fn told(before: &str, after: &str) -> String {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(Into::into).collect() };
    let (old, new) = (words(before), words(after));
    let (mut parts, mut changed) = (Vec::new(), 0);
    for change in capture_diff_slices(Algorithm::Myers, &old, &new) {
        let (from, to) = (change.old_range(), change.new_range());
        let (mut gone, mut added) = (old[from.clone()].join(" "), new[to].join(" "));
        if letters(&gone) == letters(&added) {
            continue;
        }
        changed += letters(&gone).len();
        parts.push(match (gone.is_empty(), added.is_empty()) {
            (true, _) if from.start == 0 => format!("thêm “{added}” ở đầu"),
            (true, _) => {
                let near = old[from.start.saturating_sub(2)..from.start].join(" ");
                format!("thêm “{added}” sau “{near}”")
            }
            (_, true) => format!("bỏ “{gone}”"),
            _ => {
                // A number alone says little.
                if let Some(next) = old.get(from.end).filter(|_| from.len() == 1) {
                    gone = format!("{gone} {next}");
                    added = format!("{added} {next}");
                }
                let end = |text: &str| text.trim_end_matches(['.', ',', ';', ':']).len();
                if gone[end(&gone)..] == added[end(&added)..] {
                    gone.truncate(end(&gone));
                    added.truncate(end(&added));
                }
                format!("đổi “{gone}” thành “{added}”")
            }
        });
    }
    if parts.len() > MOST_CHANGES || changed * 2 > letters(before).len().max(20) {
        return format!("Sửa thành “{}”", after.trim());
    }
    let text = parts.join("; ");
    let mut chars = text.chars();
    let first = chars.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(chars).collect()
}

/// Shows the words of a row, or of a paragraph.
fn shown(piece: &Piece) -> String {
    let cells = piece.cells.iter().filter(|cell| !cell.is_empty());
    let cells: Vec<String> = cells.map(|cell| cell.replace('\n', " / ")).collect();
    format!("“{}”", cells.join(" | "))
}

/// The words of a row up to one of its cells: as few as stand there only once.
fn in_row(reader: &Reader, cells: &[String]) -> Option<String> {
    let mut found = None;
    for first in (0..cells.len()).rev() {
        if letters(&cells[first]).is_empty() {
            continue;
        }
        let words = cells[first..].join(" ");
        match reader.count(&words) {
            0 => break,
            1 => return reader.quote(&words),
            _ => found = Some(words),
        }
    }
    found.and_then(|words| reader.quote(&words))
}

/// A note about some words, or about the whole document when it does not have them any more.
fn noted(quote: Option<String>, words: &str, by: &str, text: String) -> Comment {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = match &quote {
        None if !words.is_empty() => format!("Về đoạn “{words}”: {text}"),
        _ => text,
    };
    Comment {
        quote: quote.unwrap_or_default(),
        text,
        by: Some(if by.is_empty() { SOMEBODY } else { by }.into()),
        correction: None,
    }
}

/// Writes into empty cells of tables. Returns the text, and what has no such cell.
fn fill(text: &str, filled: &[Filled]) -> (String, Vec<Filled>) {
    let mut wanted: HashMap<String, Vec<&Filled>> = HashMap::new();
    for one in filled {
        wanted.entry(letters(&one.row)).or_default().push(one);
    }
    let (mut code, mut names) = (false, Vec::new());
    let write = |line: &str| {
        code ^= line.trim_start().starts_with("```");
        if code || !line.trim_start().starts_with('|') {
            names.clear();
            return line.to_string();
        }
        let cells = markdown::cells(line).into_iter();
        let mut cells: Vec<String> = cells.map(|cell| cell.trim().into()).collect();
        if names.is_empty() {
            names = cells.iter().map(|cell| letters(cell)).collect();
            return line.to_string();
        }
        let Some(list) = wanted.get_mut(Spelled::new(line).letters()) else {
            return line.to_string();
        };
        let mut changed = false;
        list.retain(|one| {
            let name = letters(&one.column);
            let mut places = names.iter().zip(&mut cells);
            let place = places.find(|(known, cell)| **known == name && letters(cell).is_empty());
            let Some((_, cell)) = place else { return true };
            *cell = written(&tokens(&one.text), true);
            changed = true;
            false
        });
        if changed {
            format!("| {} |", cells.join(" | "))
        } else {
            line.to_string()
        }
    };
    let text = text.split('\n').map(write).collect::<Vec<_>>().join("\n");
    let left = wanted.into_values().flatten().cloned().collect();
    (text, left)
}

/// Compares a file with the document that it was made from.
struct Comparison<'a> {
    reader: Reader<'a>,
    /// The first rows of tables, by their letters.
    heads: HashSet<String>,
    points: Vec<Point>,
    /// Who changed a piece, by its letters.
    people: HashMap<String, String>,
    somebody: String,
    found: Returned,
}

impl Comparison<'_> {
    fn person(&self, letters: &str) -> &str {
        self.people.get(letters).unwrap_or(&self.somebody)
    }

    fn compare(&mut self, old: &[Piece], new: &[Piece], pairs: &[Pair]) {
        let mut names: Vec<String> = Vec::new();
        let mut last: Option<&Piece> = None;
        let mut added: Vec<&Piece> = Vec::new();
        for &(before, after) in pairs {
            let (before, after) = (before.map(|at| &old[at]), after.map(|at| &new[at]));
            let Some(before) = before else {
                added.extend(after);
                continue;
            };
            self.add(last, std::mem::take(&mut added));
            last = Some(before);
            let Some(after) = after else {
                let quote = self.quote(before);
                let what = if before.row { "dòng" } else { "đoạn" };
                let by = self.person(&before.letters);
                let note = noted(quote, &shown(before), by, format!("Bỏ {what} này"));
                self.found.comments.push(note);
                continue;
            };
            if self.heads.contains(&before.letters) {
                names.clone_from(&after.cells);
            } else if !before.row {
                names.clear();
            }
            if before.letters != after.letters {
                self.change(before, after, &names);
            }
        }
        self.add(last, added);
    }

    fn quote(&self, piece: &Piece) -> Option<String> {
        let whole = self.reader.quote(&piece.cells.join(" "));
        whole.or_else(|| in_row(&self.reader, &piece.cells))
    }

    /// What is new between two pieces that were there.
    fn add(&mut self, last: Option<&Piece>, added: Vec<&Piece>) {
        let Some(first) = added.first() else { return };
        let texts: Vec<String> = added.iter().map(|piece| shown(piece)).collect();
        let quote = last.and_then(|last| self.quote(last));
        let what = if first.row { "dòng" } else { "đoạn" };
        let place = if quote.is_some() {
            " sau chỗ này"
        } else {
            ""
        };
        let text = format!("Thêm {what}{place}:\n{}", texts.join("\n"));
        let note = noted(quote, "", self.person(&first.letters), text);
        self.found.comments.push(note);
    }

    fn change(&mut self, before: &Piece, after: &Piece, names: &[String]) {
        let by = self.person(&after.letters).to_string();
        for at in 0..before.cells.len().max(after.cells.len()) {
            let cell = |piece: &Piece| piece.cells.get(at).cloned().unwrap_or_default();
            let (was, is) = (cell(before), cell(after));
            if letters(&was) == letters(&is) {
                continue;
            }
            let name = names.get(at).filter(|_| before.row).map_or("", |name| name);
            if letters(&was).is_empty() && before.row {
                self.written(before, at, name, is, &by);
                continue;
            }
            let quote = if before.row {
                in_row(&self.reader, &before.cells[..=at])
            } else {
                self.reader.quote(&was)
            };
            let text = told(&was, &is);
            let text = match name {
                "" => text,
                name => format!("Cột {name}: {}", lower(&text)),
            };
            let gone = letters(&is).is_empty();
            let correction = quote.is_some() && !gone;
            self.found.comments.push(Comment {
                correction: correction.then(|| Correction {
                    before: was.clone(),
                    after: is,
                }),
                ..noted(quote, &was, &by, text)
            });
        }
    }

    /// Something in a cell that was empty, or in a new column.
    fn written(&mut self, row: &Piece, at: usize, name: &str, text: String, by: &str) {
        let asked = |point: &&Point| row.letters.contains(&letters(&point.text));
        if let Some(point) = self.points.iter().find(asked) {
            let known = self.found.replies.iter_mut();
            let mut known = known.filter(|reply| reply.question == point.text);
            if let Some(reply) = known.next() {
                reply.answer = format!("{}. {name}: {text}", reply.answer);
                return;
            }
            self.found.replies.push(Reply {
                question: point.text.clone(),
                answer: text,
                by: Some(by.into()),
            });
            return;
        }
        if at < row.cells.len() && !name.is_empty() {
            self.found.filled.push(Filled {
                row: row.cells.join(" | "),
                column: name.into(),
                text,
            });
            return;
        }
        let quote = in_row(&self.reader, &row.cells);
        self.found.comments.push(noted(
            quote,
            &shown(row),
            by,
            match name {
                "" => text,
                name => format!("{name}: {text}"),
            },
        ));
    }
}

fn lower(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(char::to_lowercase);
    first.into_iter().flatten().chain(chars).collect()
}

/// Where a note stands, and the words there for when the document does not have them any more.
fn place(
    reader: &Reader,
    remark: &Remark,
    old: &[Piece],
    new: &[Piece],
    pairs: &[Pair],
) -> (Option<String>, String) {
    match &remark.spot {
        None => (None, String::new()),
        Some(Spot::Words {
            marked,
            paragraph,
            row,
        }) => {
            let once = Some(marked).filter(|words| reader.count(words) == 1);
            let quote = once.and_then(|words| reader.quote(words));
            let quote = quote.or_else(|| in_row(reader, row));
            let quote = quote.or_else(|| reader.quote(paragraph));
            let quote = quote.or_else(|| reader.quote(marked));
            let words = if marked.is_empty() { paragraph } else { marked };
            (quote, words.clone())
        }
        Some(Spot::Cell { sheet, row, column }) => {
            let at = Some((sheet.clone(), row + 1));
            let Some(place) = new.iter().position(|piece| piece.at == at) else {
                return (None, sheet.clone());
            };
            let before = pairs.iter().find(|pair| pair.1 == Some(place));
            let before = before.and_then(|pair| pair.0).map(|at| &old[at]);
            let piece = before.unwrap_or(&new[place]);
            let end = (*column as usize + 1).min(piece.cells.len());
            (in_row(reader, &piece.cells[..end]), shown(piece))
        }
    }
}

/// What stands beside the text of a file, whatever its kind.
fn remarks(data: &[u8]) -> Result<Remarks> {
    if !data.starts_with(b"%PDF") {
        return read_remarks(data).map_err(|error| error.to_string());
    }
    let comments = pdf_notes::read(data)
        .ok_or("Không đọc được file PDF này. File có thể bị hỏng hoặc có mật khẩu.")?;
    Ok(Remarks {
        comments,
        ..Remarks::default()
    })
}

/// On one line, and not all of a long text.
fn short(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= LONGEST_QUOTE {
        return words;
    }
    let start: String = words.chars().take(LONGEST_QUOTE).collect();
    format!("{}…", start.trim_end())
}

/// Leaves out the end of what is too long for the agent.
pub(crate) fn cut(mut text: String) -> String {
    if text.len() > LONGEST_REPORT {
        let end = text.floor_char_boundary(LONGEST_REPORT);
        text.truncate(text[..end].rfind('\n').unwrap_or(end));
        text.push_str("\n… còn nữa, chỉ hiện phần đầu.\n");
    }
    text
}

fn describe(path: &str, name: &str, found: &Returned) -> String {
    let Returned {
        version,
        comments,
        replies,
        filled,
    } = found;
    let mut text = match version {
        Some(version) => format!("{path}, so với {name} bản {version}\n"),
        None => format!("{path}, ghi chú trên {name}\n"),
    };
    if comments.is_empty() && replies.is_empty() && filled.is_empty() {
        text.push_str("Không có nhận xét hay chỗ nào khác.\n");
        return text;
    }
    let by = |by: &Option<String>| by.clone().unwrap_or_else(|| SOMEBODY.into());
    if !comments.is_empty() {
        let _ = writeln!(text, "Nhận xét và chỗ sửa ({}):", comments.len());
    }
    for (at, one) in comments.iter().enumerate() {
        let place = match &one.quote[..] {
            "" => String::new(),
            quote => format!(", tại “{}”", short(quote)),
        };
        let words = one.text.replace('\n', " / ");
        let _ = writeln!(text, "{}. {}{place}: {words}", at + 1, by(&one.by));
    }
    if !replies.is_empty() {
        let _ = writeln!(text, "Trả lời điểm cần xác nhận ({}):", replies.len());
    }
    for one in replies {
        let (question, answer) = (short(&one.question), one.answer.replace('\n', " / "));
        let _ = writeln!(text, "- {question} → {answer} ({})", by(&one.by));
    }
    if !filled.is_empty() {
        let _ = writeln!(text, "Ô trống đã điền ({}):", filled.len());
    }
    for one in filled {
        let (row, words) = (short(&one.row), one.text.replace('\n', " / "));
        let _ = writeln!(text, "- Dòng “{row}”, cột {}: {words}", one.column);
    }
    cut(text)
}

impl Project {
    /// Reads a Word, Excel or PDF file that was made from a document and has come back. Changes nothing.
    pub fn returned(&self, name: &str, data: &[u8]) -> Result<Returned> {
        let document = self.documents.load(name, None)?;
        let text = seen(&document);
        let reader = Reader::new(&text, document.latex());
        let own =
            |reader: &Reader, remark: &Remark, old: &[Piece], new: &[Piece], pairs: &[Pair]| {
                let (quote, words) = place(reader, remark, old, new, pairs);
                noted(quote, &words, &remark.by, remark.told())
            };
        let mut remarks = remarks(data)?;
        let answers = self.answers(name, &mut remarks.comments);
        if data.starts_with(b"%PDF") {
            let comments = remarks.comments.iter();
            let comments = comments.map(|one| own(&reader, one, &[], &[], &[]));
            return Ok(Returned {
                comments: answers.into_iter().chain(comments).collect(),
                ..Returned::default()
            });
        }
        let outline = read_outline(data);
        let new = outline.as_ref().ok().cloned();
        let (mut new, covered) = new.map_or_else(Default::default, |new| content(new, data));
        let kind = |kind| match kind {
            Kind::Docx => ".docx",
            Kind::Xlsx => ".xlsx",
        };
        let comparable = matches!(&outline, Ok(outline) if name.ends_with(kind(outline.kind)));
        let version = if comparable {
            Some(self.made_from(name, &new, covered)?)
        } else if remarks.comments.is_empty() && answers.is_empty() {
            return Err(match outline {
                Err(error) => error.to_string(),
                Ok(_) => format!(
                    "File này không có nhận xét nào, và khác loại với {name} nên không so được."
                ),
            });
        } else {
            None
        };
        let mut old = Vec::new();
        let mut heads = HashSet::new();
        if let Some(version) = version {
            let sources = letters(SOURCES);
            let sources = new.iter().any(|piece| piece.letters == sources);
            let documents = &self.documents;
            let data = if covered {
                self.export(name, Some(version), sources)?
            } else {
                documents.export(name, Some(version), &self.files, sources)?
            };
            let outline = read_outline(&data).map_err(|error| error.to_string())?;
            (old, _) = content(outline, &data);
            let mut document = documents.load(name, Some(version))?;
            document.text = without_sources(&document.text);
            if covered {
                // Another cover has places for other facts.
                let front = front_lines(&document.text);
                let all = |pieces: &[Piece]| -> HashSet<String> {
                    pieces.iter().map(|piece| piece.letters.clone()).collect()
                };
                let (before, after) = (all(&old), all(&new));
                let counts = |piece: &Piece, others: &HashSet<String>| {
                    others.contains(&piece.letters) || !front.contains(&piece.letters)
                };
                old.retain(|piece| counts(piece, &after));
                new.retain(|piece| counts(piece, &before));
            }
            let lines = lines_of(&document, &self.files);
            heads = lines.iter().map(|line| letters(&line.head)).collect();
        }
        let pairs = paired(&old, &new);
        let mut people = HashMap::new();
        for change in &remarks.changes {
            let gone = change.after.iter().all(String::is_empty);
            let words = if gone { &change.before } else { &change.after };
            people.insert(letters(&words.concat()), change.by.clone());
        }
        let comments = remarks.comments.iter();
        let comments = comments.map(|one| own(&reader, one, &old, &new, &pairs));
        let mut comparison = Comparison {
            heads,
            points: self.open_points(name)?,
            people,
            somebody: remarks.saved_by.unwrap_or_else(|| SOMEBODY.into()),
            found: Returned {
                version,
                comments: answers.into_iter().chain(comments).collect(),
                ..Returned::default()
            },
            reader,
        };
        if version.is_some() {
            comparison.compare(&old, &new, &pairs);
        }
        let Comparison {
            mut found,
            somebody,
            reader,
            ..
        } = comparison;
        // The document may have changed since.
        let (_, left) = fill(&document.text, &found.filled);
        found.filled.retain(|one| !left.contains(one));
        for Filled { row, column, text } in left {
            let cells: Vec<String> = row.split(" | ").map(Into::into).collect();
            let quote = in_row(&reader, &cells);
            let text = format!("{column}: {text}");
            found.comments.push(noted(quote, &row, &somebody, text));
        }
        Ok(found)
    }

    /// Takes out the comments that the document has already, because it was sent with them. What others have answered to
    /// them comes back.
    pub(crate) fn answers(&self, name: &str, remarks: &mut Vec<Remark>) -> Vec<Comment> {
        let known = self.documents.comments(name);
        let own = self.signature();
        let mut answers = Vec::new();
        remarks.retain(|remark| {
            let text = letters(&remark.text);
            let same = |one: &&Comment| {
                one.by.as_ref().unwrap_or(&own) == &remark.by
                    && (letters(&one.text) == text
                        || letters(&format!("{}{}", one.quote, one.text)) == text)
            };
            let Some(known) = known.iter().find(same) else {
                return true;
            };
            if let Some((by, _)) = remark.answers.first() {
                let mut told = Remark {
                    text: String::new(),
                    ..remark.clone()
                };
                told.answers[0].0.clear();
                let text = format!("Trả lời “{}”: {}", short(&known.text), told.told());
                answers.push(noted(Some(known.quote.clone()), "", by, text));
            }
            false
        });
        answers
    }

    /// The version that has the most in common with a file. The newest one of several. `covered` says that names,
    /// facts and the history can stand on a cover instead.
    fn made_from(&self, name: &str, pieces: &[Piece], covered: bool) -> Result<u32> {
        let cells = pieces.iter().flat_map(|piece| &piece.cells);
        let known: HashSet<String> = cells.map(|cell| letters(cell)).collect();
        let (mut most, mut found) = (0, 0);
        let history = self.documents.history(name);
        for version in history.iter().rev().take(MOST_VERSIONS) {
            let mut document = self.documents.load(name, Some(version.version))?;
            document.text = without_sources(&document.text);
            if covered {
                document.text = without_front(&document.text);
            }
            let lines = lines_of(&document, &self.files);
            let cells = lines.iter().flat_map(|line| line.text.split(" | "));
            let cells: HashSet<String> =
                cells.map(letters).filter(|cell| !cell.is_empty()).collect();
            let common = cells.intersection(&known).count() * 1000 / cells.len().max(1);
            if common > most {
                (most, found) = (common, version.version);
            }
        }
        if most < LEAST_COMMON * 10 {
            return Err(format!(
                "File này không giống {name}: chỉ có {}% nội dung trùng nhau. Hãy chọn file xuất ra từ {name}.",
                most / 10
            ));
        }
        Ok(found)
    }

    /// The document that a file was made from, by its name.
    fn source_of(&self, path: &str) -> Option<String> {
        let name = path.rsplit(['/', '\\']).next()?;
        let (stem, end) = name.rsplit_once('.')?;
        let stem = letters(stem);
        let bare = |name: &str| name.rsplit_once('.').map(|(one, _)| letters(one));
        let mut found: Vec<(usize, bool, String)> = Vec::new();
        for name in self.documents.list() {
            let known = bare(&name).filter(|known| !known.is_empty() && stem.contains(known));
            let same = name
                .to_lowercase()
                .ends_with(&format!(".{}", end.to_lowercase()));
            // A PDF can be made from anything.
            if let Some(known) = known.filter(|_| same || end.eq_ignore_ascii_case("pdf")) {
                found.push((known.len(), same, name));
            }
        }
        found.into_iter().max().map(|(_, _, name)| name)
    }

    /// Notes and changes in a file of the project for the agent, in words. When it was made from a document, they come
    /// with their place in it.
    pub(crate) fn describe_feedback(&self, path: &str, document: &str) -> Result<String> {
        if path.trim().is_empty() {
            return self.describe_comments(document.trim());
        }
        let data = self.files.content(path)?;
        let given = Some(document.trim().to_string()).filter(|name| !name.is_empty());
        let mut refused = None;
        if let Some(name) = given.clone().or_else(|| self.source_of(path)) {
            match self.returned(&name, &data) {
                Ok(found) => return Ok(describe(path, &name, &found)),
                Err(error) => refused = given.map(|_| error),
            }
        }
        let refused = refused.map_or(String::new(), |error| format!("{error}\n"));
        let Remarks {
            comments, changes, ..
        } = remarks(&data)?;
        if comments.is_empty() && changes.is_empty() {
            return Ok(format!(
                "{refused}{path} has no comments and no tracked changes. If the file was made from a document in Fuku, call again with document to compare it with what was sent."
            ));
        }
        let mut text = format!("{refused}{path}\n");
        let by = |by: &str| if by.is_empty() { SOMEBODY } else { by }.to_string();
        if !comments.is_empty() {
            let _ = writeln!(text, "Nhận xét ({}):", comments.len());
        }
        for (at, one) in comments.iter().enumerate() {
            let place = match &one.spot {
                None => String::new(),
                Some(Spot::Cell { sheet, row, column }) => {
                    let column = column_number_to_name(*column as u16);
                    format!(", ô {column}{} của sheet {sheet}", row + 1)
                }
                Some(Spot::Words {
                    marked, paragraph, ..
                }) if marked.is_empty() => format!(", tại đoạn “{}”", short(paragraph)),
                Some(Spot::Words {
                    marked, paragraph, ..
                }) if paragraph.is_empty() || marked == paragraph => {
                    format!(", tại “{}”", short(marked))
                }
                Some(Spot::Words {
                    marked, paragraph, ..
                }) => format!(
                    ", tại “{}” trong đoạn “{}”",
                    short(marked),
                    short(paragraph)
                ),
            };
            let words = one.text.replace('\n', " / ");
            let _ = writeln!(text, "{}. {}{place}: {words}", at + 1, by(&one.by));
        }
        if !changes.is_empty() {
            let _ = writeln!(text, "Chỗ đã sửa ({}):", changes.len());
        }
        for (at, one) in changes.iter().enumerate() {
            let side = |cells: &[String]| {
                let cells = cells.iter().filter(|cell| !cell.is_empty());
                cells
                    .map(|cell| short(cell))
                    .collect::<Vec<_>>()
                    .join(" | ")
            };
            let (before, after) = (side(&one.before), side(&one.after));
            let what = match (&before[..], &after[..]) {
                ("", after) => format!("thêm “{after}” sau “{}”", side(&one.near)),
                (before, "") => format!("bỏ “{before}”"),
                (before, after) => format!("đổi “{before}” thành “{after}”"),
            };
            let _ = writeln!(text, "{}. {}: {what}", at + 1, by(&one.by));
        }
        Ok(cut(text))
    }

    /// The notes that wait beside a document, in words.
    fn describe_comments(&self, name: &str) -> Result<String> {
        self.documents.load(name, None)?;
        let comments = self.documents.comments(name);
        if comments.is_empty() {
            return Ok(format!("Không có nhận xét nào đang nằm cạnh {name}.\n"));
        }
        let mut text = format!("Nhận xét đang nằm cạnh {name} ({}):\n", comments.len());
        for (at, one) in comments.iter().enumerate() {
            let by = one.by.as_deref().unwrap_or("người dùng");
            let place = match &one.quote[..] {
                "" => String::new(),
                quote => format!(", tại “{}”", short(quote)),
            };
            let words = one.text.replace('\n', " / ");
            let _ = writeln!(text, "{}. {by}{place}: {words}", at + 1);
        }
        Ok(cut(text))
    }

    /// Tells the agent about notes that a file has beside its text.
    pub(crate) fn mention_feedback(&self, path: &str) -> Option<String> {
        let kinds = [".docx", ".xlsx", ".pdf"];
        let name = path.to_lowercase();
        kinds.iter().find(|end| name.ends_with(**end))?;
        let found = remarks(&self.files.content(path).ok()?).ok()?;
        let count = |count: usize, what: &str| (count > 0).then(|| format!("{count} {what}"));
        let parts = [
            count(found.comments.len(), "comment(s)"),
            count(found.changes.len(), "tracked change(s)"),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| {
            format!(
                "\nThis file also has {}, which are not in the content above. Read them with read_feedback.\n",
                parts.join(" and ")
            )
        })
    }

    /// Keeps what came back: comments beside the document, and what was filled in as a new version of the user. Returns
    /// how many cells that were.
    pub fn take_returned(
        &self,
        name: &str,
        comments: Vec<Comment>,
        filled: &[Filled],
    ) -> Result<usize> {
        self.comment(name, comments)?;
        let document = self.documents.load(name, None)?;
        let (text, left) = fill(&document.text, filled);
        let count = filled.len() - left.len();
        if count > 0 {
            self.documents
                .rewrite(name, document.version, &text, &self.files)?;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{Chosen, NewFront};

    struct Desk {
        project: Arc<Project>,
        _folder: tempfile::TempDir,
    }

    fn desk(name: &str, versions: &[&str]) -> Desk {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.txt"), "Hủy trước 24 giờ\n").unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        for text in versions {
            project.documents.next_turn();
            project.documents.save(name, text, &project.files).unwrap();
        }
        Desk {
            project,
            _folder: folder,
        }
    }

    impl Desk {
        /// The file that somebody makes who changes the text to this one.
        fn file(&self, name: &str, text: &str, sources: bool) -> Vec<u8> {
            let documents = &self.project.documents;
            let copy = format!("copy{name}");
            documents.save(&copy, text, &self.project.files).unwrap();
            let data = documents.export(&copy, None, &self.project.files, sources);
            self.project.delete_document(&copy).unwrap();
            data.unwrap()
        }

        /// The same with the cover of the project.
        fn covered(&self, name: &str, text: &str) -> Vec<u8> {
            let copy = format!("copy{name}");
            let Project {
                documents, files, ..
            } = &*self.project;
            documents.save(&copy, text, files).unwrap();
            let data = self.project.export(&copy, None, false);
            self.project.delete_document(&copy).unwrap();
            data.unwrap()
        }

        fn choose_cover(&self, name: &str, design: &str) {
            let front = self.project.front(name).unwrap();
            let new = NewFront {
                chosen: Chosen {
                    design: design.into(),
                    ..front.chosen
                },
                everywhere: true,
                values: front.values,
                changes: front.changes,
                ..NewFront::default()
            };
            self.project.save_front(name, &new).unwrap();
        }
    }

    fn notes(returned: &Returned) -> Vec<(&str, &str)> {
        let notes = returned.comments.iter();
        notes
            .map(|note| (&note.quote[..], &note.text[..]))
            .collect()
    }

    const TESTS: &str = "# Hủy lịch\n\n| Mã | Các bước | Mong đợi | Kết quả | Ghi chú |\n|---|---|---|---|---|\n\
        | TC_HL_001 | 1. Mở lịch<br>2. Bấm **Hủy** | Hủy được trước 24 giờ | | |\n\
        | TC_HL_002 | 1. Mở lịch | Không hủy được | | |\n\
        | TC_HL_003 | 1. Mở lịch | Báo lễ tân | | |\n";

    #[test]
    fn results_that_testers_fill_in_go_into_the_document() {
        let desk = desk("a.xlsx", &[TESTS]);
        let done = TESTS
            .replace(
                "Hủy được trước 24 giờ | | |",
                "Hủy được trước 12 giờ | Pass | |",
            )
            .replace(
                "Không hủy được | | |",
                "Không hủy được | Fail | Vẫn hủy được<br>Xem BUG-7 \\| Hoa |",
            )
            .replace(
                "| TC_HL_003 | 1. Mở lịch | Báo lễ tân | | |\n",
                "| TC_HL_004 | 1. Đặt lại | Đặt được | Pass | |\n",
            );
        let found = desk
            .project
            .returned("a.xlsx", &desk.file("a.xlsx", &done, false))
            .unwrap();
        assert_eq!(found.version, Some(1));
        assert_eq!(
            notes(&found),
            [
                (
                    "Hủy được trước 24 giờ",
                    "Cột Mong đợi: đổi “24 giờ” thành “12 giờ”"
                ),
                ("TC_HL_003 1. Mở lịch Báo lễ tân", "Bỏ dòng này"),
                (
                    "TC_HL_003 1. Mở lịch Báo lễ tân",
                    "Thêm dòng sau chỗ này:\n“TC_HL_004 | 1. Đặt lại | Đặt được | Pass”"
                ),
            ]
        );
        assert!(
            found
                .comments
                .iter()
                .all(|note| note.by.as_deref() == Some(SOMEBODY))
        );
        let filled = |column: &str, text: &str| (column.to_string(), text.to_string());
        let cells = found
            .filled
            .iter()
            .map(|one| (one.column.clone(), one.text.clone()));
        assert_eq!(
            cells.collect::<Vec<_>>(),
            [
                filled("Kết quả", "Pass"),
                filled("Kết quả", "Fail"),
                filled("Ghi chú", "Vẫn hủy được\nXem BUG-7 | Hoa")
            ]
        );
        let Returned {
            comments, filled, ..
        } = found;
        assert_eq!(
            desk.project
                .take_returned("a.xlsx", comments.clone(), &filled),
            Ok(3)
        );
        let document = desk.project.documents.load("a.xlsx", None).unwrap();
        assert_eq!(document.version, 2);
        assert!(
            document
                .text
                .contains("| Hủy được trước 24 giờ | Pass |  |\n"),
            "{}",
            document.text
        );
        assert!(
            document
                .text
                .contains("| Fail | Vẫn hủy được<br>Xem BUG-7 \\| Hoa |\n"),
            "{}",
            document.text
        );
        assert_eq!(desk.project.documents.comments("a.xlsx"), comments);
        // What it says about the text can be written into it.
        assert_eq!(desk.project.correct("a.xlsx", &comments), Ok(1));
        let document = desk.project.documents.load("a.xlsx", None).unwrap();
        assert!(document.text.contains("Hủy được trước 12 giờ | Pass"));
    }

    #[test]
    fn steps_in_a_cell_are_found_with_their_numbers() {
        let desk = desk("a.xlsx", &[TESTS]);
        let done = TESTS.replace(
            "| 1. Mở lịch | Không hủy được |",
            "| 1. Mở lịch<br>2. Chờ báo. | Không hủy được |",
        );
        let file = desk.file("a.xlsx", &done, false);
        let found = desk.project.returned("a.xlsx", &file).unwrap();
        let change = "Cột Các bước: thêm “2. Chờ báo.” sau “Mở lịch”";
        assert_eq!(notes(&found), [("TC_HL_002 1. Mở lịch", change)]);
        assert_eq!(
            desk.project.take_returned("a.xlsx", found.comments, &[]),
            Ok(0)
        );
        let comments = desk.project.documents.comments("a.xlsx");
        assert_eq!(desk.project.correct("a.xlsx", &comments), Ok(1));
        let document = desk.project.documents.load("a.xlsx", None).unwrap();
        assert_eq!(document.text, done);
    }

    #[test]
    fn a_file_is_compared_with_the_version_that_it_was_made_from() {
        let first = "# SRS\n\n## Đặt lịch\n\nBệnh nhân đặt lịch trên web, chọn bác sĩ và giờ khám.\n\n\
            Mỗi ca khám 20 phút [[a.txt:1]], hủy trước 24 giờ.\n\nĐến trễ 15 phút thì mất lượt.\n\n\
            ## Điểm cần xác nhận\n\n| STT | Câu hỏi | Trả lời |\n|---|---|---|\n| 1 | Có được đổi lịch không? | |\n";
        let second = first
            .replace("20 phút", "30 phút")
            .replace("Đến trễ 15 phút", "Trễ quá 20 phút");
        let desk = desk("a.docx", &[first, &second]);
        let changed = first
            .replace("trên web,", "trên web hoặc gọi điện,")
            .replace("trễ 15 phút", "trễ 5 phút")
            .replace("không? | |", "không? | Có, một lần |")
            .replace("## Điểm", "Khách đến trễ thì chờ.\n\n## Điểm");
        for sources in [false, true] {
            let file = desk.file("a.docx", &changed, sources);
            let found = desk.project.returned("a.docx", &file).unwrap();
            assert_eq!(found.version, Some(1));
            assert_eq!(
                notes(&found),
                [
                    (
                        "Bệnh nhân đặt lịch trên web, chọn bác sĩ và giờ khám.",
                        "Đổi “web, chọn” thành “web hoặc gọi điện, chọn”"
                    ),
                    // The newest version says something else there.
                    (
                        "",
                        "Về đoạn “Đến trễ 15 phút thì mất lượt.”: Đổi “15 phút” thành “5 phút”"
                    ),
                    ("", "Thêm đoạn:\n“Khách đến trễ thì chờ.”"),
                ]
            );
            assert_eq!(
                found.replies,
                [Reply {
                    question: "Có được đổi lịch không?".into(),
                    answer: "Có, một lần".into(),
                    by: Some(SOMEBODY.into()),
                }]
            );
            assert_eq!(found.filled, []);
        }
        let other = desk.file("a.docx", "# Hướng dẫn\n\nMở máy.\n", false);
        let refused = |data: &[u8]| desk.project.returned("a.docx", data).unwrap_err();
        assert!(refused(&other).contains("không giống"));
        assert!(refused(&desk.file("a.xlsx", TESTS, false)).contains("khác loại"));
    }

    #[test]
    fn a_cover_is_no_part_of_what_comes_back() {
        let text = "# SRS đặt lịch – Phòng khám\n\n| Thông tin | Nội dung |\n|---|---|\n| Phiên bản | 0.1 |\n| Người lập | Hoa |\n\n\
            ## Đặt lịch\n\nBệnh nhân đặt lịch trên web, chọn bác sĩ và giờ khám.\n\nMỗi ca khám 20 phút.\n";
        let desk = desk("a.docx", &[text]);
        desk.choose_cover("a.docx", "plain");
        let file = desk.covered("a.docx", &text.replace("20 phút", "30 phút"));
        // The project can have another cover since, or none.
        for design in ["plain", "modern", ""] {
            desk.choose_cover("a.docx", design);
            let found = desk.project.returned("a.docx", &file).unwrap();
            let change = ("Mỗi ca khám 20 phút.", "Đổi “20 phút” thành “30 phút”");
            assert_eq!(notes(&found), [change], "{design}");
            assert_eq!(found.filled, []);
        }
    }

    #[test]
    fn the_agent_reads_feedback_in_words() {
        let desk = desk("Test case.xlsx", &[TESTS]);
        let project = &desk.project;
        let put = |name: &str, data: Vec<u8>| {
            std::fs::write(project.files.root().join(name), data).unwrap();
        };
        let done = TESTS
            .replace("trước 24 giờ | | |", "trước 12 giờ | Pass | |")
            .replace("Báo lễ tân | | |", "Báo lễ tân | Fail | BUG-7 |");
        put(
            "Test case (1) Tú.xlsx",
            desk.file("Test case.xlsx", &done, false),
        );
        let told = project.describe_feedback("Test case (1) Tú.xlsx", "");
        assert_eq!(
            told.unwrap(),
            "Test case (1) Tú.xlsx, so với Test case.xlsx bản 1\n\
             Nhận xét và chỗ sửa (1):\n\
             1. người góp ý, tại “Hủy được trước 24 giờ”: Cột Mong đợi: đổi “24 giờ” thành “12 giờ”\n\
             Ô trống đã điền (3):\n\
             - Dòng “TC_HL_001 | 1. Mở lịch 2. Bấm Hủy | Hủy được trước 24 giờ | |”, cột Kết quả: Pass\n\
             - Dòng “TC_HL_003 | 1. Mở lịch | Báo lễ tân | |”, cột Kết quả: Fail\n\
             - Dòng “TC_HL_003 | 1. Mở lịch | Báo lễ tân | |”, cột Ghi chú: BUG-7\n"
        );
        assert_eq!(project.mention_feedback("Test case (1) Tú.xlsx"), None);

        // A file from somewhere else.
        let mut book = rust_xlsxwriter::Workbook::new();
        let sheet = book.add_worksheet();
        sheet.write(1, 1, "Phí 5%").unwrap();
        let note = rust_xlsxwriter::Note::new("Phí này cũ rồi").set_author("Lan");
        sheet.insert_note(1, 1, &note).unwrap();
        put("Biểu phí.xlsx", book.save_to_buffer().unwrap());
        let told = project.describe_feedback("Biểu phí.xlsx", "").unwrap();
        let list = "Biểu phí.xlsx\nNhận xét (1):\n1. Lan, ô B2 của sheet Sheet1: Phí này cũ rồi\n";
        assert_eq!(told, list);
        let told = project.describe_feedback("Biểu phí.xlsx", "Test case.xlsx");
        assert!(told.unwrap().ends_with(list));
        let mention = project.mention_feedback("Biểu phí.xlsx").unwrap();
        assert!(mention.contains("1 comment(s), which are not"), "{mention}");
        assert_eq!(project.mention_feedback("a.txt"), None);
    }

    #[test]
    fn the_agent_reads_what_waits_beside_a_document() {
        let desk = desk("Test case.xlsx", &[TESTS]);
        let project = &desk.project;
        let told = || project.describe_feedback("", "Test case.xlsx").unwrap();
        assert!(told().starts_with("Không có nhận xét nào"));
        let note = |quote: &str, text: &str, by: Option<&str>| Comment {
            quote: quote.into(),
            text: text.into(),
            by: by.map(Into::into),
            correction: None,
        };
        let notes = vec![
            note("Bấm Hủy", "Thiếu bước xác nhận", Some("Lan")),
            note("", "Thêm test\nđổi lịch", None),
        ];
        project.comment("Test case.xlsx", notes).unwrap();
        assert_eq!(
            told(),
            "Nhận xét đang nằm cạnh Test case.xlsx (2):\n\
             1. Lan, tại “Bấm Hủy”: Thiếu bước xác nhận\n\
             2. người dùng: Thêm test / đổi lịch\n"
        );
        assert!(project.describe_feedback("", "SRS.docx").is_err());
    }

    #[test]
    fn notes_stand_at_words_of_the_document() {
        let text = "# SRS\n\nHủy trước 24 giờ [[a.txt:1]], đổi lịch 24 giờ.\n\n| Mã | Hạn |\n|---|---|\n| UC01 | 24 giờ |\n| UC02 | 24 giờ |\n";
        let reader = Reader::new(text, false);
        let texts = |all: &[&str]| all.iter().map(|text| text.to_string()).collect::<Vec<_>>();
        let place = |marked: &str, paragraph: &str, row: &[&str]| {
            let spot = Some(Spot::Words {
                marked: marked.into(),
                paragraph: paragraph.into(),
                row: texts(row),
            });
            let remark = Remark {
                answers: Vec::new(),
                spot,
                by: "Lan".into(),
                text: "?".into(),
            };
            let (quote, words) = super::place(&reader, &remark, &[], &[], &[]);
            let note = noted(quote, &words, &remark.by, remark.told());
            (note.quote, note.text)
        };
        let paragraph = "Hủy trước 24 giờ, đổi lịch 24 giờ.";
        let found = |quote: &str| (quote.to_string(), "?".to_string());
        assert_eq!(place("đổi lịch", paragraph, &[]), found("đổi lịch"));
        // The mark of a source stands in the paragraph.
        assert_eq!(place("24 giờ", paragraph, &[]), found("Hủy trước 24 giờ"));
        assert_eq!(
            place("24 giờ", "24 giờ", &["UC02", "24 giờ"]),
            found("UC02 24 giờ")
        );
        assert_eq!(place("24 giờ", "Khác", &[]), found("24 giờ"));
        let gone = ("".to_string(), "Về đoạn “12 giờ”: ?".to_string());
        assert_eq!(place("12 giờ", "Hủy trước 12 giờ", &[]), gone);
    }
}
