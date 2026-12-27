//! Puts other words in the place of some, in all documents at once, without the AI.

use std::{ops::Range, sync::LazyLock};

use fuku_diagram::KINDS;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{Project, Result, documents::CITATION, latex, markdown::seen, terms::whole};

const LONGEST: usize = 200;
/// Places that the user can look through.
const MOST: usize = 2000;
/// Letters around the words that show where they stand.
const AROUND: usize = 60;
/// Stand around the words while the signs of the format go. No document has them.
const MARKS: [char; 2] = ['\u{fdd0}', '\u{fdd1}'];

/// What is not text for people: where links and pictures lead, what kind of diagram follows, and commands of LaTeX.
static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)\]\([^)\n]*\)|https?://[^\s|)>\]]+|^[ \t]*```.*$|\\(?:label|ref|includegraphics|input|cite|url|href|begin|end)(?:\[[^\]\n]*\])?\{[^}\n]*\}|\\[A-Za-z]+",
    )
    .unwrap()
});

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wanted {
    pub text: String,
    /// Large and small letters are different.
    pub exact: bool,
    /// Also inside of longer words.
    pub within: bool,
}

/// A place with the words, and some text around them as a reader sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    pub before: String,
    pub words: String,
    pub after: String,
}

/// All places in one document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Places {
    pub document: String,
    pub version: u32,
    pub places: Vec<Place>,
}

/// Places of a document that get the new words, by their numbers.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Picked {
    pub document: String,
    pub version: u32,
    pub places: Vec<usize>,
}

impl Wanted {
    fn regex(&self) -> Result<Regex> {
        let text = self.text.trim();
        if text.is_empty() || text.contains('\n') || text.chars().count() > LONGEST {
            return Err(format!(
                "Hãy nhập từ cần tìm, tối đa {LONGEST} chữ, trên một dòng."
            ));
        }
        if !self.within {
            return Ok(whole(text, self.exact));
        }
        let case = if self.exact { "" } else { "(?i)" };
        Regex::new(&format!("{case}{}", regex::escape(text))).map_err(|error| error.to_string())
    }

    /// Where the words stand in a text. Sources, addresses and commands stay as they are.
    fn ranges(&self, text: &str) -> Result<Vec<Range<usize>>> {
        let hidden = HIDDEN.find_iter(text).map(|found| found.range());
        let sources = CITATION.find_iter(text).map(|found| found.range());
        let closed: Vec<Range<usize>> = hidden.chain(sources).collect();
        let regex = self.regex()?;
        let found = regex.find_iter(text).map(|found| found.range());
        let open = |range: &Range<usize>| {
            let mut closed = closed.iter();
            closed.all(|one| range.end <= one.start || range.start >= one.end)
        };
        Ok(found.filter(open).collect())
    }

    /// The new words, written large where the old ones were.
    fn fitting(&self, new: &str, old: &str) -> String {
        let typed = self.text.trim();
        if self.exact || old == typed {
            return new.into();
        }
        let first = |text: &str| text.chars().next().unwrap_or(' ');
        let loud = |text: &str| {
            text.chars().filter(|char| char.is_uppercase()).count() > 1
                && !text.chars().any(char::is_lowercase)
        };
        if loud(old) && !loud(typed) {
            return new.to_uppercase();
        }
        let rest: String = new.chars().skip(1).collect();
        let (large, typed_large) = (first(old).is_uppercase(), first(typed).is_uppercase());
        if large && !typed_large {
            return first(new).to_uppercase().chain(rest.chars()).collect();
        }
        // A name such as OTP stays large.
        if !large && typed_large && !first(&rest).is_uppercase() {
            return first(new).to_lowercase().chain(rest.chars()).collect();
        }
        new.into()
    }
}

/// What a reader sees on both sides of the words, in the same line.
fn around(text: &str, range: &Range<usize>, form: Form) -> (String, String) {
    let line = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[range.end..].find('\n');
    let end = end.map_or(text.len(), |at| range.end + at);
    let (before, after) = (&text[line..range.start], &text[range.end..end]);
    let words = &text[range.clone()];
    let [open, close] = MARKS;
    let sides = |before: &str, after: &str| {
        let whole = form.seen(&format!("{before}{open}{words}{close}{after}"));
        let (before, rest) = whole.split_once(open)?;
        Some((near(before, true), near(rest.split_once(close)?.1, false)))
    };
    // Some of what commands contain is not in the text around them, such as the title on the cover.
    let inside = || {
        let start = before.rfind(['{', '[']).map_or(0, |at| at + 1);
        let stop = after.find(['}', ']']).unwrap_or(after.len());
        sides(&before[start..], &after[..stop])
    };
    sides(before, after).or_else(inside).unwrap_or_default()
}

/// Where the texts of the drawings of a document are.
fn drawings(text: &str, latex: bool) -> Vec<Range<usize>> {
    static FENCED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?ms)^[ \t]*```.*?(?:^[ \t]*```[ \t]*$|\z)").unwrap());
    if !latex {
        return FENCED.find_iter(text).map(|found| found.range()).collect();
    }
    let of = |kind| {
        let (begin, end) = (format!("\\begin{{{kind}}}"), format!("\\end{{{kind}}}"));
        let starts: Vec<_> = text.match_indices(&begin).map(|(at, _)| at).collect();
        let stop = move |at: usize| {
            text[at..]
                .find(&end)
                .map_or(text.len(), |length| at + length)
        };
        starts.into_iter().map(move |at| at..stop(at))
    };
    KINDS.into_iter().flat_map(of).collect()
}

/// How a line of a document is written.
#[derive(Clone, Copy)]
enum Form {
    Markdown,
    Latex,
    Diagram,
}

impl Form {
    fn seen(self, line: &str) -> String {
        match self {
            Self::Markdown => seen(line),
            Self::Latex => {
                static CELL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^\\])&").unwrap());
                latex::plain(&CELL.replace_all(&CITATION.replace_all(line, " "), "$1 · "))
            }
            Self::Diagram => {
                static ARROW: LazyLock<Regex> = LazyLock::new(|| Regex::new("[-=.]+>").unwrap());
                ARROW.replace_all(line, "→").replace('|', " · ")
            }
        }
    }
}

/// The end of a text, or its beginning, in whole words. The space beside the words stays.
fn near(text: &str, end: bool) -> String {
    static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
    let text = SPACE.replace_all(text, " ");
    let text = if end {
        text.trim_start()
    } else {
        text.trim_end()
    };
    let count = text.chars().count();
    if count <= AROUND {
        return text.into();
    }
    if end {
        let part: String = text.chars().skip(count - AROUND).collect();
        let part = part.split_once(' ').map_or(&part[..], |(_, words)| words);
        return format!("… {part}");
    }
    let part: String = text.chars().take(AROUND).collect();
    let part = part.rsplit_once(' ').map_or(&part[..], |(words, _)| words);
    format!("{part} …")
}

impl Project {
    /// All places with some words in the newest versions of the documents.
    pub fn places(&self, wanted: &Wanted) -> Result<Vec<Places>> {
        wanted.regex()?;
        let mut all = Vec::new();
        let mut count = 0;
        for name in self.documents.list() {
            let document = self.documents.load(&name, None)?;
            let ranges = wanted.ranges(&document.text)?;
            if ranges.is_empty() {
                continue;
            }
            count += ranges.len();
            if count > MOST {
                return Err(format!("Có hơn {MOST} chỗ. Hãy nhập cụm từ cụ thể hơn."));
            }
            let latex = document.latex();
            let drawings = drawings(&document.text, latex);
            let place = |range: Range<usize>| {
                let form = if drawings.iter().any(|one| one.contains(&range.start)) {
                    Form::Diagram
                } else if latex {
                    Form::Latex
                } else {
                    Form::Markdown
                };
                let (before, after) = around(&document.text, &range, form);
                let words = document.text[range].to_string();
                Place {
                    before,
                    words,
                    after,
                }
            };
            all.push(Places {
                places: ranges.into_iter().map(place).collect(),
                version: document.version,
                document: name,
            });
        }
        Ok(all)
    }

    /// Writes the new words in the chosen places. Every changed document gets a new version. Returns the documents with
    /// the versions they had before.
    pub fn replace(
        &self,
        wanted: &Wanted,
        new: &str,
        picked: &[Picked],
    ) -> Result<Vec<(String, u32)>> {
        let new = new.trim();
        if new.contains(['\n', '|', '`']) || new.contains("[[") || new.chars().count() > LONGEST {
            return Err(format!(
                "Từ mới dài tối đa {LONGEST} chữ, trên một dòng, không có dấu |, ` hoặc [[."
            ));
        }
        // All of them are looked at before the first one is changed.
        let mut changed = Vec::new();
        for Picked {
            document,
            version,
            places,
        } in picked.iter().filter(|one| !one.places.is_empty())
        {
            self.documents.decided(document)?;
            let known = self.documents.load(document, None)?;
            if known.version != *version {
                return Err(format!("\"{document}\" vừa có bản mới. Hãy tìm lại."));
            }
            let ranges = wanted.ranges(&known.text)?;
            let latex = document.ends_with(".pdf");
            let mut text = String::new();
            let mut from = 0;
            for (at, range) in ranges.into_iter().enumerate() {
                if !places.contains(&at) {
                    continue;
                }
                let word = wanted.fitting(new, &known.text[range.clone()]);
                text.push_str(&known.text[from..range.start]);
                text.push_str(&if latex {
                    fuku_latex::escape(&word)
                } else {
                    word
                });
                from = range.end;
            }
            text.push_str(&known.text[from..]);
            if text != known.text {
                changed.push((document, *version, text));
            }
        }
        for (name, version, text) in &changed {
            self.documents.rewrite(name, *version, text, &self.files)?;
        }
        let changed = changed.into_iter();
        Ok(changed
            .map(|(name, version, _)| (name.clone(), version))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(text: &str) -> Wanted {
        Wanted {
            text: text.into(),
            exact: false,
            within: false,
        }
    }

    fn texts(text: &str, wanted: &Wanted) -> Vec<String> {
        let ranges = wanted.ranges(text).unwrap().into_iter();
        ranges.map(|range| text[range].to_string()).collect()
    }

    #[test]
    fn only_words_for_people_are_found() {
        let text = "Khách hủy khách sạn [[khách.docx:3]] ![khách](khách.png) https://a.vn/khách khách.\n```flowchart\nkhách: A\n```\n";
        assert_eq!(
            texts(text, &wanted("khách")),
            ["Khách", "khách", "khách", "khách", "khách"]
        );
        let exact = Wanted {
            exact: true,
            ..wanted("Khách")
        };
        assert_eq!(texts(text, &exact), ["Khách"]);
        let within = Wanted {
            within: true,
            ..wanted("hác")
        };
        assert_eq!(texts("Khách khác", &within), ["hác", "hác"]);
        assert_eq!(
            texts(r"\section{Khách} \label{khách} \khach", &wanted("khách")),
            ["Khách"]
        );
        assert!(wanted("  ").regex().is_err());
    }

    #[test]
    fn the_text_around_a_place_is_what_a_reader_sees() {
        let sides = |text: &str, form| {
            let words = "cuộc hẹn";
            let at = text.find(words).unwrap();
            around(text, &(at..at + words.len()), form)
        };
        let both = |before: &str, after: &str| (before.to_string(), after.to_string());
        assert_eq!(
            sides(
                "# A\n- **Mở** [cuộc hẹn](a.md) `A_1` [[a.txt:3]], xem *lại*\nB",
                Form::Markdown
            ),
            both("Mở ", " A_1, xem lại")
        );
        assert_eq!(
            sides(
                "| **UC01** | Mở cuộc hẹn<br>từ lịch | | a \\| b |",
                Form::Markdown
            ),
            both("UC01 · Mở ", " từ lịch · a | b")
        );
        assert_eq!(
            sides(
                r"\textbf{UC01} & Mở \emph{cuộc hẹn} trong 10\% \& hơn & A \\",
                Form::Latex
            ),
            both("UC01 · Mở ", " trong 10% & hơn · A")
        );
        assert_eq!(
            sides(
                r"\cover{title={Quy trình cuộc hẹn}, kind={SRS}}",
                Form::Latex
            ),
            both("Quy trình ", "")
        );
        assert_eq!(
            sides("  Khách --> Hệ thống: Mở cuộc hẹn", Form::Diagram),
            both("Khách → Hệ thống: Mở ", "")
        );
        let (before, after) = sides(
            &format!("{}cuộc hẹn{}", "trước ".repeat(30), " phía sau".repeat(30)),
            Form::Markdown,
        );
        assert!(before.starts_with("… trước ") && before.ends_with("trước trước "));
        assert!(after.starts_with(" phía sau phía") && after.ends_with(" …"));
        assert!(before.chars().count() <= AROUND + 2 && after.chars().count() <= AROUND + 2);
    }

    #[test]
    fn drawings_are_found_in_both_kinds_of_documents() {
        let of = |text: &str, latex| {
            let found = drawings(text, latex).into_iter();
            found
                .map(|range| text[range].to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            of("A\n```states\nB\n```\nC\n```gantt\nD", false),
            ["```states\nB\n```", "```gantt\nD"]
        );
        assert_eq!(
            of(r"A \begin{states}B\end{states} \begin{itemize}", true),
            [r"\begin{states}B"]
        );
    }

    #[test]
    fn new_words_are_as_large_as_the_old_ones() {
        let small = wanted("cuộc hẹn");
        let fit = |wanted: &Wanted, old: &str| wanted.fitting("lịch hẹn", old);
        assert_eq!(fit(&small, "cuộc hẹn"), "lịch hẹn");
        assert_eq!(fit(&small, "Cuộc hẹn"), "Lịch hẹn");
        assert_eq!(fit(&small, "CUỘC HẸN"), "LỊCH HẸN");
        let large = wanted("Mã xác thực");
        assert_eq!(large.fitting("Mã OTP", "mã xác thực"), "mã OTP");
        assert_eq!(large.fitting("OTP", "mã xác thực"), "OTP");
    }

    #[test]
    fn chosen_places_of_all_documents_change_and_can_come_back() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let save = |name: &str, text: &str| {
            project.documents.next_turn();
            project.documents.save(name, text, &project.files).unwrap();
        };
        save(
            "A.docx",
            "# A\n\nCuộc hẹn đầu. Xem cuộc hẹn. Hủy cuộc hẹn.\n",
        );
        save(
            "B.xlsx",
            "# B\n\n| Mã | Tên |\n|---|---|\n| TC01 | Mở cuộc hẹn |\n",
        );
        save("C.docx", "# C\n\nKhông có gì.\n");
        let wanted = wanted("cuộc hẹn");
        let found = project.places(&wanted).unwrap();
        let counts: Vec<_> = found
            .iter()
            .map(|one| (&*one.document, one.places.len()))
            .collect();
        assert_eq!(counts, [("A.docx", 3), ("B.xlsx", 1)]);
        assert_eq!(found[0].places[1].before, "Cuộc hẹn đầu. Xem ");
        assert_eq!(found[0].places[1].after, ". Hủy cuộc hẹn.");

        let picked = |document: &str, version, places: &[usize]| Picked {
            document: document.into(),
            version,
            places: places.into(),
        };
        let all = [picked("A.docx", 1, &[0, 2]), picked("B.xlsx", 1, &[0])];
        assert!(project.replace(&wanted, "a|b", &all).is_err());
        let changed = project.replace(&wanted, "lịch hẹn", &all).unwrap();
        assert_eq!(changed, [("A.docx".into(), 1), ("B.xlsx".into(), 1)]);
        let text = |name| project.documents.load(name, None).unwrap().text;
        assert!(text("A.docx").contains("Lịch hẹn đầu. Xem cuộc hẹn. Hủy lịch hẹn."));
        assert!(text("B.xlsx").contains("| Mở lịch hẹn |"));
        // Somebody has written a new version since.
        let late = [picked("C.docx", 1, &[]), picked("A.docx", 1, &[0])];
        assert!(project.replace(&wanted, "ca khám", &late).is_err());
        assert_eq!(project.documents.load("C.docx", None).unwrap().version, 1);
    }
}
