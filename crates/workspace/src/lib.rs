//! A project folder the user chats about: its files, the documents written from them, and the conversations.

mod access;
mod agent;
mod api;
mod baseline;
mod casebook;
mod cases;
mod checks;
mod columns;
mod comments;
mod conflicts;
mod conversation;
mod cover;
mod documents;
mod dress;
mod excel;
mod files;
mod front;
mod grid;
mod handover;
mod html;
mod latex;
mod layout;
mod markdown;
mod mind;
mod open;
mod outline;
mod packed;
mod pdf_notes;
mod pictures;
mod powerpoint;
mod preface;
mod prototype;
mod quality;
mod questions;
mod readiness;
mod reading;
mod replace;
mod returned;
mod revert;
mod review;
mod runs;
mod sample;
mod screen_tests;
mod search;
mod sight;
mod skills;
mod slides;
mod sources;
mod spelled;
mod templates;
mod terms;
mod test_data;
mod title_page;
mod trace;
mod trash;
mod word;

use std::{io, path::Path, sync::Arc};

pub use access::{Access, Call};
pub use agent::{Chat, Message, Services, User};
pub use api::{Api, Call as ApiCall, CallPlace};
pub use baseline::{Baseline, Fate, Kept, Shift};
pub use comments::{Comment, Correction, NewComment};
pub use conflicts::{Conflict, Disputed, Recorded, Settling, Side, Spot, Stand};
pub use conversation::{
    Conversation, Conversations, Entry, Event, Heading, Hit, Question, Reverted, Spent, State,
    Step, Undone, Verdict,
};
pub use documents::{Citation, Document, Documents, Listed, Origin, Stage, Standing, Version};
pub use files::{Files, Found, whole};
pub use front::{
    Backdrops, Behind, Chosen, Front, NewFront, Preview, Shown, StagedFront, Words, Written,
};
pub use fuku_diagram::Diagram;
pub use fuku_latex::{Latex, Problem};
pub use fuku_template::{house::Page, stage::Scene, view::Paper};
pub use handover::{Handed, Holds, Kinds, Process, Program, Wishes};
pub use mind::{Memory, Mind, Part, Portion};
pub use open::{Facts, Point};
pub use outline::{Outline, Section};
pub use quality::{Fault, Quality, Remark};
pub use questions::{Answered, Asked, Posed, Questions, Replies};
pub use readiness::{Checked, Finding, Matter};
pub use reading::{Passage, Reading, ReadingError};
pub use replace::{Picked, Place, Places, Wanted};
pub use returned::{Filled, Reply, Returned};
pub use revert::Change;
pub use review::Review;
pub use runs::{
    About, Choice, Counts, Instruction, Listing, Mark, Opened, Outcome, Pick, Run, Severity, Test,
    Testable, Wording,
};
pub use sample::write_sample;
pub use search::Mention;
pub use sight::Sight;
pub use skills::{Loaded, Skill, Skills, id_of, read_bundle, unzip};
pub use slides::{
    Area, Deck, Part as SlidePart, PartLook, Places as SlidePlaces, Slide, SlideKind, Staged,
};
pub use sources::{Now, Outdated, Source};
pub use templates::{Template, Templates};
pub use terms::{Misused, Term};
pub use trace::{
    Altered, Confirmed, Link, Loose, Subject, Told, Traced, Tracing,
    impact::{Affected, Ground, Impact, Sort, Tie},
    retest::{Candidate, Cause, Last, Proposal, Reason, Since, Touched, Wanted as WantedTest},
};
pub use trash::{Deleted, Kind, Trash};
pub use word::{Look, Margins};

use front::Fronts;
use latex::Printer;
use packed::packed;
use runs::Runs;

/// Folder inside the project where Fuku keeps its own files.
const OWN: &str = ".fuku";
const INSTRUCTIONS: &str = "instructions.md";
/// The agent reads them with every conversation.
const LONGEST_INSTRUCTIONS: usize = 10_000;

/// Messages for the user or the agent, in Vietnamese.
pub type Result<T, E = String> = std::result::Result<T, E>;

pub struct Project {
    pub files: Arc<Files>,
    pub documents: Documents,
    pub conversations: Arc<Conversations>,
    pub trash: Arc<Trash>,
    /// What versions of documents say about their ids.
    seen: Arc<trace::Seen>,
    fronts: Arc<Fronts>,
    runs: Arc<Runs>,
}

impl Project {
    /// Without `latex`, documents in LaTeX can be written but not turned into PDF files.
    pub fn open(folder: &Path, latex: Option<Arc<Latex>>) -> Result<Arc<Self>> {
        let files = Files::open(folder)?;
        let own = files.root().join(OWN);
        let prepare = || -> io::Result<()> {
            std::fs::create_dir_all(&own)?;
            // Conversations and drafts must not end up in the project's repository by accident.
            std::fs::write(own.join(".gitignore"), "*\n")
        };
        prepare().map_err(|error| format!("Không ghi được vào thư mục này: {error}"))?;
        Ok(Arc::new(Self {
            documents: Documents::new(
                own.join("documents"),
                Printer::new(latex, own.join("cache")),
            ),
            conversations: Arc::new(Conversations::new(own.join("conversations"))),
            trash: Arc::new(Trash::open(own.join("trash"))),
            seen: Arc::default(),
            runs: Arc::new(Runs::new(&own)),
            fronts: Arc::new(Fronts::new(own)),
            files: Arc::new(files),
        }))
    }

    /// The same project with the documents as the agent proposes them.
    pub(crate) fn proposing(&self) -> Arc<Self> {
        Arc::new(Self {
            files: Arc::clone(&self.files),
            documents: self.documents.proposing(),
            conversations: Arc::clone(&self.conversations),
            trash: Arc::clone(&self.trash),
            seen: Arc::clone(&self.seen),
            fronts: Arc::clone(&self.fronts),
            runs: Arc::clone(&self.runs),
        })
    }

    /// Follows what the user has chosen for all projects: how Word files look, files the agent must not see, and the
    /// name that stands on documents.
    pub fn configure(&self, look: &Look, private: &[String], author: &str) {
        self.documents.set_look(look.clone());
        self.files.set_private(private);
        self.fronts.set_author(author);
    }

    /// Lets the project use the Word files of companies that the user has for all projects.
    pub fn share_templates(&self, templates: Arc<Templates>) {
        self.fronts.share(templates);
    }

    /// Returns the id to bring it back with.
    pub fn delete_document(&self, name: &str) -> Result<String> {
        self.documents.delete(name, &self.trash)
    }

    /// Returns the id to bring it back with.
    pub fn delete_conversation(&self, id: &str) -> Result<String> {
        self.documents.withdraw(id, None);
        self.conversations.delete(id, &self.trash)
    }

    /// Takes something out of the trash. Returns the name of the document or the id of anything else.
    pub fn bring_back(&self, id: &str) -> Result<(Kind, String)> {
        let deleted = self.trash.find(id)?;
        let name = match deleted.kind {
            Kind::Document => self.documents.bring_back(&deleted, &self.trash),
            Kind::Conversation => self.conversations.bring_back(&deleted, &self.trash),
            Kind::Run => self.runs.bring_back(&deleted, &self.trash),
        };
        Ok((deleted.kind, name?))
    }

    /// Documents with sources that have changed since, and how many.
    pub fn outdated(&self) -> Vec<(String, usize)> {
        let count = |name: String| {
            let count = self.documents.outdated(&name, &self.files).ok()?.len();
            (count > 0).then_some((name, count))
        };
        self.documents
            .list()
            .into_iter()
            .filter_map(count)
            .collect()
    }

    /// All documents as Word, Excel and PDF files in one zip file, and what is wrong with those that are left out.
    pub fn export_all(&self, sources: bool) -> Result<(Vec<u8>, Vec<String>)> {
        let (mut written, mut problems) = (Vec::new(), Vec::new());
        for name in self.documents.list() {
            match self.export(&name, None, sources) {
                Ok(data) => written.push((name, data)),
                Err(problem) => problems.push(format!("{name}: {problem}")),
            }
        }
        let data = packed(&written).map_err(|error| format!("Không tạo được file zip: {error}"))?;
        Ok((data, problems))
    }

    /// What was said in a conversation, as a Word file.
    pub fn export_conversation(&self, conversation: &Conversation) -> Result<Vec<u8>> {
        word::write(
            &conversation.document(),
            &self.files,
            &self.documents.look(),
        )
    }

    /// What the user wants the agent to keep to in this project.
    pub fn instructions(&self) -> String {
        std::fs::read_to_string(self.files.root().join(OWN).join(INSTRUCTIONS)).unwrap_or_default()
    }

    pub fn save_instructions(&self, text: &str) -> Result<()> {
        if text.chars().count() > LONGEST_INSTRUCTIONS {
            return Err(format!(
                "Quy ước dài quá {LONGEST_INSTRUCTIONS} chữ. Hãy để phần dài trong một file của dự án."
            ));
        }
        std::fs::write(self.files.root().join(OWN).join(INSTRUCTIONS), text)
            .map_err(|error| format!("Không lưu được quy ước: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    fn unzipped_bytes(data: &[u8], name: &str) -> Vec<u8> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let mut found = Vec::new();
        let mut file = zip.by_name(name).unwrap();
        file.read_to_end(&mut found).unwrap();
        found
    }

    fn unzipped(data: &[u8], name: &str) -> String {
        String::from_utf8(unzipped_bytes(data, name)).unwrap()
    }

    #[test]
    fn deleted_things_can_be_brought_back() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let save = |text: &str| {
            let saved = project.documents.save("a.docx", text, &project.files);
            assert_eq!(saved, Ok(vec![]));
            project.documents.next_turn();
        };
        save("một");
        save("hai");
        project.delete_document("a.docx").unwrap();
        assert!(project.documents.list().is_empty() && project.delete_document("a.docx").is_err());
        save("mới");
        let mut conversation = Conversation {
            title: "Viết SRS".into(),
            ..Conversation::default()
        };
        project.conversations.save(&mut conversation).unwrap();
        project.delete_conversation(&conversation.id).unwrap();
        assert!(project.conversations.list().is_empty());

        // It is still there after Fuku was closed.
        drop(project);
        let project = Project::open(folder.path(), None).unwrap();
        for deleted in project.trash.list() {
            let (kind, name) = project.bring_back(&deleted.id).unwrap();
            match kind {
                Kind::Document => {
                    assert_eq!(name, "a (khôi phục).docx");
                    let document = project.documents.load(&name, None).unwrap();
                    assert_eq!((&document.text[..], document.latest), ("hai", 2));
                }
                Kind::Run => panic!("there was no run"),
                Kind::Conversation => {
                    let found = project.conversations.load(&name).unwrap();
                    assert_eq!(found.title, "Viết SRS");
                }
            }
            assert!(project.bring_back(&deleted.id).is_err());
        }
        assert_eq!(project.trash.list(), []);

        project.delete_document("a.docx").unwrap();
        project.trash.empty().unwrap();
        assert_eq!(project.trash.list(), []);
        project.delete_document("a (khôi phục).docx").unwrap();
        let about = folder.path().join(OWN).join("trash");
        let about = about.join(&project.trash.list()[0].id).join("about.json");
        let text = std::fs::read_to_string(&about).unwrap();
        let old = text.replace(r#""deleted":"#, r#""deleted":1,"was":"#);
        std::fs::write(&about, old).unwrap();
        assert_eq!(Project::open(folder.path(), None).unwrap().trash.list(), []);
    }

    #[test]
    fn everything_can_be_exported_at_once() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("notes.txt"), "Hạn 24 giờ").unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        for (name, text) in [
            ("a.docx", "# A\n\nHạn 24 giờ [[notes.txt:1]]"),
            ("b.xlsx", "| A |\n|---|\n| 1 |"),
            ("c.pdf", "\\foo"),
        ] {
            project.documents.save(name, text, &project.files).unwrap();
        }
        for sources in [true, false] {
            let (data, _) = project.export_all(sources).unwrap();
            let text = unzipped(&unzipped_bytes(&data, "a.docx"), "word/document.xml");
            assert!(text.contains("Hạn 24 giờ"));
            assert_eq!(text.contains("notes.txt"), sources);
        }
        let (data, problems) = project.export_all(false).unwrap();
        let zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        let mut names: Vec<_> = zip.file_names().map(Result::unwrap).collect();
        names.sort_unstable();
        assert_eq!(names, ["a.docx", "b.xlsx"]);
        assert!(problems.len() == 1 && problems[0].starts_with("c.pdf: "));
    }

    #[test]
    fn pictures_go_into_word_and_excel() {
        use image::ImageFormat;
        let folder = tempfile::tempdir().unwrap();
        for (name, format) in [("a b.png", ImageFormat::Png), ("c.jpg", ImageFormat::Jpeg)] {
            let data = pictures::tests::sample(900, 1800, format);
            std::fs::write(folder.path().join(name), data).unwrap();
        }
        let project = Project::open(folder.path(), None).unwrap();
        let text =
            "# A\n\n![Màn hình](a b.png)\n\n*Hình 1*\n\n- Bước\n  ![\"B\"](c.jpg)\n\n![](x.png)\n";
        let problems = project.documents.save("a.docx", text, &project.files);
        assert_eq!(
            problems.unwrap(),
            ["Ảnh chưa chèn được. Không có file \"x.png\" trong dự án."]
        );
        let data = project
            .documents
            .export("a.docx", None, &project.files, true);
        let data = data.unwrap();
        let document = unzipped(&data, "word/document.xml");
        // 380 points high.
        assert_eq!(document.matches(r#"cx="2413000" cy="4826000""#).count(), 4);
        assert!(document.contains("descr=\"Màn hình\"") && document.contains("[Thiếu ảnh x.png]"));
        let parts = unzipped(&data, "word/_rels/document.xml.rels");
        assert!(parts.contains("media/image1.png") && parts.contains("media/image2.jpg"));

        project
            .documents
            .save("a.xlsx", text, &project.files)
            .unwrap();
        let data = project
            .documents
            .export("a.xlsx", None, &project.files, true);
        let zip = zip::ZipArchive::new(std::io::Cursor::new(data.unwrap())).unwrap();
        assert!(
            zip.file_names()
                .any(|name| name.unwrap() == "xl/media/image1.png")
        );
    }
}
