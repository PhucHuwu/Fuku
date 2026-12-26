//! The words of a project: what they mean, and which other words documents must not use instead.

use std::{fmt::Write as _, fs, path::PathBuf};

use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Project, Result, checks::Line, replace::Wanted};

const TERMS: &str = "terms.json";
const MOST: usize = 300;
const LONGEST_NAME: usize = 80;
const LONGEST_MEANING: usize = 400;
/// Bytes that every conversation gets. The agent reads the others in the file of terms with a tool.
const LONGEST_TOLD: usize = 6000;

/// A term of the project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Term {
    /// The word to use, for example `Lịch hẹn`.
    pub name: String,
    /// Its meaning in this project, one short sentence in the language of the documents.
    #[serde(default)]
    pub meaning: String,
    /// Other words for the same that documents must not use, for example `cuộc hẹn`, `booking`. Fuku replaces them with
    /// the right word everywhere, so give only complete words that can be replaced in any sentence. No fragments such as
    /// `cuộc hẹn của`, and no words that also mean something else.
    #[serde(default)]
    pub avoid: Vec<String>,
}

/// A word that documents use instead of a term.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Misused {
    /// The term.
    pub name: String,
    pub word: String,
    pub count: usize,
}

impl Term {
    fn told(&self) -> String {
        let mut text = self.name.clone();
        if !self.meaning.is_empty() {
            let _ = write!(text, ": {}", self.meaning);
        }
        if !self.avoid.is_empty() {
            let _ = write!(text, " (không viết: {})", self.avoid.join(", "));
        }
        text
    }
}

fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// In one line, without what is empty or there twice.
fn cleaned(term: Term) -> Term {
    let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = line(&term.name);
    let mut avoid: Vec<String> = Vec::new();
    for word in term.avoid.iter().map(|word| line(word)) {
        if !word.is_empty() && !same(&word, &name) && avoid.iter().all(|one| !same(one, &word)) {
            avoid.push(word);
        }
    }
    Term {
        meaning: line(&term.meaning),
        name,
        avoid,
    }
}

impl Project {
    fn terms_file(&self) -> PathBuf {
        self.files.root().join(crate::OWN).join(TERMS)
    }

    pub fn terms(&self) -> Vec<Term> {
        let data = fs::read(self.terms_file()).ok();
        let terms = data.and_then(|data| serde_json::from_slice(&data).ok());
        terms.unwrap_or_default()
    }

    pub fn save_terms(&self, terms: Vec<Term>) -> Result<()> {
        let mut terms: Vec<Term> = terms.into_iter().map(cleaned).collect();
        terms.retain(|term| !term.name.is_empty());
        if terms.len() > MOST {
            return Err(format!("Mỗi dự án có tối đa {MOST} thuật ngữ."));
        }
        let long = |text: &str, most| text.chars().count() > most;
        for (at, term) in terms.iter().enumerate() {
            let name = &term.name;
            if long(name, LONGEST_NAME) || term.avoid.iter().any(|word| long(word, LONGEST_NAME)) {
                return Err(format!("Mỗi từ dài tối đa {LONGEST_NAME} chữ."));
            }
            if long(&term.meaning, LONGEST_MEANING) {
                return Err(format!(
                    "Nghĩa của \"{name}\" dài quá {LONGEST_MEANING} chữ."
                ));
            }
            if terms[..at].iter().any(|other| same(&other.name, name)) {
                return Err(format!("Đã có thuật ngữ \"{name}\"."));
            }
            let mut others = terms.iter().filter(|other| !same(&other.name, name));
            let clash = others.find(|other| other.avoid.iter().any(|word| same(word, name)));
            if let Some(other) = clash {
                return Err(format!(
                    "\"{name}\" đang là từ không được dùng của \"{}\".",
                    other.name
                ));
            }
        }
        terms.sort_by_key(|term| term.name.to_lowercase());
        let data = serde_json::to_vec_pretty(&terms).map_err(|error| error.to_string())?;
        fs::write(self.terms_file(), data)
            .map_err(|error| format!("Không lưu được thuật ngữ: {error}"))
    }

    /// Adds terms, or changes those that have the same name.
    pub(crate) fn add_terms(&self, new: Vec<Term>) -> Result<usize> {
        let count = new.len();
        let mut terms = self.terms();
        for term in new {
            match terms
                .iter_mut()
                .find(|known| same(&known.name, term.name.trim()))
            {
                Some(known) => *known = term,
                None => terms.push(term),
            }
        }
        self.save_terms(terms)?;
        Ok(count)
    }

    /// What every conversation gets.
    pub(crate) fn describe_terms(&self) -> String {
        let terms = self.terms();
        let mut told = String::new();
        for (at, term) in terms.iter().enumerate() {
            let line = term.told();
            if told.len() + line.len() > LONGEST_TOLD {
                let _ = writeln!(told, "- … và {} thuật ngữ khác", terms.len() - at);
                break;
            }
            let _ = writeln!(told, "- {line}");
        }
        told
    }

    /// How often documents use other words than the project has agreed on.
    pub fn misused_words(&self) -> Result<Vec<Misused>> {
        let mut found = Vec::new();
        for term in self.terms() {
            for word in term.avoid {
                let wanted = Wanted {
                    text: word.clone(),
                    exact: false,
                    within: false,
                };
                let places = self.places(&wanted)?;
                let count = places.iter().map(|one| one.places.len()).sum();
                if count > 0 {
                    found.push(Misused {
                        name: term.name.clone(),
                        word,
                        count,
                    });
                }
            }
        }
        Ok(found)
    }

    /// Lines that use another word than the project has agreed on.
    pub(crate) fn wrong_words(&self, lines: &[Line]) -> Vec<String> {
        let mut found = Vec::new();
        for term in self.terms() {
            for word in &term.avoid {
                let words = whole(word, false);
                let count: usize = { lines.iter() }
                    .map(|line| words.find_iter(&line.text).count())
                    .sum();
                if count > 0 {
                    found.push(format!("\"{word}\" ({count} chỗ), dùng \"{}\"", term.name));
                }
            }
        }
        found
    }
}

/// Finds words, but not inside of longer ones.
pub(crate) fn whole(words: &str, exact: bool) -> Regex {
    let edge = |char: Option<char>| match char {
        Some(char) if char.is_alphanumeric() => r"\b",
        _ => "",
    };
    let (start, end) = (edge(words.chars().next()), edge(words.chars().next_back()));
    let case = if exact { "" } else { "(?i)" };
    Regex::new(&format!("{case}{start}{}{end}", regex::escape(words))).expect("escaped words")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(name: &str, avoid: &[&str]) -> Term {
        Term {
            name: name.into(),
            meaning: String::new(),
            avoid: avoid.iter().map(|word| word.to_string()).collect(),
        }
    }

    #[test]
    fn terms_are_kept_told_and_checked() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        assert!(project.describe_terms().is_empty());
        let visit = term(" Lịch  hẹn ", &["cuộc hẹn", "Cuộc hẹn", "lịch hẹn", ""]);
        let visit = Term {
            meaning: "Giờ khám đã giữ".into(),
            ..visit
        };
        project
            .save_terms(vec![term("Người bệnh", &["khách"]), visit])
            .unwrap();
        assert_eq!(
            project.describe_terms(),
            "- Lịch hẹn: Giờ khám đã giữ (không viết: cuộc hẹn)\n- Người bệnh (không viết: khách)\n"
        );
        let text = "# Đặt lịch\n\nKhách xem cuộc hẹn. Khách hủy cuộc hẹn, khách sạn thì không.\n";
        project
            .documents
            .save("SRS.docx", text, &project.files)
            .unwrap();
        let report = project.check("SRS.docx").unwrap();
        assert!(
            report.contains("\"cuộc hẹn\" (2 chỗ), dùng \"Lịch hẹn\""),
            "{report}"
        );

        project
            .add_terms(vec![term("lịch hẹn", &["booking"]), term("Ca khám", &[])])
            .unwrap();
        let names: Vec<_> = project.terms().into_iter().map(|term| term.name).collect();
        assert_eq!(names, ["Ca khám", "lịch hẹn", "Người bệnh"]);
    }

    #[test]
    fn terms_that_contradict_each_other_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        for wrong in [
            vec![term("Lịch hẹn", &[]), term("lịch hẹn", &[])],
            vec![term("Lịch hẹn", &["ca khám"]), term("Ca khám", &[])],
            vec![term(&"a".repeat(81), &[])],
        ] {
            assert!(project.save_terms(wrong).is_err());
        }
        assert!(project.terms().is_empty());
    }
}
