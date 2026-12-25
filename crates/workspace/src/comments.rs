//! What is noted beside the text of a document, by the user, the agent, or somebody who got the document.

use serde::{Deserialize, Serialize};

use crate::{Document, Project, Result, documents::CITATION, latex};

/// It waits beside the document until the user sends it to the agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    /// The part, as the reader sees it. Empty when it is about the whole document.
    pub quote: String,
    pub text: String,
    /// Who noted it. Nothing for the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// How the agent signs its comments.
pub(crate) const AGENT: &str = "AI";

impl Project {
    /// Adds comments to those that a document has already. Returns the quotes that it does not have, which are left out.
    pub fn comment(&self, name: &str, comments: Vec<Comment>) -> Result<Vec<String>> {
        let document = self.documents.load(name, None)?;
        let whole = letters(&as_read(&document.text, document.latex()));
        let mut all = self.documents.comments(name);
        let mut missing = Vec::new();
        for comment in comments {
            let quote = passage(&comment.quote, &document);
            let text = comment.text.trim().to_string();
            if !whole.contains(&letters(&quote)) || (quote.is_empty() != comment.quote.is_empty()) {
                missing.push(comment.quote);
                continue;
            }
            let comment = Comment {
                quote,
                text,
                by: comment.by,
            };
            if !comment.text.is_empty() && !all.contains(&comment) {
                all.push(comment);
            }
        }
        self.documents.save_comments(name, &all)?;
        Ok(missing)
    }
}

/// Signs and spaces are often copied in another way.
fn letters(text: &str) -> String {
    let letters = text.chars().filter(|char| char.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// The text without what is only there for the program that draws it.
fn as_read(text: &str, latex: bool) -> String {
    let text = CITATION.replace_all(text, " ");
    if latex {
        latex::plain(&text)
    } else {
        text.replace("<br>", " ").replace("**", "").replace('`', "")
    }
}

/// A part of a document that somebody copied from its source, as the reader sees it. They see the number of a source or
/// the name of its file, so only the longest part without a source can be found again.
fn passage(quote: &str, document: &Document) -> String {
    let parts = CITATION.split(quote);
    let part = parts.max_by_key(|part| letters(part).len());
    let text = as_read(part.unwrap_or_default(), document.latex());
    let marks = |char: char| char.is_whitespace() || "|#>*-+,;".contains(char);
    let words = text.replace(" | ", " ");
    let words = words.trim_matches(marks).split_whitespace();
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(quote: &str, text: &str) -> Comment {
        Comment {
            quote: quote.into(),
            text: text.into(),
            by: Some(AGENT.into()),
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
