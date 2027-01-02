//! Slides in the PowerPoint file of a company: which file a presentation follows, and what it looks like there.

use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    sync::{Arc, Mutex, PoisonError},
};

use fuku_template::{
    house::{Choices, Page},
    stage::{Layout, Scene, Stage},
};
use serde::Serialize;

use super::{Chosen, Fronts, Known, NewFront, Own, Shown, load, without};
use crate::{
    Project, Result, powerpoint,
    slides::{Deck, Staging},
    templates::is_template,
};

/// Files that are kept in memory. Every letter that somebody types draws a slide again.
const KEPT: usize = 4;
/// Slides of the preview.
const SHOWN: usize = 12;

#[derive(Default)]
pub(super) struct Stages(Mutex<Vec<Arc<Staging>>>);

/// What stands behind the words of slides.
#[derive(Clone, Debug)]
pub struct Backdrops {
    pub pages: BTreeMap<Scene, Page>,
    pub pictures: BTreeMap<String, Vec<u8>>,
}

/// What the user sees before choosing a file.
#[derive(Clone, Debug, Serialize)]
pub struct StagedFront {
    pub deck: Deck,
    /// Nothing for the look of Fuku.
    pub pages: BTreeMap<Scene, Page>,
    /// All that the user can choose, and those that are used.
    pub layouts: Vec<Layout>,
    pub chosen: BTreeMap<Scene, String>,
}

impl From<&Stage> for Backdrops {
    fn from(stage: &Stage) -> Self {
        let pages = stage.boards.iter();
        Self {
            pages: pages
                .map(|(scene, board)| (*scene, board.page.clone()))
                .collect(),
            pictures: stage.pictures.clone(),
        }
    }
}

impl Fronts {
    /// Reads a file of a company, if it has not been read already.
    fn stage(&self, name: &str, choices: Option<&Choices>) -> Result<Arc<Staging>> {
        let (data, saved) = self.template(name)?;
        let choices = choices.unwrap_or(&saved);
        let mut hasher = DefaultHasher::new();
        (name, &data, &choices.layouts).hash(&mut hasher);
        let key = format!("{:016x}", hasher.finish());
        let stages = || self.stages.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = stages().iter().find(|known| known.key == key).cloned();
        if let Some(known) = known {
            return Ok(known);
        }
        let stage = Stage::open(&data, choices).map_err(|error| format!("{name}: {error}"))?;
        let staging = Arc::new(Staging { key, stage });
        let mut stages = stages();
        if stages.len() >= KEPT {
            stages.remove(0);
        }
        stages.push(Arc::clone(&staging));
        Ok(staging)
    }
}

impl Project {
    /// The file of a company that a presentation is written into, if there is one.
    fn staging(&self, name: &str) -> Result<Option<Arc<Staging>>> {
        let own: Own = load(&self.front_file(name));
        let chosen = own.chosen.or_else(|| self.fronts.common().of(name).clone());
        self.staged(&chosen.unwrap_or_default(), None)
    }

    fn staged(&self, chosen: &Chosen, choices: Option<&Choices>) -> Result<Option<Arc<Staging>>> {
        let design = is_template(&chosen.design).then_some(&chosen.design);
        design
            .map(|design| self.fronts.stage(design, choices))
            .transpose()
    }

    /// The slides of a document as the reader sees them. A file that is gone is only missed when they are exported.
    pub fn deck(&self, name: &str, version: Option<u32>, sources: bool) -> Result<Deck> {
        let staging = self.staging(name).ok().flatten();
        self.documents
            .deck(name, version, &self.files, sources, staging.as_deref())
    }

    /// The slides of a text that nobody has saved yet.
    pub fn draw(&self, name: &str, text: &str) -> Deck {
        let staging = self.staging(name).ok().flatten();
        self.documents.draw(text, &self.files, staging.as_deref())
    }

    /// What stands behind the words of the slides of a document. Nothing when they have the look of Fuku.
    pub fn backdrops(&self, name: &str) -> Option<Backdrops> {
        let staging = self.staging(name).ok().flatten()?;
        Some(Backdrops::from(&staging.stage))
    }

    pub(super) fn export_deck(
        &self,
        name: &str,
        version: Option<u32>,
        sources: bool,
    ) -> Result<Vec<u8>> {
        let text = self.documents.load(name, version)?.text;
        let text = without(&text, sources);
        let staging = self.staging(name)?;
        let look = self.documents.look();
        powerpoint::write(&text, &self.files, &look, staging.as_deref())
    }

    /// The first slides of a document in a file that the user looks at.
    pub(super) fn show_deck(&self, known: &Known, new: &NewFront) -> Result<Shown> {
        let staging = self.staged(&new.chosen, Some(&new.choices))?;
        let text = without(&known.document.text, false);
        let mut deck = self.documents.draw(&text, &self.files, staging.as_deref());
        deck.slides.truncate(SHOWN);
        let mut shown = Shown::default();
        let mut front = StagedFront {
            deck,
            pages: BTreeMap::new(),
            layouts: Vec::new(),
            chosen: BTreeMap::new(),
        };
        if let Some(staging) = staging {
            let stage = &staging.stage;
            let behind = Backdrops::from(stage);
            front.pages = behind.pages;
            front.layouts.clone_from(&stage.layouts);
            front.chosen = stage.chosen();
            shown.front.pictures = behind.pictures;
            shown.front.warnings.clone_from(&stage.warnings);
        }
        shown.deck = Some(front);
        Ok(shown)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use fuku_template::read_slides;

    use super::*;
    use crate::{
        Look,
        front::tests::{Desk, desk},
    };

    const TALK: &str = "# Kickoff\n\nCho khách hàng\n\n## Việc\n\n- Một\n- Hai\n\n## Số liệu\n\n| Mã | Tên |\n|---|---|\n| UC01 | Mượn |\n\n> Nói chậm\n";

    /// Puts a presentation of a company into the folder of the project, and returns its name.
    fn company(desk: &Desk) -> &'static str {
        let look = Look {
            slide_font: "Arial".into(),
            slide_color: "#0f766e".into(),
            header: "Công ty X".into(),
            ..Look::default()
        };
        let files = &desk.project.files;
        let data = powerpoint::write("# Cũ\n\n## Trang cũ\n\n- Ý cũ\n", files, &look, None);
        fs::write(desk.folder.path().join("Mẫu.pptx"), data.unwrap()).unwrap();
        "Mẫu.pptx"
    }

    #[test]
    fn a_presentation_is_written_into_the_file_of_a_company() {
        let desk = desk(&[("Họp.pptx", TALK), ("SRS.docx", "# SRS\n")]);
        let name = company(&desk);
        let project = &desk.project;
        let added = project
            .add_template(&desk.folder.path().join(name))
            .unwrap();
        assert_eq!(added.name, name);
        // Each kind of document only sees files of its own kind.
        assert_eq!(project.front("Họp.pptx").unwrap().templates.len(), 1);
        assert!(project.front("SRS.docx").unwrap().templates.is_empty());
        assert!(project.backdrops("Họp.pptx").is_none());
        desk.change("Họp.pptx", |new| {
            new.chosen.design = name.into();
            new.everywhere = true;
        });
        assert_eq!(project.front("SRS.docx").unwrap().chosen.design, "");

        let deck = project.deck("Họp.pptx", None, false).unwrap();
        let stage = deck.stage.as_ref().unwrap();
        assert_eq!((&deck.font[..], deck.slides.len()), ("Arial", 3));
        let scenes: Vec<Scene> = deck.slides.iter().map(|slide| slide.scene).collect();
        assert_eq!(scenes, [Scene::Cover, Scene::Content, Scene::Open]);
        assert_eq!(stage.boards[&Scene::Content].title.color, "#0F766E");
        assert_eq!(project.backdrops("Họp.pptx").unwrap().pages.len(), 4);
        assert_eq!(
            project.draw("Họp.pptx", "## A\n\nB\n").stage.unwrap().key,
            stage.key
        );

        let data = project.export("Họp.pptx", None, false).unwrap();
        let told = read_slides(&data).unwrap();
        let titles: Vec<&str> = told.iter().map(|slide| &slide.title[..]).collect();
        assert_eq!(titles, ["Kickoff", "Việc", "Số liệu"]);
        assert_eq!(told[2].notes, "Nói chậm");
    }

    #[test]
    fn the_agent_hears_how_to_write_for_the_file() {
        let desk = desk(&[]);
        let name = company(&desk);
        let project = &desk.project;
        let told = project.follow("Họp.pptx", name).unwrap();
        assert!(told.contains("960 × 540 points"), "{told}");
        desk.save("Họp.pptx", TALK);
        assert_eq!(project.front("Họp.pptx").unwrap().chosen.design, name);
        assert!(project.proofread("Họp.pptx").is_empty());
    }

    #[test]
    fn a_file_that_is_gone_is_missed_when_slides_are_exported() {
        let desk = desk(&[("Họp.pptx", TALK)]);
        let name = company(&desk);
        let project = &desk.project;
        let file = desk.folder.path().join(name);
        project.add_template(&file).unwrap();
        desk.change("Họp.pptx", |new| new.chosen.design = name.into());
        project.delete_template(name).unwrap();
        assert!(
            project
                .deck("Họp.pptx", None, false)
                .unwrap()
                .stage
                .is_none()
        );
        let error = project.export("Họp.pptx", None, false).unwrap_err();
        assert!(error.contains("không còn trong Fuku"), "{error}");
    }

    #[test]
    fn the_preview_shows_the_layouts_before_anything_is_saved() {
        let desk = desk(&[("Họp.pptx", TALK)]);
        let name = company(&desk);
        let project = &desk.project;
        project
            .add_template(&desk.folder.path().join(name))
            .unwrap();
        let mut new = NewFront::default();
        let own = project.show_front("Họp.pptx", &new).unwrap().deck.unwrap();
        assert!(own.layouts.is_empty() && own.deck.stage.is_none());
        new.chosen.design = name.into();
        let shown = project.show_front("Họp.pptx", &new).unwrap().deck.unwrap();
        assert_eq!((shown.layouts.len(), shown.pages.len()), (4, 4));
        let cover = shown.chosen[&Scene::Cover].clone();
        new.choices.layouts.insert(Scene::Chapter, cover.clone());
        let shown = project.show_front("Họp.pptx", &new).unwrap().deck.unwrap();
        assert_eq!(shown.chosen[&Scene::Chapter], cover);
    }
}
