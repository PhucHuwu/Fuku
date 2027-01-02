//! Looks for words in conversations, documents, and the files they are written from.

use std::sync::Arc;

use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::{
    Files, Project, Reading,
    checks::{Line, lines_of},
    files::fold,
    markdown::without_sources,
};

/// What the user looks for.
pub(crate) struct Words {
    text: String,
    /// Accents that are given count.
    exact: bool,
}

fn lower(text: &str) -> String {
    text.nfc().collect::<String>().to_lowercase()
}

impl Words {
    pub(crate) fn are_in(&self, text: &str) -> bool {
        self.place(text).is_some()
    }

    /// Whether they stand there by themselves, and not as a part of longer ones.
    pub(crate) fn stand_in(&self, text: &str) -> bool {
        let text = if self.exact { lower(text) } else { fold(text) };
        let word = |char: Option<char>| char.is_some_and(char::is_alphanumeric);
        let (first, last) = (
            word(self.text.chars().next()),
            word(self.text.chars().last()),
        );
        text.match_indices(&self.text).any(|(at, found)| {
            let (before, after) = (&text[..at], &text[at + found.len()..]);
            !(first && word(before.chars().last()) || last && word(after.chars().next()))
        })
    }

    /// The number of letters before them.
    fn place(&self, text: &str) -> Option<usize> {
        // Neither changes the number of letters, apart from rare ones where the excerpt starts a little off.
        let text = if self.exact { lower(text) } else { fold(text) };
        let at = text.find(&self.text)?;
        Some(text[..at].chars().count())
    }

    /// Some of the line around them.
    pub(crate) fn excerpt(&self, line: &str) -> String {
        const BEFORE: usize = 30;
        const LONGEST: usize = 120;
        let start = self.place(line).unwrap_or(0).saturating_sub(BEFORE);
        let mut text: String = line.nfc().skip(start).take(LONGEST).collect();
        if start > 0 {
            text.insert(0, '…');
        }
        if line.nfc().count() > start + LONGEST {
            text.push('…');
        }
        text
    }
}

/// Accents may be left out. When there are some, they are only ignored if nothing is found with them.
pub(crate) fn search<T>(wanted: &str, look: impl Fn(&Words) -> Vec<T>) -> Vec<T> {
    let (typed, plain) = (lower(wanted.trim()), fold(wanted.trim()));
    let look = |text: &str, exact| {
        let text = text.to_owned();
        look(&Words { text, exact })
    };
    if plain.is_empty() {
        return Vec::new();
    }
    let found = if typed == plain {
        Vec::new()
    } else {
        look(&typed, true)
    };
    if found.is_empty() {
        look(&plain, false)
    } else {
        found
    }
}

/// A document or file with the words in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mention {
    pub name: String,
    /// The first passage of a file with them, from 1 on.
    pub first: usize,
    /// How many paragraphs, rows and lines have them.
    pub count: usize,
    /// The first words with some text around them.
    pub excerpt: String,
}

/// Files that people read. Code has so many words that everything would be found in it.
const READ: [&str; 9] = [
    "docx", "xlsx", "xls", "pptx", "pdf", "txt", "md", "csv", "html",
];
const MOST: usize = 20;

fn mention<'a>(name: &str, texts: impl Iterator<Item = &'a str>, words: &Words) -> Option<Mention> {
    let mut found = texts.enumerate().filter(|(_, text)| words.are_in(text));
    let (first, text) = found.next()?;
    // It may be long and have lines of its own.
    let line = text.lines().find(|line| words.are_in(line));
    Some(Mention {
        name: name.into(),
        first: first + 1,
        count: 1 + found.count(),
        excerpt: words.excerpt(line.unwrap_or(text)).replace(" | ", " · "),
    })
}

/// Those with the most places come first.
fn sorted(mut found: Vec<Mention>) -> Vec<Mention> {
    found.sort_by(|one, other| (other.count, &one.name).cmp(&(one.count, &other.name)));
    found.truncate(MOST);
    found
}

impl Project {
    /// Documents with the words in their newest version.
    pub fn search_documents(&self, wanted: &str) -> Vec<Mention> {
        let read = |name: String| {
            let mut document = self.documents.load(&name, None).ok()?;
            document.text = without_sources(&document.text);
            Some((name, lines_of(&document, &self.files)))
        };
        let documents: Vec<_> = self.documents.list().into_iter().filter_map(read).collect();
        search(wanted, |words| {
            let look = |(name, lines): &(String, Vec<Line>)| {
                // The columns are named in every row, but stand there once.
                let heads = lines.chunk_by(|one, other| one.table == other.table);
                let heads = heads.filter_map(|rows| Some(&rows.first()?.head[..]));
                let texts = heads.chain(lines.iter().map(|line| &line.text[..]));
                mention(name, texts.filter(|text| !text.is_empty()), words)
            };
            sorted(documents.iter().filter_map(look).collect())
        })
    }
}

impl Files {
    /// Documents of the project, and those for reference, with the words in their text.
    pub fn mentions(&self, wanted: &str) -> Vec<Mention> {
        let files = self.readable();
        search(wanted, |words| {
            let look = |(path, reading): &(String, Arc<Reading>)| {
                let texts = reading.passages.iter().map(|passage| &passage.text[..]);
                mention(path, texts, words)
            };
            sorted(files.iter().filter_map(look).collect())
        })
    }

    /// The files that people read, with their text.
    pub(crate) fn readable(&self) -> Vec<(String, Arc<Reading>)> {
        let references = self.list_references().into_iter();
        let references = references.filter_map(|(_, files)| files).flatten();
        let read = |path: String| {
            let (_, end) = path.rsplit_once('.')?;
            let reads = READ.contains(&&end.to_lowercase()[..]);
            let reading = reads.then(|| self.read(&path).ok())??;
            Some((path, reading))
        };
        let files = self.list().into_iter().chain(references);
        files.filter_map(|file| read(file.path)).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn accents_count_when_they_are_given() {
        let texts = ["Bản nháp", "Của bạn", "Bàn 3", "Hòa giải"];
        let found = |wanted: &str| {
            search(wanted, |words| {
                let all = texts.into_iter();
                all.filter(|text| words.are_in(text)).collect()
            })
        };
        assert_eq!(found(" ban "), texts[..3]);
        assert_eq!(found("BẠN"), ["Của bạn"]);
        assert_eq!(found("ba\u{323}n"), ["Của bạn"]);
        // There are two ways to write this word.
        assert_eq!(found("hoà"), ["Hòa giải"]);
        assert!(found("bún").is_empty() && found(" ").is_empty());
        let words = Words {
            text: "đổi".into(),
            exact: true,
        };
        let excerpt = words.excerpt(&format!("{}Đổi lịch {}", "a ".repeat(40), "b".repeat(200)));
        assert!(excerpt.starts_with("…a a ") && excerpt.contains("a Đổi lịch b"));
        assert_eq!(excerpt.chars().count(), 122);
    }

    #[test]
    fn words_are_found_in_documents_and_files() {
        let folder = tempfile::tempdir().unwrap();
        let put = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
        put("Biên bản.txt", "Họp lần 1\n\nBệnh nhân được đổi lịch.\n");
        put("lich.ts", "// đổi lịch\n");
        let project = Project::open(folder.path(), None).unwrap();
        let save = |name: &str, text: &str| {
            project.documents.save(name, text, &project.files).unwrap();
        };
        save(
            "SRS.docx",
            "# SRS\n\nBệnh nhân **đổi** lịch trước 24 giờ [[Biên bản.txt:3]].\n\n| Mã | Quy tắc |\n|---|---|\n| BR-01 | Đổi lịch một lần |\n| BR-02 | Không đổi bác sĩ |\n\n```sequence\nA -> B: đổi lịch\n```\n",
        );
        save(
            "Quy trình.pdf",
            "\\section{Đổi lịch}\nLễ tân \\textbf{gọi} lại.\n",
        );
        let found = |wanted: &str| -> Vec<(String, usize, String)> {
            let found = project.search_documents(wanted).into_iter();
            found
                .map(|one| (one.name, one.count, one.excerpt))
                .collect()
        };
        let row = |name: &str, count, excerpt: &str| (name.into(), count, excerpt.into());
        assert_eq!(
            found(" doi lich "),
            [
                row("SRS.docx", 2, "Bệnh nhân đổi lịch trước 24 giờ."),
                row("Quy trình.pdf", 1, "Đổi lịch"),
            ]
        );
        assert_eq!(
            found("br-02"),
            [row("SRS.docx", 1, "BR-02 · Không đổi bác sĩ")]
        );
        assert_eq!(found("Quy tắc"), [row("SRS.docx", 1, "Mã · Quy tắc")]);
        assert_eq!(found("GỌI lại").len(), 1);
        assert!(found("textbf").is_empty() && found(" ").is_empty());
        // Code is left out, and a file is opened where the words are.
        let [file] = &project.files.mentions("đổi lịch")[..] else {
            panic!();
        };
        assert_eq!((&file.name[..], file.first), ("Biên bản.txt", 3));
        assert!(project.files.mentions("").is_empty());
    }
}
