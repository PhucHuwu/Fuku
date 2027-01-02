//! Lets the agent give a document the look of a file that the user names, and tells it what that file is like.

use std::{collections::BTreeMap, fmt::Write as _, fs};

use fuku_template::{
    casebook::Casebook,
    house::{Chapter, Field, Held, House, Naming, Needs, Role, Shape},
    stage::{Scene, Stage},
};

use super::{Fronts, Own, load, store, trimmed};
use crate::{
    Project, Result,
    documents::{PDF, check_name},
    templates::{check, free_name, is_deck, is_template, is_workbook, opens, suits},
    title_page::KEYS,
};

/// Lines about the structure of a sample. More are read in the file itself.
const MOST_CHAPTERS: usize = 140;
/// Names of the columns of one table.
const MOST_NAMES: usize = 14;
/// Letters of a name.
const LONGEST: usize = 70;
/// How LaTeX calls headings, from the top.
const LEVELS: [&str; 5] = [
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];

/// Where the agent gets what a file is like.
struct Told<'a> {
    latex: bool,
    values: &'a BTreeMap<Role, String>,
}

impl Fronts {
    /// Takes a file into the project, and returns the name that it has there.
    fn take(&self, name: &str, data: &[u8]) -> Result<String> {
        opens(name, data)?;
        let places: Vec<_> = self.places().collect();
        let name = free_name(name, data, &places);
        if places.iter().all(|place| place.read(&name).is_none()) {
            self.own.put(&name, data, &Default::default())?;
        }
        Ok(name)
    }
}

impl Project {
    /// Gives a document, which need not be there yet, the look of a file of the project or of one that Fuku has.
    /// Returns what the agent has to know to write for it.
    pub(crate) fn follow(&self, name: &str, sample: &str) -> Result<String> {
        check_name(name)?;
        let sample = sample.trim();
        let known = |file: &str| {
            is_template(file) && suits(file, name) && self.fronts.template(file).is_ok()
        };
        let design = if known(sample) && self.files.content(sample).is_err() {
            sample.to_string()
        } else {
            let file = sample.rsplit(['/', '\\']).next().unwrap_or_default();
            check(file).map_err(|error| format!("{error} Only such files have a look that Fuku can follow. Read this one with read_file, follow its structure, section names and column names, and tell the user that a Word, Excel or PowerPoint file of it would give the look, too."))?;
            if !suits(file, name) {
                let kind = if is_workbook(name) {
                    "an Excel"
                } else if is_deck(name) {
                    "a PowerPoint"
                } else {
                    "a Word"
                };
                return Err(format!(
                    "\"{name}\" can only follow {kind} file. Read \"{sample}\" with read_file and follow its structure, section names and column names."
                ));
            }
            self.fronts.take(file, &self.files.content(sample)?)?
        };
        let mut own: Own = load(&self.front_file(name));
        let common = self.fronts.common();
        let written = self.documents.newest().contains_key(name);
        let (mut chosen, mut values) = if written {
            let known = self.known(name, None)?;
            (known.chosen(), known.values)
        } else {
            let chosen = own.chosen.clone().or_else(|| common.of(name).clone());
            let mut values = common.values;
            values.extend(own.values.clone());
            values.insert(Role::Author, self.fronts.author());
            (chosen.unwrap_or_default(), values)
        };
        // Version, date and status are always known.
        for role in [Role::Title, Role::Version, Role::Date, Role::Status] {
            values.entry(role).or_insert_with(|| "?".into());
        }
        let (data, choices) = self.fronts.template(&design)?;
        let failed = |error| format!("{design}: {error}");
        let told = Told {
            latex: name.ends_with(PDF),
            values: &values,
        };
        let about = if is_workbook(name) {
            told.workbook(&Casebook::open(&data).map_err(failed)?)
        } else if is_deck(name) {
            told.deck(&Stage::open(&data, &choices).map_err(failed)?)
        } else {
            told.word(House::open(&data, &choices).map_err(failed)?)
        };
        chosen.design.clone_from(&design);
        own.chosen = Some(chosen);
        let folder = self.documents.folder(name);
        fs::create_dir_all(folder).map_err(|error| format!("Không lưu được bìa: {error}"))?;
        store(&self.front_file(name), &own)?;
        Ok(format!("\"{name}\" now follows \"{design}\". {about}"))
    }
}

fn short(text: &str) -> String {
    let text = text.trim();
    let mut cut: String = text.chars().take(LONGEST).collect();
    if cut.len() < text.len() {
        cut.push('…');
    }
    cut
}

fn listed(names: impl Iterator<Item = String>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

impl Told<'_> {
    fn word(&self, mut house: House) -> String {
        let (needs, contents) = (house.needs(), house.lists_contents());
        let (shape, chapters) = (house.shape(), house.chapters());
        let mut told = String::from(
            "Fuku takes its cover, headers and footers, fonts, headings, numbers, lists, tables and captions from that file when it makes the finished one. Never imitate any of this with commands or formatting of your own, and do not type numbers of headings, tables or figures.\n",
        );
        self.front(&mut told, &needs, contents);
        self.names(&mut told, &shape);
        for warning in house.warnings() {
            let _ = writeln!(told, "- About the file: {warning}");
        }
        if !chapters.is_empty() {
            told.push_str("\nStructure of the sample. Write the same chapters in the same order with the same names, columns and way of forming IDs, filled with what this project is about. Repeat what the sample repeats for each function, screen or interface. Leave out only what does not fit, and tell the user.\n");
            self.structure(&mut told, &chapters);
        }
        told.push_str("\nRead the sample with read_file before you write: its wording, how detailed it is, and how its tables and diagrams are filled count as much as the names of its chapters.");
        told
    }

    /// What stands on the first pages.
    fn front(&self, told: &mut String, needs: &Needs, contents: bool) {
        let name = |role: &Role| match KEYS.iter().find(|(_, known)| known == role) {
            Some((key, _)) if self.latex => (*key).to_string(),
            _ => role.name().to_string(),
        };
        let is_known = |role: &&Role| !trimmed(self.values, **role).is_empty();
        let shown = needs
            .roles
            .iter()
            .filter(|role| !matches!(role, Role::Date | Role::Status));
        let (known, unknown): (Vec<_>, Vec<_>) = shown.partition(is_known);
        if !needs.roles.is_empty() {
            let place = if self.latex {
                "\\cover{…}"
            } else {
                "the # heading and the table of facts below it"
            };
            let _ = write!(
                told,
                "- Its first pages show facts about the document. Fuku fills them from {place}: {}.",
                listed(known.into_iter().map(name))
            );
            if !unknown.is_empty() {
                let _ = write!(
                    told,
                    " Not known yet: {}. Look for them in the project. Leave out what you do not find, and name it to the user at the end.",
                    listed(unknown.into_iter().map(name))
                );
            }
            told.push('\n');
        } else if self.latex {
            told.push_str("- It has no cover. Still write \\cover{title={…}}, so that Fuku knows the name of the document.\n");
        }
        if !needs.history.is_empty() {
            let fields = listed(
                needs
                    .history
                    .iter()
                    .map(|field| field_name(*field).to_string()),
            );
            let _ = writeln!(
                told,
                "- It has a table of changes ({fields}). Fuku writes the first line itself. Only if there are more changes, write a table \"Lịch sử thay đổi\" with these columns before the first chapter, and Fuku moves it to its place."
            );
        }
        let contents = match (contents, self.latex) {
            (true, _) => "- Fuku makes the table of contents as in the sample.",
            (false, true) => "- It has no table of contents. Leave out \\tableofcontents.",
            (false, false) => "- It has no table of contents. Leave out [TOC].",
        };
        let _ = writeln!(told, "{contents}");
    }

    /// How tables and pictures are named.
    fn names(&self, told: &mut String, shape: &Shape) {
        let like = |naming: &Naming| {
            let number = match &naming.chapter {
                Some(sign) => format!("2{sign}1"),
                None => "1".into(),
            };
            let place = if naming.above { "above" } else { "below" };
            format!("\"{} {number}{}…\" {place}", naming.word, naming.sign)
        };
        match (self.latex, shape.titled, &shape.tables) {
            (true, true, _) => told.push_str("- Its tables have their name in a row above the names of the columns: write \\begin{datatable}[Tên bảng]{…}{…}, for every table.\n"),
            (false, true, _) => told.push_str("- Its tables have their name in a row above the names of the columns: write that row as | Tên bảng | | |, with the names of the columns in bold in the next row.\n"),
            (true, false, Some(naming)) => {
                let _ = writeln!(told, "- Its tables have a caption, {} them: write \\begin{{datatable}}[Tên bảng]{{…}}{{…}}.", like(naming));
            }
            (false, false, Some(naming)) => {
                let _ = writeln!(told, "- Its tables have a caption, {} them.", like(naming));
            }
            (true, false, None) => told.push_str("- Its tables have no names: write \\begin{datatable}{…}{…} without [ ].\n"),
            (false, false, None) => told.push_str("- Its tables have no captions.\n"),
        }
        if let Some(naming) = &shape.pictures {
            let _ = writeln!(
                told,
                "- Its pictures have a caption, {} them.",
                like(naming)
            );
        }
    }

    fn structure(&self, told: &mut String, chapters: &[Chapter]) {
        for chapter in chapters.iter().take(MOST_CHAPTERS) {
            let title = short(&chapter.title);
            let parts = listed(chapter.parts.iter().map(held));
            let parts = if parts.is_empty() {
                String::new()
            } else {
                format!(" ({parts})")
            };
            let _ = match chapter.level {
                0 => writeln!(told, "Before the first chapter:{parts}"),
                level if self.latex => {
                    let name = LEVELS[level.min(LEVELS.len()) - 1];
                    writeln!(told, "\\{name}{{{title}}}{parts}")
                }
                level => writeln!(told, "{} {title}{parts}", "#".repeat(level + 1)),
            };
        }
        if let Some(more) = chapters
            .len()
            .checked_sub(MOST_CHAPTERS)
            .filter(|more| *more > 0)
        {
            let _ = writeln!(
                told,
                "… and {more} more headings. Read them with read_file."
            );
        }
    }

    fn deck(&self, stage: &Stage) -> String {
        let mut told = String::from(
            "Fuku writes the slides of this document into that file: its masters, layouts, colours, fonts, logo and footer stay, and its own slides go. Never imitate any of this. Write the slides as the skill for slides says, and Fuku puts them on the layout that suits them.\n",
        );
        let board = &stage.boards[&Scene::Open];
        let _ = writeln!(
            told,
            "- Its slides are {} × {} points, and titles have {} × {} of it. Keep titles short.",
            stage.width, stage.height, board.title.width, board.title.height
        );
        for warning in &stage.warnings {
            let _ = writeln!(told, "- Tell the user about the file: {warning}");
        }
        told.push_str("Read the sample with read_file before you write: what it says on which slide, in which order, and how briefly. Follow that when the user wants the same kind of presentation.");
        told
    }

    fn workbook(&self, book: &Casebook) -> String {
        let needs = book.needs();
        let mut told = format!(
            "Fuku writes the test cases of this document into that file: its cover, its summary with formulas, and one sheet for each sheet that you write, in the look of its test sheets. Its columns for test cases are: {}. Use the same names for your columns, and write everything else as the skill for test cases says.\n",
            listed(book.columns().into_iter())
        );
        let unknown = needs
            .roles
            .iter()
            .filter(|role| trimmed(self.values, **role).is_empty());
        let unknown = listed(unknown.map(|role| role.name().to_string()));
        if !unknown.is_empty() {
            let _ = writeln!(
                told,
                "- Its cover also shows what is not known yet: {unknown}. The user can fill it in at the arrow next to the export button, \"Mẫu Excel của công ty\" (\"The company's Excel template\" in the English interface)."
            );
        }
        told.push_str("Read the sample with read_file before you write: how it groups the test cases, forms IDs and words steps and expected results.");
        told
    }
}

fn held(part: &Held) -> String {
    match part {
        Held::Text => "text".into(),
        Held::Name(name) => format!("small heading \"{}\"", short(name)),
        Held::List => "list".into(),
        Held::Picture => "picture".into(),
        Held::Table {
            name,
            names,
            by_rows,
        } => {
            let shown = names.iter().take(MOST_NAMES).map(|name| short(name));
            let mut shown = shown.collect::<Vec<_>>().join(" | ");
            if names.len() > MOST_NAMES {
                shown.push_str(" | …");
            }
            let kind = if *by_rows {
                "table with the rows"
            } else {
                "table"
            };
            let name = if name.is_empty() {
                String::new()
            } else {
                format!(" \"{}\"", short(name))
            };
            format!("{kind}{name}: {shown}")
        }
    }
}

fn field_name(field: Field) -> &'static str {
    match field {
        Field::Version => "version",
        Field::Date => "date",
        Field::Author => "author",
        Field::Content => "what changed",
        Field::Part => "part of the document",
        Field::Kind => "kind of change",
        Field::Source => "source",
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::tests::{Desk, desk, form, sheets};

    /// A project with a sample among its files.
    fn with_sample() -> Desk {
        let desk = desk(&[]);
        form(desk.folder.path());
        desk
    }

    #[test]
    fn a_document_gets_the_look_of_a_file_before_it_is_written() {
        let desk = with_sample();
        let project = &desk.project;
        let told = project.follow("SRS.pdf", "Mẫu công ty.docx").unwrap();
        assert!(told.contains("\\cover{…}: title, version"), "{told}");
        assert!(told.contains("Not known yet: project"), "{told}");
        assert!(told.contains("\n\\section{Vé tháng} (text)"), "{told}");
        assert!(
            project.documents.list().is_empty(),
            "nothing is written yet"
        );
        desk.save("SRS.pdf", "\\cover{title={SRS}}\n\n\\section{A}\n");
        let front = project.front("SRS.pdf").unwrap();
        assert_eq!(front.chosen.design, "Mẫu công ty.docx");
        assert!(!front.everywhere);
        // The same in Word, for one that is there.
        desk.save("SRS.docx", "# SRS\n\n## A\n");
        let told = project.follow("SRS.docx", "Mẫu công ty.docx").unwrap();
        assert!(told.contains("\n## Vé tháng (text)"), "{told}");
        assert_eq!(
            project.front("SRS.docx").unwrap().chosen.design,
            "Mẫu công ty.docx"
        );
    }

    #[test]
    fn a_sample_is_taken_once_under_its_own_name() {
        let desk = with_sample();
        let project = &desk.project;
        let designs = || -> Vec<String> {
            let all = project.fronts.templates();
            all.into_iter().map(|template| template.name).collect()
        };
        project.follow("A.pdf", "Mẫu công ty.docx").unwrap();
        project.follow("B.pdf", "Mẫu công ty.docx").unwrap();
        assert_eq!(designs(), ["Mẫu công ty.docx"]);
        // Another file with the same name.
        let inner = desk.folder.path().join("khác");
        fs::create_dir(&inner).unwrap();
        desk.save("Khác.docx", "# Khác\n\n## B\n");
        let other = project.export("Khác.docx", None, false).unwrap();
        fs::write(inner.join("Mẫu công ty.docx"), other).unwrap();
        project.follow("C.pdf", "khác/Mẫu công ty.docx").unwrap();
        assert_eq!(designs().len(), 2, "{:?}", designs());
        // The first one can be named without a file in the project.
        fs::rename(
            desk.folder.path().join("Mẫu công ty.docx"),
            inner.join("x.docx"),
        )
        .unwrap();
        project.follow("D.pdf", "Mẫu công ty.docx").unwrap();
        assert_eq!(designs().len(), 2);
    }

    #[test]
    fn test_cases_follow_a_workbook() {
        let desk = with_sample();
        sheets(desk.folder.path());
        let project = &desk.project;
        let told = project.follow("Test.xlsx", "Mẫu kịch bản.xlsx").unwrap();
        assert!(
            told.contains("Mục đích kiểm thử, Các bước thực hiện"),
            "{told}"
        );
        for (document, sample, says) in [
            (
                "Test.xlsx",
                "Mẫu công ty.docx",
                "can only follow an Excel file",
            ),
            (
                "SRS.pdf",
                "Mẫu kịch bản.xlsx",
                "can only follow a Word file",
            ),
            (
                "Slide.pptx",
                "Mẫu công ty.docx",
                "can only follow a PowerPoint file",
            ),
            ("SRS.pdf", "ghi chú.txt", "Read this one with read_file"),
            ("SRS.pdf", "Không có.docx", "Không có.docx"),
        ] {
            let error = project.follow(document, sample).unwrap_err();
            assert!(error.contains(says), "{document} ← {sample}: {error}");
        }
    }
}
