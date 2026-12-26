//! Makes PDF files from the LaTeX that an agent writes.
//!
//! LaTeX is a programming language that can read and write any file of the computer. The agent may have been told
//! something by a file it has read, so its text only reaches the compiler after `source` has checked every command.

mod compile;
mod source;

pub use compile::{Latex, Pdf, main_file, style_files};
pub use source::{Behind, DIAGRAMS, File, Outside, Sample, Source, prepare};

/// How the documents look.
pub const STYLE: &str = include_str!("../style/fuku.sty");
/// Draws the look of a `Sample` on top of that.
pub const SAMPLE_STYLE: &str = include_str!("../style/sample.sty");

/// Something that has to be corrected in the text, in Vietnamese as far as it does not come from LaTeX.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Line in the text of the agent, starting at 1.
    pub line: Option<usize>,
    pub text: String,
}

impl Problem {
    pub fn new(line: impl Into<Option<usize>>, text: impl Into<String>) -> Self {
        Self {
            line: line.into(),
            text: text.into(),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(out, "Dòng {line}: {}", self.text),
            None => out.write_str(&self.text),
        }
    }
}

/// Text that shows up in a document as it is written here.
pub fn escape(text: &str) -> String {
    let mut escaped = String::new();
    for char in text.chars() {
        match char {
            '\\' => escaped.push_str("\\textbackslash{}"),
            '~' => escaped.push_str("\\textasciitilde{}"),
            '^' => escaped.push_str("\\textasciicircum{}"),
            '#' | '$' | '%' | '&' | '_' | '{' | '}' => {
                escaped.push('\\');
                escaped.push(char);
            }
            // Long paths need places where a line may end.
            '/' => escaped.push_str("/\\allowbreak{}"),
            char if char.is_control() => escaped.push(' '),
            char => escaped.push(char),
        }
    }
    escaped
}
