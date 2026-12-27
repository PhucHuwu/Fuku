//! Documents in LaTeX, in Fuku's own look or in that of a Word file.

use std::{iter, sync::Arc};

use fuku_latex::{Pdf, Problem};
use fuku_template::{house::Choices, mark};

use super::{Chosen, Known, Shown, without};
use crate::{
    Project, Result,
    documents::{PDF, SLIDES},
    dress::Model,
    latex::{self, Prepared},
    preface::{Opening as _, opening},
    title_page::TitlePage,
};

/// How wide the text is on a page of Fuku's own look, in points.
const ROOM: f32 = 453.0;

/// What a document in LaTeX looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub pdf: Vec<u8>,
    /// Paths of the cited files. The first one is number 1 in the document.
    pub sources: Vec<String>,
    /// What the user should know about its look.
    pub notices: Vec<String>,
}

/// A document that is ready to be made.
struct Typeset {
    prepared: Prepared,
    /// Fonts of the file that this computer does not have.
    missing: Vec<String>,
}

struct Printed {
    pdf: Arc<Pdf>,
    sources: Vec<String>,
    missing: Vec<String>,
    /// Why it does not look like the file that it should follow.
    trouble: Option<Trouble>,
}

struct Trouble {
    /// In words that everybody understands.
    notice: String,
    /// What LaTeX says, for the agent.
    problems: Vec<Problem>,
}

enum Failure {
    /// Something in the text has to be corrected.
    Text(Vec<Problem>),
    /// The file that the document follows is of no use.
    Look(String),
}

impl Failure {
    fn told(self) -> String {
        match self {
            Self::Text(problems) => told(&problems),
            Self::Look(problem) => problem,
        }
    }
}

fn told(problems: &[Problem]) -> String {
    let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    format!(
        "Tài liệu còn lỗi nên chưa dựng được PDF.\n{}",
        problems.join("\n")
    )
}

impl Printed {
    fn notices(&self) -> Vec<String> {
        let trouble = self.trouble.iter();
        let mut notices: Vec<String> = trouble.map(|trouble| trouble.notice.clone()).collect();
        if !self.missing.is_empty() {
            notices.push(format!(
                "Máy này không có phông {} của file mẫu, nên PDF dùng phông gần giống.",
                self.missing.join(", ")
            ));
        }
        notices
    }
}

impl Project {
    fn typeset(
        &self,
        known: &Known,
        chosen: &Chosen,
        choices: Option<Choices>,
        sources: bool,
    ) -> Result<Typeset, Failure> {
        let text = without(&known.document.text, sources);
        let first = opening(&known.document.name, &text);
        let host = self.host(known, chosen, choices, &*first);
        let (mut prepared, mut missing, mut room) = (None, Vec::new(), ROOM);
        if let Some(host) = host.map_err(Failure::Look)? {
            let left = first.leave(&host.needs, host.contents);
            let mut ready = latex::read(&left, &self.files).map_err(Failure::Text)?;
            room = host.house.room().width as f32 / 20.0;
            let model = Model {
                data: &host.data,
                house: host.house,
                facts: &host.facts,
                fits: chosen.cover().is_none(),
            };
            let look = self.documents.look();
            let dress = &self.fronts.dresses;
            let dress = dress.get(model, &host.choices, &self.files, &look);
            let dress = dress.map_err(Failure::Look)?;
            ready.wear(&dress.sample);
            missing.extend(dress.missing.iter().cloned());
            prepared = Some(ready);
        }
        let mut prepared = match prepared {
            Some(prepared) => prepared,
            None => {
                let changes = known.changes().map_or(&[][..], |changes| changes);
                let whole = TitlePage::read(&text).with_history(changes);
                latex::read(&whole, &self.files).map_err(Failure::Text)?
            }
        };
        if let Some(words) = chosen.words(known.stage) {
            prepared.put_behind(&words, mark::size(&words, room), chosen.hides_words());
        }
        Ok(Typeset { prepared, missing })
    }

    /// Makes the PDF. When that is not possible in the look of the file, it gets Fuku's own.
    fn print(
        &self,
        known: &Known,
        chosen: &Chosen,
        sources: bool,
    ) -> Result<Printed, Vec<Problem>> {
        let printer = self.documents.printer();
        let (why, problems) = match self.typeset(known, chosen, None, sources) {
            Err(Failure::Text(problems)) => return Err(problems),
            Err(Failure::Look(problem)) => (problem, Vec::new()),
            Ok(Typeset { prepared, missing }) => match printer.print(&prepared) {
                Ok(pdf) => {
                    return Ok(Printed {
                        pdf,
                        sources: prepared.sources,
                        missing,
                        trouble: None,
                    });
                }
                Err(problems) if chosen.design.is_empty() => return Err(problems),
                Err(problems) => (String::new(), problems),
            },
        };
        // Whoever wrote the text can only correct what is wrong there, and that shows without the file.
        let plain = Chosen {
            design: String::new(),
            ..chosen.clone()
        };
        let printed = self.print(known, &plain, sources)?;
        let notice = format!(
            "Chưa dựng được theo mẫu {}, nên tài liệu đang dùng kiểu của Fuku. {why}",
            chosen.design
        );
        Ok(Printed {
            trouble: Some(Trouble {
                notice: notice.trim_end().into(),
                problems,
            }),
            ..printed
        })
    }

    fn printed(
        &self,
        name: &str,
        version: Option<u32>,
        sources: bool,
    ) -> Result<Printed, Vec<Problem>> {
        let known = self.known(name, version);
        let known = known.map_err(|text| vec![Problem::new(None, text)])?;
        self.print(&known, &known.chosen(), sources)
    }

    /// A document in LaTeX as the reader sees it. The first time takes a few seconds.
    pub fn preview(
        &self,
        name: &str,
        version: Option<u32>,
        sources: bool,
    ) -> Result<Preview, Vec<Problem>> {
        let printed = self.printed(name, version, sources)?;
        Ok(Preview {
            pdf: printed.pdf.data.clone(),
            notices: printed.notices(),
            sources: printed.sources,
        })
    }

    /// What the agent should correct in a document that it has just saved, found by making the PDF or the slides.
    pub fn proofread(&self, name: &str) -> Vec<String> {
        if name.ends_with(SLIDES) {
            let deck = self.documents.deck(name, None, &self.files, true);
            return deck.map_or(Vec::new(), |deck| deck.remarks());
        }
        if !name.ends_with(PDF) {
            return Vec::new();
        }
        match self.printed(name, None, true) {
            Ok(printed) => {
                let remarks = printed.pdf.remarks.iter().map(ToString::to_string);
                let trouble = printed.trouble.iter().flat_map(|trouble| {
                    let problems = trouble.problems.iter().map(ToString::to_string);
                    iter::once(trouble.notice.clone()).chain(problems)
                });
                trouble.chain(remarks).collect()
            }
            Err(problems) => problems.iter().map(ToString::to_string).collect(),
        }
    }

    pub(super) fn export_pdf(
        &self,
        name: &str,
        version: Option<u32>,
        sources: bool,
    ) -> Result<Vec<u8>> {
        let printed = self.printed(name, version, sources);
        let printed = printed.map_err(|problems| told(&problems))?;
        Ok(printed.pdf.data.clone())
    }

    /// Everything that another LaTeX program needs, as a zip file.
    pub fn export_latex(&self, name: &str, version: Option<u32>) -> Result<Vec<u8>> {
        if !name.ends_with(PDF) {
            return Err("Tài liệu này không phải bản chuyên nghiệp (PDF).".into());
        }
        let known = self.known(name, version)?;
        let typeset = self.typeset(&known, &known.chosen(), None, true);
        latex::archive(&typeset.map_err(Failure::told)?.prepared)
    }

    /// The whole document in Fuku's own look, for one that has not been saved yet.
    pub(super) fn show_print(&self, known: &Known, chosen: &Chosen) -> Result<Shown> {
        let printed = self.print(known, chosen, false);
        let printed = printed.map_err(|problems| told(&problems))?;
        let first = TitlePage::read(&known.document.text);
        let changes = known.changes().cloned().unwrap_or_default();
        Ok(Shown {
            pdf: Some(printed.pdf.data.clone()),
            roles: first.roles(),
            history: first.takes_history().then_some(changes),
            contents: first.has_contents(),
            ..Shown::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::{Cursor, Read as _},
        path::Path,
        thread,
    };

    use fuku_latex::Latex;
    use fuku_template::house::{Change, Role};
    use zip::ZipArchive;

    use super::{
        super::{
            Behind, NewFront,
            tests::{Desk, design, desk, desk_with, form},
        },
        *,
    };

    const SRS: &str = "\\cover{title={SRS}, project={Thư viện}, version={0.1}}\n\\tableofcontents\n\\clearpage\n\n\\section{Giới thiệu}\n\nMô tả việc mượn sách.\n\n\\begin{datatable}[Vai trò]{l|X}{Mã & Tên}\nVT-01 & Thủ thư \\\\\\hline\n\\end{datatable}\n";

    /// A file of the source of a PDF.
    fn part(desk: &Desk, name: &str) -> Option<String> {
        let source = desk.project.export_latex("SRS.pdf", None).unwrap();
        let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
        let mut text = String::new();
        archive
            .by_name(name)
            .ok()?
            .read_to_string(&mut text)
            .unwrap();
        Some(text)
    }

    #[test]
    fn a_pdf_has_the_pages_of_the_file_that_it_follows() {
        let away = tempfile::tempdir().unwrap();
        let desk = desk(&[("SRS.pdf", SRS)]);
        assert!(
            part(&desk, "document.tex")
                .unwrap()
                .starts_with("\\cover{title={SRS}")
        );
        assert_eq!(part(&desk, "front.tex"), None);
        let template = desk.project.add_template(&form(away.path())).unwrap();
        desk.change("SRS.pdf", design(&template.name));
        let (text, front) = (
            part(&desk, "document.tex").unwrap(),
            part(&desk, "front.tex").unwrap(),
        );
        assert!(!text.contains("\\cover"), "{text}");
        assert_eq!(
            text.lines().count(),
            SRS.lines().count(),
            "problems name a line"
        );
        assert!(
            front.contains("Thư viện") && !front.contains("Bán vé"),
            "{front}"
        );
        assert!(
            part(&desk, "main.tex")
                .unwrap()
                .contains("\\usepackage{sample}")
        );
        // Without the file, the document still has its own look, and the user hears about it.
        desk.project.delete_template(&template.name).unwrap();
        assert!(
            desk.project
                .export_latex("SRS.pdf", None)
                .unwrap_err()
                .contains(&template.name)
        );
    }

    #[test]
    fn pdf_files_have_a_look_of_their_own_in_a_project() {
        let desk = desk(&[("SRS.pdf", SRS), ("SRS.docx", "# SRS\n"), ("Khác.pdf", SRS)]);
        desk.change("SRS.pdf", design("plain"));
        let chosen = |name: &str| desk.project.front(name).unwrap().chosen.design;
        assert_eq!(chosen("Khác.pdf"), "plain");
        assert_eq!(chosen("SRS.docx"), "");
    }

    #[test]
    fn words_stand_behind_a_pdf_until_it_is_approved() {
        let desk = desk(&[("SRS.pdf", SRS)]);
        desk.change("SRS.pdf", |new| new.chosen.behind = Behind::Draft);
        assert!(part(&desk, "main.tex").unwrap().contains("{BẢN NHÁP}\n"));
        let documents = &desk.project.documents;
        documents
            .set_stage("SRS.pdf", Some(crate::Stage::Approved))
            .unwrap();
        assert!(!part(&desk, "main.tex").unwrap().contains("fukubehind"));
    }

    #[test]
    fn facts_and_history_of_a_pdf_can_be_changed() {
        let desk = desk(&[("SRS.pdf", SRS)]);
        let rewritten = desk.change("SRS.pdf", |new| {
            new.values.insert(Role::Approver, "Minh".into());
            new.changes = Some(vec![Change {
                version: "0.1".into(),
                content: "Tạo mới".into(),
                ..Change::default()
            }]);
        });
        assert!(rewritten);
        let text = desk.text("SRS.pdf");
        assert!(
            text.starts_with(
                "\\cover{title={SRS}, project={Thư viện}, version={0.1}, approver={Minh}}"
            ),
            "{text}"
        );
        assert!(!text.contains("author="), "only Fuku knows that: {text}");
        // The history is no part of the text, but of the finished file.
        assert!(!text.contains("Tạo mới"));
        assert!(part(&desk, "document.tex").unwrap().contains("Tạo mới"));
    }

    /// `node engines/install.mjs tectonic latex` downloads the compiler.
    #[test]
    #[ignore = "needs the compiler"]
    fn a_pdf_looks_like_a_word_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let away = tempfile::tempdir().unwrap();
        let sample = form(away.path());
        let check = |look: &str| {
            let (engines, cache) = (
                root.join("engines"),
                root.join("target/latex cache – Nguyễn"),
            );
            // One compiler does one document after the other.
            let latex = Arc::new(Latex::new(&engines, cache));
            let desk = desk_with(Some(latex), &[("SRS.pdf", SRS)]);
            let template = desk.project.add_template(&sample).unwrap();
            desk.change("SRS.pdf", |new| {
                new.chosen.design = look.into();
                new.chosen.behind = Behind::Text("MẬT".into());
                new.changes = Some(vec![Change {
                    version: "0.1".into(),
                    content: "Tạo mới".into(),
                    ..Change::default()
                }]);
            });
            let preview = desk.project.preview("SRS.pdf", None, true);
            let preview = preview.unwrap_or_else(|problems| panic!("{look}: {problems:#?}"));
            assert_eq!(preview.notices, [""; 0], "{look}");
            assert_eq!(desk.project.proofread("SRS.pdf"), [""; 0], "{look}");
            fs::write(desk.folder.path().join("Bản in.pdf"), preview.pdf).unwrap();
            let text = desk.project.files.show("Bản in.pdf", 0).unwrap().text;
            for words in ["Thư viện", "Giới thiệu", "Thủ thư", "Vai trò", "MẬT"] {
                assert!(text.contains(words), "{look}: {words} in {text}");
            }
            // The file of the company has no table for the history.
            let shown = text.contains("Tạo mới");
            assert_eq!(shown, look != template.name, "{look}: {text}");
            // What the dialog shows before it is saved.
            let front = desk.project.front("SRS.pdf").unwrap();
            let new = NewFront {
                values: front.values,
                chosen: front.chosen,
                changes: front.changes,
                ..NewFront::default()
            };
            let shown = desk.project.show_front("SRS.pdf", &new).unwrap();
            // Pages after a file are shown without the compiler, which would take too long.
            assert_eq!(shown.pdf.is_some(), look.is_empty(), "{look}");
            assert_eq!(shown.front.pages.is_empty(), look.is_empty(), "{look}");
            assert!(shown.roles.contains(&Role::Version), "{look}");
            assert_eq!(shown.history.is_some(), look != template.name, "{look}");
        };
        // The first one leaves something behind that makes the others faster.
        check("");
        let check = &check;
        thread::scope(|scope| {
            for look in ["plain", "modern", "official", "Mẫu công ty.docx"] {
                scope.spawn(move || check(look));
            }
        });
    }
}
