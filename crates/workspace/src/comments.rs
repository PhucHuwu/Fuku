//! What is noted beside the text of a document, by the user, the agent, or somebody who got the document.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};
use similar::{DiffOp, capture_diff_slices};

use crate::{
    Document, Project, Result,
    documents::CITATION,
    latex,
    spelled::{Spelled, letters},
};

/// It waits beside the document until the user sends it to the agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    /// The part, as the reader sees it. Empty when it is about the whole document.
    pub quote: String,
    pub text: String,
    /// Who noted it. Nothing for the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// What they wrote instead, when it is only about other words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correction: Option<Correction>,
}

/// Another text for a paragraph, or for a cell of a table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Correction {
    pub before: String,
    pub after: String,
}

/// A comment and what takes its place. New ones take nobody's, and nothing takes that of a deleted one.
pub type NewComment = (Option<Comment>, Option<Comment>);

/// How the agent signs its comments.
pub(crate) const AGENT: &str = "AI";

impl Project {
    /// Adds comments to those that a document has already. Returns the quotes that it does not have, which are left out.
    pub fn comment(&self, name: &str, comments: Vec<Comment>) -> Result<Vec<String>> {
        let document = self.documents.load(name, None)?;
        let text = seen(&document);
        let reader = Reader::new(&text, document.latex());
        let (mut found, mut missing) = (Vec::new(), Vec::new());
        for comment in comments {
            let whole = comment.quote.is_empty();
            let quote = whole.then(String::new);
            let Some(quote) = quote.or_else(|| reader.quote(&comment.quote)) else {
                missing.push(comment.quote);
                continue;
            };
            let comment = Comment {
                quote,
                text: comment.text.trim().to_string(),
                ..comment
            };
            if !comment.text.is_empty() {
                found.push(comment);
            }
        }
        self.documents.note(name, |all| {
            for comment in found {
                if !all.contains(&comment) {
                    all.push(comment);
                }
            }
        })?;
        Ok(missing)
    }

    /// Changes single comments and leaves the others, which may be newer than what the user sees. Returns all of them.
    pub fn change_comments(&self, name: &str, changes: Vec<NewComment>) -> Result<Vec<Comment>> {
        self.documents.note(name, |all| {
            for (old, new) in changes {
                let place = old.and_then(|old| all.iter().position(|one| *one == old));
                match (place, new) {
                    (Some(place), Some(new)) => all[place] = new,
                    (Some(place), None) => drop(all.remove(place)),
                    (None, new) => all.extend(new),
                }
            }
            all.clone()
        })
    }

    /// Writes the corrections in some comments into the document, as a version of the user. Those that it does not take
    /// stay beside it. Returns how many it took.
    pub fn correct(&self, name: &str, chosen: &[Comment]) -> Result<usize> {
        let Document {
            mut text, version, ..
        } = self.documents.load(name, None)?;
        let mut done = Vec::new();
        for comment in chosen {
            let next = comment.correction.as_ref();
            let next = next.and_then(|correction| corrected(&text, &comment.quote, correction));
            if let Some(next) = next {
                text = next;
                done.push(comment);
            }
        }
        if !done.is_empty() {
            self.documents.rewrite(name, version, &text, &self.files)?;
            self.documents
                .note(name, |all| all.retain(|comment| !done.contains(&comment)))?;
        }
        Ok(done.len())
    }
}

/// The text of a document with its citations, but without the commands of LaTeX.
pub(crate) fn seen(document: &Document) -> String {
    if document.latex() {
        latex::plain(&document.text)
    } else {
        document.text.clone()
    }
}

/// The text without what is only there for the program that draws it.
fn as_read(text: &str, latex: bool, numbers: bool) -> String {
    static NUMBERS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^[ \t]*(?:\d{1,9}[.)][ \t]+|#+[ \t]+)").unwrap());
    let text = CITATION.replace_all(text, " ");
    if latex {
        return latex::plain(&text);
    }
    let text = if numbers {
        text
    } else {
        NUMBERS.replace_all(&text, "").into_owned().into()
    };
    text.replace("<br>", " ").replace("**", "").replace('`', "")
}

/// A part of a document that somebody copied, as the reader sees it. They see the number of a source or the name of its
/// file, so only the longest part without a source can be found again.
fn passage(quote: &str, latex: bool, numbers: bool) -> String {
    static BREAKS: LazyLock<Regex> = LazyLock::new(|| {
        let citation = CITATION.as_str();
        Regex::new(&format!(
            r"(?ms){citation}|^[ \t]*```.*?(?:^[ \t]*```[ \t]*$|\z)"
        ))
        .unwrap()
    });
    let parts = BREAKS.split(quote);
    let part = parts.max_by_key(|part| letters(part).len());
    let text = as_read(part.unwrap_or_default(), latex, numbers);
    let marks = |char: char| char.is_whitespace() || "|#>*-+,;•".contains(char);
    let words = text.replace(" | ", " ");
    let words = words.trim_matches(marks).split_whitespace();
    words.collect::<Vec<_>>().join(" ")
}

/// Finds in a document what a reader of it has marked.
pub(crate) struct Reader<'a> {
    text: &'a str,
    spelled: Spelled<'a>,
    latex: bool,
}

impl<'a> Reader<'a> {
    pub fn new(text: &'a str, latex: bool) -> Self {
        Self {
            text,
            spelled: Spelled::new(text),
            latex,
        }
    }

    /// The words, and where they stand. A number before a line belongs to the text in a cell, but not in a list.
    fn known(&self, words: &str) -> Option<(String, Vec<Range<usize>>)> {
        [true, false].into_iter().find_map(|numbers| {
            let words = passage(words, self.latex, numbers);
            let places = self.spelled.all(&words);
            (!places.is_empty()).then_some((words, places))
        })
    }

    /// The words themselves, or the longest part of them without a source in between.
    pub fn quote(&self, words: &str) -> Option<String> {
        let (words, places) = self.known(words)?;
        let place = self.spelled.range(places[0].clone());
        let part = passage(&self.text[place], self.latex, false);
        let same = letters(&part) == letters(&words);
        Some(if same { words } else { part })
    }

    /// How often they stand there.
    pub fn count(&self, words: &str) -> usize {
        self.known(words).map_or(0, |(_, places)| places.len())
    }
}

/// Words, and the ends of lines.
pub(crate) fn tokens(text: &str) -> Vec<&str> {
    let lines = text.trim().split('\n');
    let tokens = lines.flat_map(|line| ["\n"].into_iter().chain(line.split_whitespace()));
    tokens.skip(1).collect()
}

/// How a text is written in a document.
pub(crate) fn written(tokens: &[&str], table: bool) -> String {
    let mut text = String::new();
    for token in tokens {
        if *token == "\n" {
            text.push_str("<br>");
            continue;
        }
        if !text.is_empty() && !text.ends_with("<br>") {
            text.push(' ');
        }
        let token = token.replace('*', "\\*").replace('<', "\\<");
        text.push_str(&if table {
            token.replace('|', "\\|")
        } else {
            token
        });
    }
    text
}

/// The text of a document with other words in one place. Nothing when that would touch more than the words.
fn corrected(text: &str, quote: &str, correction: &Correction) -> Option<String> {
    let spelled = Spelled::new(text);
    let quotes = spelled.all(quote);
    let near = quotes.first()?.clone();
    let places = spelled.all(&correction.before);
    if quotes.len() > 1 && places.len() > 1 {
        return None;
    }
    // A quote of a table ends with the cell that is meant.
    let common = |place: &Range<usize>| {
        let end = place.end.min(near.end);
        end.saturating_sub(place.start.max(near.start))
    };
    let place = places.into_iter().max_by_key(common)?;
    let line = text[..spelled.range(place.clone()).start]
        .rsplit('\n')
        .next();
    let table = line.is_some_and(|line| line.trim_start().starts_with('|'));

    let (old, new) = (tokens(&correction.before), tokens(&correction.after));
    let mut count = place.start;
    let mut starts = vec![count];
    for token in &old {
        count += letters(token).len();
        starts.push(count);
    }
    let sign = |char: char| !char.is_alphanumeric();
    let before = |token: &str| token.len() - token.trim_start_matches(sign).len();
    let after = |token: &str| token.trim_end_matches(sign).len();
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for change in capture_diff_slices(similar::Algorithm::Myers, &old, &new) {
        let (from, to) = (change.old_range(), change.new_range());
        let mut words = written(&new[to], table);
        match change {
            DiffOp::Equal { .. } => continue,
            DiffOp::Insert { .. } if from.start == 0 => {
                let first = spelled.range(place.clone()).start;
                let sign = &old[0][..before(old[0])];
                let first = text[..first].strip_suffix(sign).map_or(first, str::len);
                edits.push((first..first, words + " "));
            }
            DiffOp::Insert { .. } => {
                let last = old[from.start - 1];
                if after(last) == 0 {
                    return None;
                }
                let end = spelled
                    .range(starts[from.start] - 1..starts[from.start])
                    .end;
                let sign = &last[after(last)..];
                let end = end + text[end..].strip_prefix(sign).map_or(0, |_| sign.len());
                let gap = if words.starts_with("<br>") { "" } else { " " };
                edits.push((end..end, format!("{gap}{words}")));
            }
            DiffOp::Delete { .. } | DiffOp::Replace { .. } => {
                let range = starts[from.start]..starts[from.end];
                if range.is_empty() {
                    return None;
                }
                let mut range = spelled.range(range);
                // Signs belong to the words, unless something else stands in between.
                let (first, last) = (old[from.start], old[from.end - 1]);
                let (first, last) = (
                    &first[..before(first)],
                    &last[after(last).min(last.len())..],
                );
                match text[..range.start].strip_suffix(first) {
                    Some(rest) => range.start = rest.len(),
                    None => words = words.strip_prefix(first).unwrap_or(&words).into(),
                }
                match text[range.end..].strip_prefix(last) {
                    Some(_) => range.end += last.len(),
                    None => words = words.strip_suffix(last).unwrap_or(&words).into(),
                }
                let part = &text[range.clone()];
                if part.contains(['|', '`', '\n', '<', '[']) || part.matches("**").count() % 2 == 1
                {
                    return None;
                }
                if words.is_empty() {
                    if text[range.end..].starts_with(' ') {
                        range.end += 1;
                    } else if text[..range.start].ends_with(' ') {
                        range.start -= 1;
                    }
                }
                edits.push((range, words));
            }
        }
    }
    let mut result = text.to_string();
    for (range, words) in edits.into_iter().rev() {
        result.replace_range(range, &words);
    }
    // Nothing else may have changed.
    let wanted = [
        &spelled.letters()[..place.start],
        &letters(&correction.after)[..],
        &spelled.letters()[place.end..],
    ];
    (Spelled::new(&result).letters() == wanted.concat()).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(quote: &str, text: &str) -> Comment {
        Comment {
            quote: quote.into(),
            text: text.into(),
            by: Some(AGENT.into()),
            correction: None,
        }
    }

    #[test]
    fn comments_of_the_agent_stand_at_words_that_the_reader_finds() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.txt"), "x\n").unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let text = "# SRS\n\n| BR01 | Hủy trước **24 giờ** [[a.txt:1]], đổi miễn phí |\n|---|---|\n| BR02 | Ca khám<br>20 phút |\n";
        project
            .documents
            .save("a.docx", text, &project.files)
            .unwrap();
        let own = Comment {
            by: None,
            ..note("SRS", "Đổi tên")
        };
        project
            .documents
            .save_comments("a.docx", std::slice::from_ref(&own))
            .unwrap();
        let missing = project.comment(
            "a.docx",
            vec![
                note(
                    "| BR01 | Hủy trước **24 giờ** [[a.txt:1]], đổi",
                    " Ai hủy? ",
                ),
                note("BR02 | Ca khám<br>20 phút |", "Ca đêm?"),
                note("Ca khám 30 phút", "Không có"),
                note("", "Thiếu chương phi chức năng"),
                note("| |", "Trống"),
                note("BR02", "  "),
            ],
        );
        assert_eq!(missing.unwrap(), ["Ca khám 30 phút", "| |"]);
        let found = project.documents.comments("a.docx");
        assert_eq!(
            found,
            [
                own,
                note("BR01 Hủy trước 24 giờ", "Ai hủy?"),
                note("BR02 Ca khám 20 phút", "Ca đêm?"),
                note("", "Thiếu chương phi chức năng")
            ]
        );
        // The same again changes nothing.
        project
            .comment("a.docx", vec![note("BR02 Ca khám 20 phút", "Ca đêm?")])
            .unwrap();
        assert_eq!(project.documents.comments("a.docx"), found);
        assert!(project.comment("b.docx", vec![]).is_err());
    }

    #[test]
    fn single_comments_change_without_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let (documents, files) = (&project.documents, &project.files);
        documents.save("a.docx", "# SRS\n\nMột\n", files).unwrap();
        let change = |changes: Vec<NewComment>| project.change_comments("a.docx", changes).unwrap();
        let [one, two, three] = ["1", "2", "3"].map(|text| note("Một", text));
        change(vec![(None, Some(one.clone()))]);
        // The agent notes something that the user has not seen yet.
        project.comment("a.docx", vec![two.clone()]).unwrap();
        let all = change(vec![(None, Some(three.clone()))]);
        assert_eq!(all, [one.clone(), two.clone(), three.clone()]);

        let other = note("Một", "khác");
        let all = change(vec![
            (Some(two), Some(other.clone())),
            (Some(one.clone()), None),
        ]);
        assert_eq!(all, [other.clone(), three.clone()]);
        // Nothing takes the place of one that is gone already, but the words of the user stay.
        let words = note("Một", "viết lại");
        let all = change(vec![
            (Some(one.clone()), None),
            (Some(one), Some(words.clone())),
        ]);
        assert_eq!(all, [other, three, words]);
        assert_eq!(documents.comments("a.docx"), all);
        assert!(project.change_comments("b.docx", vec![]).is_err());
    }

    #[test]
    fn corrections_change_words_and_nothing_else() {
        let text = "# SRS\n\nHủy trước **24 giờ** [[a.txt:1]], báo \"lễ tân\". Đổi lịch 24 giờ.\n\n\
            - Nhắc trước 24 giờ.\n\n| Mã | Quy tắc | Hạn |\n|---|---|---|\n| BR01 | Hủy lịch | 24 giờ |\n| BR02 | 1. Mở<br>2. Lưu | 24 giờ |\n";
        let change = |quote: &str, before: &str, after: &str| {
            let correction = Correction {
                before: before.into(),
                after: after.into(),
            };
            let result = corrected(text, quote, &correction)?;
            let changed = result.lines().zip(text.lines()).filter(|(a, b)| a != b);
            let changed: Vec<&str> = changed.map(|(line, _)| line).collect();
            assert_eq!(result.lines().count(), text.lines().count());
            Some(changed.join("\n"))
        };
        let paragraph = "Hủy trước 24 giờ, báo \"lễ tân\". Đổi lịch 24 giờ.";
        let quote = "báo \"lễ tân\". Đổi lịch 24 giờ.";
        let other = |after: &str| change(quote, paragraph, after);
        assert_eq!(
            other("Hủy trước 12 tiếng, báo \"quầy\" ngay. Đổi lịch 24 giờ|ngày*.").as_deref(),
            Some("Hủy trước **12 tiếng** [[a.txt:1]], báo \"quầy\" ngay. Đổi lịch 24 giờ|ngày\\*.")
        );
        assert_eq!(
            other("Được hủy trước 24 giờ, báo \"lễ tân\".").as_deref(),
            Some("Được hủy trước **24 giờ** [[a.txt:1]], báo \"lễ tân\".")
        );
        // The bold part would lose one of its ends.
        assert_eq!(
            other("Hủy sau 24 giờ, báo \"lễ tân\". Đổi lịch 24 giờ.").as_deref(),
            Some("Hủy sau **24 giờ** [[a.txt:1]], báo \"lễ tân\". Đổi lịch 24 giờ.")
        );
        assert_eq!(
            other("Hủy sau 1 ngày, báo \"lễ tân\". Đổi lịch 24 giờ."),
            None
        );
        // Of the same words in several places, those in the quote are meant.
        assert_eq!(
            change("BR02 1. Mở 2. Lưu 24 giờ", "24 giờ", "12 giờ | ngày").as_deref(),
            Some("| BR02 | 1. Mở<br>2. Lưu | 12 giờ \\| ngày |")
        );
        assert_eq!(
            change("2. Lưu", "1. Mở\n2. Lưu", "1. Mở\n2. Lưu\n3. Báo").as_deref(),
            Some("| BR02 | 1. Mở<br>2. Lưu<br>3. Báo | 24 giờ |")
        );
        assert_eq!(change("24 giờ", "24 giờ", "12 giờ"), None);
        assert_eq!(change("không có", "24 giờ", "12 giờ"), None);
    }

    #[test]
    fn corrections_that_fit_become_a_version_of_the_user() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let text = "# SRS\n\nHủy trước 24 giờ.\n";
        project
            .documents
            .save("a.docx", text, &project.files)
            .unwrap();
        let correct = |before: &str| Comment {
            correction: Some(Correction {
                before: before.into(),
                after: "Hủy trước 12 giờ.".into(),
            }),
            ..note("Hủy trước 24 giờ", "Đổi hạn")
        };
        let notes = [
            correct("Hủy trước 24 giờ."),
            correct("Hủy sau 24 giờ."),
            note("SRS", "?"),
        ];
        project.comment("a.docx", notes.to_vec()).unwrap();
        assert_eq!(project.correct("a.docx", &notes[..2]), Ok(1));
        let document = project.documents.load("a.docx", None).unwrap();
        assert_eq!(
            (document.version, &document.text[..]),
            (2, "# SRS\n\nHủy trước 12 giờ.\n")
        );
        assert_eq!(document.origin, Some(crate::Origin::User));
        assert_eq!(project.documents.comments("a.docx"), notes[1..]);
        assert_eq!(project.correct("a.docx", &notes[1..]), Ok(0));
        assert_eq!(project.documents.load("a.docx", None).unwrap().version, 2);
    }

    #[test]
    fn comments_stand_in_latex_too() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let text = "\\section{Quy tắc}\nHủy trước \\textbf{24 giờ}, phí 5\\%.\n";
        project
            .documents
            .save("a.pdf", text, &project.files)
            .unwrap();
        let quotes = ["Hủy trước \\textbf{24 giờ}, phí 5\\%.", "Quy tắc Hủy trước"];
        let notes = quotes.map(|quote| note(quote, "?")).to_vec();
        assert!(project.comment("a.pdf", notes).unwrap().is_empty());
        let found = project.documents.comments("a.pdf");
        assert_eq!(found[0].quote, "Hủy trước 24 giờ, phí 5%.");
    }

    #[test]
    fn comments_from_before_have_nobody_to_name() {
        let old: Comment = serde_json::from_str(r#"{"quote":"a","text":"b"}"#).unwrap();
        assert_eq!(old.by, None);
        assert_eq!(
            serde_json::to_string(&old).unwrap(),
            r#"{"quote":"a","text":"b"}"#
        );
    }
}
