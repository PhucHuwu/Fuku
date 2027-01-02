//! Puts a document into a Word file of the company: its cover, its header, its styles.
//!
//! The file is an old document or an empty form. The pages before its content are kept and filled with what is known
//! about the new document. Its content only shows how headings, texts and tables look.

mod body;
mod captions;
mod changes;
mod chapters;
mod dates;
pub(in crate::docx) mod looks;
pub(crate) mod numbers;
pub(in crate::docx) mod places;
pub(crate) mod roles;
mod start;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

pub use crate::view::page::Page;
pub use captions::{Naming, Shape};
pub use changes::{Change, Columns, Field, Kind};
pub use chapters::{Chapter, Held};
pub use dates::{Day, read as read_day};
pub use places::Choice;
pub use roles::{Role, is_project};
pub use start::is_front;

use super::{
    build::drop_unused_notes,
    ink::Sheet,
    read::{BEGIN, DocxFile},
    viewer::Viewer,
};
use crate::{
    model::{Fixed, Item, Result, loose, shorten},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    stage::Scene,
};
use body::{Content, Tailor};
use changes::History;
use looks::Looks;
use places::{Line, Mark};
use start::{Heading, is_entry};

/// Stands for the end of a file, where no paragraph is.
const END: &str = "end";
/// Lines of a table of contents that fit on a page below the history, for previews.
const MOST_LISTED: usize = 26;
/// Lines that the content can begin with. The right one is among the first.
const MOST_STARTS: usize = 80;

/// What is known about a document.
#[derive(Clone, Debug)]
pub struct Facts {
    pub values: BTreeMap<Role, String>,
    /// The history of the document, the oldest first.
    pub changes: Vec<Change>,
    /// The day that stands on it.
    pub today: Day,
}

impl Facts {
    fn value(&self, role: Role) -> Option<&str> {
        let value = self.values.get(&role)?.trim();
        (!value.is_empty()).then_some(value)
    }
}

/// What the user corrected after a file was read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    /// About the texts before the content, by the ids of their places.
    pub texts: BTreeMap<String, Choice>,
    /// The paragraph where the content begins, or the end of the file.
    pub start: Option<String>,
    /// Whether there is a table of contents. The file decides if nobody else does.
    pub contents: Option<bool>,
    /// The layouts of a PowerPoint file, by the slides that they are for.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layouts: BTreeMap<Scene, String>,
    /// For forms that were made for this: only texts in brackets are places, and the content comes at the end.
    #[serde(skip)]
    pub form: bool,
}

/// What a file has a place for. A document leaves these to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub roles: BTreeSet<Role>,
    /// What its history says about a change. Empty without a history.
    pub history: BTreeSet<Field>,
}

/// What people see before they write a file.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Front {
    pub pages: Vec<Page>,
    /// By the names that the pages use.
    #[serde(skip)]
    pub pictures: BTreeMap<String, Vec<u8>>,
    pub starts: Vec<Start>,
    /// Which of them it is.
    pub start: String,
    pub warnings: Vec<String>,
}

/// A line of the sample where its content can begin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Start {
    pub id: String,
    /// Nothing for the end of the file.
    pub text: String,
}

/// The room for text on a page, in twentieths of a point, and the letters in tables.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub width: usize,
    pub height: usize,
    pub font: String,
    /// In points.
    pub size: f32,
}

/// A file of the company that takes documents in.
pub struct House {
    file: DocxFile,
    body: Node,
    sheet: Sheet,
    lines: Vec<Line>,
    headings: Vec<Heading>,
    /// Which paragraph or table is the first of the content.
    begin: usize,
    history: Option<History>,
    /// The first and the last line of the table of contents.
    contents: Option<(usize, usize)>,
    /// What the user wants of it.
    wanted: Option<bool>,
}

impl House {
    pub fn open(data: &[u8], choices: &Choices) -> Result<Self> {
        let mut file = DocxFile::open(data)?;
        let main = file.main.clone();
        let root = file.package.root(&main)?;
        let body = file.package.dom.child(root, "body").unwrap_or(root);
        let sheet = Sheet::load(&mut file.package, &main)?;
        let items = &file.outline.parts[0].items;
        let headings = start::headings(items);
        let chosen = choices.start.as_ref().and_then(|id| {
            let found = items.iter().position(|item| item.id() == id);
            found.or((id == END).then_some(items.len()))
        });
        let begin = if choices.form {
            items.len()
        } else {
            chosen.or(file.begin).unwrap_or_else(|| start::begin(items))
        };
        let history = changes::find(&items[..begin]);
        let contents = contents(&items[..begin]);
        let mut skipped: HashSet<String> = HashSet::new();
        skipped.extend(history.as_ref().map(|history| history.table.clone()));
        let mut lines = places::read(&file, &sheet, begin, &skipped);
        if choices.form {
            places::keep_blanks(&mut lines);
        }
        places::choose(&mut lines, &choices.texts);
        Ok(Self {
            file,
            body,
            sheet,
            lines,
            headings,
            begin,
            history,
            contents,
            wanted: choices.contents,
        })
    }

    pub fn needs(&self) -> Needs {
        let places = self.lines.iter().flat_map(|line| &line.places);
        Needs {
            roles: places.filter_map(places::Place::role).collect(),
            history: self
                .history
                .as_ref()
                .map(History::fields)
                .unwrap_or_default(),
        }
    }

    /// Whether the document gets a table of contents here. A sample with chapters but without one says no.
    pub fn lists_contents(&self) -> bool {
        self.wanted
            .unwrap_or(self.contents.is_some() || self.headings.is_empty())
    }

    /// Things about the file that the user should know.
    pub fn warnings(&self) -> &[String] {
        &self.file.outline.warnings
    }

    /// How its content is made, for documents that Word does not make.
    pub fn shape(&mut self) -> Shape {
        let levels = self.headings.iter().map(|heading| heading.level);
        let (top, last) = (levels.clone().min(), levels.max());
        let [tables, pictures] = captions::namings(&self.items()[self.begin..]);
        let looks = Looks::read(&mut self.file, &self.sheet, self.begin, &self.headings);
        Shape {
            depth: top
                .zip(last)
                .map_or(0, |(top, last)| usize::from(last - top) + 1),
            titled: looks.table.is_some_and(|table| table.title.is_some()),
            tables,
            pictures,
        }
    }

    /// The structure of its content.
    pub fn chapters(&self) -> Vec<Chapter> {
        chapters::read(self.items(), &self.headings, self.begin)
    }

    fn items(&self) -> &[Item] {
        &self.file.outline.parts[0].items
    }

    fn node(&self, index: usize) -> Node {
        self.file.nodes[self.items()[index].id()]
    }

    /// The settings of the pages with the content: size, margins, header.
    fn section(&self) -> Option<Node> {
        let dom = &self.file.package.dom;
        let nodes = (self.begin..self.items().len()).map(|index| self.node(index));
        let mut ends = nodes.filter_map(|node| dom.path(node, &["pPr", "sectPr"]));
        ends.next().or_else(|| dom.child(self.body, "sectPr"))
    }

    pub fn room(&self) -> Room {
        let dom = &self.file.package.dom;
        let section = self.section();
        let part = |name: &str, side: &str, usual: usize| {
            let value = section.and_then(|section| dom.attr(dom.child(section, name)?, side));
            let value = value.and_then(|value| value.parse::<f32>().ok());
            value.map_or(usual, |value| value.max(0.0) as usize)
        };
        let gutter = part("pgMar", "gutter", 0);
        let sides = part("pgMar", "left", 1440) + part("pgMar", "right", 1440) + gutter;
        let edges = part("pgMar", "top", 1440) + part("pgMar", "bottom", 1440);
        let (font, size) = self.letters();
        Room {
            width: part("pgSz", "w", 11906).saturating_sub(sides).max(2000),
            height: part("pgSz", "h", 16838).saturating_sub(edges).max(2000),
            font,
            size,
        }
    }

    /// The letters that most tables of the sample have, or else its text.
    fn letters(&self) -> (String, f32) {
        let dom = &self.file.package.dom;
        let mut found: BTreeMap<(String, u32), usize> = BTreeMap::new();
        for item in self
            .items()
            .iter()
            .filter(|item| matches!(item, Item::Table(_)))
        {
            for line in crate::model::paragraphs(std::slice::from_ref(item)) {
                let node = self.file.nodes[&line.id];
                let run = super::text::main_run(dom, node);
                let places = self.sheet.run(dom, node, run);
                let font = self.sheet.font(dom, &places).unwrap_or_default();
                let size = (self.sheet.size(dom, &places) * 2.0) as u32;
                *found.entry((font, size)).or_default() += line.text.len();
            }
        }
        let most = found.into_iter().max_by_key(|(_, length)| *length);
        most.map_or_else(
            || {
                let places = self.sheet.run(dom, self.body, None);
                let font = self.sheet.font(dom, &places).unwrap_or_default();
                (font, self.sheet.size(dom, &places))
            },
            |((font, size), _)| (font, size as f32 / 2.0),
        )
    }

    /// Puts a document that Fuku wrote into the file.
    pub fn write(mut self, content: &[u8], facts: &Facts) -> Result<Vec<u8>> {
        self.merge(content, facts, usize::MAX)?;
        self.finish()
    }

    /// Shows the first pages of the same.
    pub fn show(mut self, content: &[u8], facts: &Facts) -> Result<Front> {
        let (starts, start) = self.starts();
        let warnings = self.file.outline.warnings.clone();
        let marks = self.merge(content, facts, MOST_LISTED)?;
        let body = self.body;
        let nodes = self.file.nodes.iter();
        let ids = nodes.map(|(id, node)| (*node, id.clone())).collect();
        let mut viewer = Viewer::new(&mut self.file.package, &self.file.main, ids, marks)?;
        let pages = viewer.pages(body);
        Ok(Front {
            pages,
            pictures: viewer.pictures,
            starts,
            start,
            warnings,
        })
    }

    /// Lines that can be the first one of the content, and the one that is.
    fn starts(&self) -> (Vec<Start>, String) {
        let dom = &self.file.package.dom;
        let items = self.items();
        let mut turned = true;
        let mut starts = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let node = self.node(index);
            let heading = self.headings.iter().any(|heading| heading.index == index);
            if !item.is_blank() && (turned || heading || index == self.begin) {
                starts.push(Start {
                    id: item.id().into(),
                    text: shorten(&item.plain(), 80),
                });
                turned = false;
            }
            turned |= dom.has(node, &["sectPr"]) || places::has_page_break(dom, node);
        }
        let start = items.get(self.begin).map_or(END, Item::id);
        let kept = starts.iter().position(|one| one.id == start).unwrap_or(0) + 1;
        starts.truncate(kept.max(MOST_STARTS));
        starts.push(Start {
            id: END.into(),
            text: String::new(),
        });
        (starts, start.into())
    }

    /// `listed` is how many lines the table of contents gets.
    fn merge(
        &mut self,
        content: &[u8],
        facts: &Facts,
        listed: usize,
    ) -> Result<HashMap<String, Vec<Mark>>> {
        let marks = places::fill(&mut self.file, &self.lines, facts);
        if let Some(history) = &self.history {
            history.fill(&mut self.file, facts);
        }
        let section = self.section();
        let break_before = self.breaks_before();
        let old = self.old_content();
        let body = self.body;
        let last = self.items().len();
        let contents: Vec<Node> = self.contents.map_or(Vec::new(), |(from, to)| {
            (from..=to).map(|index| self.node(index)).collect()
        });
        let wanted = self.lists_contents();
        let above = self.contents_heading().filter(|_| !wanted);
        let width = self.room().width as i32;
        let content = Content::open(content, &mut self.file.package.dom)?;
        let mut tailor = Tailor::new(&mut self.file, content, self.begin, &self.headings, width)?;
        let mut entries = tailor.contents();
        entries.truncate(listed);
        let mut blocks = tailor.blocks();
        let dom = &mut self.file.package.dom;
        mark_begin(dom, &mut blocks);
        if wanted && contents.is_empty() {
            blocks.splice(0..0, entries);
        } else {
            replace_contents(dom, &contents, if wanted { entries } else { Vec::new() });
        }
        let end = dom.child(body, "sectPr");
        let kept = section.map(|section| dom.copy(section));
        for node in old.into_iter().chain(above) {
            dom.detach(node);
        }
        if let (Some(kept), true) = (kept, self.begin < last) {
            if let Some(end) = end {
                dom.detach(end);
            }
            dom.append(body, kept);
        }
        let end = dom.child(body, "sectPr");
        let page = break_before.then(|| page_break(dom));
        for block in page.into_iter().chain(blocks) {
            match end {
                Some(end) => dom.insert_before(block, end),
                None => dom.append(body, block),
            }
        }
        Ok(marks)
    }

    /// The line right above the table of contents, if it only names it.
    fn contents_heading(&self) -> Option<Node> {
        let (from, _) = self.contents?;
        let index = (0..from).rfind(|&index| !self.items()[index].is_blank())?;
        let line = self.items()[index].paragraph()?;
        let names = matches!(
            &loose(&line.text)[..],
            "mục lục" | "nội dung" | "contents" | "table of contents"
        );
        // A line with the end of a page or a section still has to do that.
        let dom = &self.file.package.dom;
        let node = self.node(index);
        let turns = dom.has(node, &["sectPr"]) || places::has_page_break(dom, node);
        (names && !turns).then_some(node)
    }

    fn old_content(&self) -> Vec<Node> {
        let dom = &self.file.package.dom;
        if self.begin == self.items().len() {
            return Vec::new();
        }
        let first = self.node(self.begin);
        let nodes = std::iter::successors(Some(first), |&node| dom.next(node));
        nodes.filter(|&node| !dom.is(node, "sectPr")).collect()
    }

    /// Whether the content begins on a new page only because of its first paragraph, or because nothing else does it.
    fn breaks_before(&self) -> bool {
        let dom = &self.file.package.dom;
        if self.begin < self.items().len() {
            let first = self.node(self.begin);
            let text = dom.find(first, &["t", "br"]);
            let breaks = text
                .first()
                .is_some_and(|&node| dom.attr(node, "type") == Some("page"));
            return breaks || dom.path(first, &["pPr", "pageBreakBefore"]).is_some();
        }
        let shown = self.items().iter().rposition(|item| !item.is_blank());
        shown.is_some_and(|shown| {
            let mut after = (shown..self.items().len()).map(|index| self.node(index));
            !after.any(|node| dom.has(node, &["sectPr"]) || places::has_page_break(dom, node))
        })
    }

    fn finish(mut self) -> Result<Vec<u8>> {
        let (main, body) = (self.file.main.clone(), self.body);
        drop_unused_notes(&mut self.file.package, &main, body)?;
        let mut stories = vec![body];
        for kind in ["header", "footer"] {
            let parts = self.file.package.related_roots(&main, kind)?;
            stories.extend(parts.into_iter().map(|(_, root)| root));
        }
        let dom = &mut self.file.package.dom;
        let mut number = 0;
        for story in stories {
            for properties in dom.find(story, &["docPr"]) {
                number += 1;
                dom.set_attr(properties, "id", number.to_string());
            }
        }
        self.file.package.prune();
        Ok(self.file.package.save())
    }
}

/// Remembers where the content begins, for when the file comes back.
fn mark_begin(dom: &mut Dom, blocks: &mut Vec<Node>) {
    let Some(&first) = blocks.first() else { return };
    let ids = blocks
        .iter()
        .flat_map(|&block| dom.find(block, &["bookmarkStart"]));
    let ids = ids.filter_map(|mark| dom.attr(mark, "id")?.parse::<u32>().ok());
    let id = ids.max().map_or(0, |highest| highest + 1).to_string();
    let [start, end] = ["w:bookmarkStart", "w:bookmarkEnd"].map(|name| {
        let mark = dom.create_named(name);
        dom.set_attr(mark, "w:id", id.as_str());
        mark
    });
    dom.set_attr(start, "w:name", BEGIN);
    if !dom.is(first, "p") {
        blocks.splice(0..0, [start, end]);
        return;
    }
    match dom.child(first, "pPr") {
        Some(format) => dom.insert_after(end, format),
        None => dom.prepend(first, end),
    }
    dom.insert_before(start, end);
}

/// The paragraph or table where the content of a file begins, if Fuku made it with a cover.
pub fn begin_of(data: &[u8]) -> Option<String> {
    let file = DocxFile::open(data).ok()?;
    let begin = file.begin?;
    Some(file.outline.parts[0].items[begin].id().into())
}

/// Shows a file as it is.
pub fn show(data: &[u8]) -> Result<Front> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let body = package.dom.child(root, "body").unwrap_or(root);
    let mut viewer = Viewer::new(&mut package, &main, HashMap::new(), HashMap::new())?;
    let pages = viewer.pages(body);
    Ok(Front {
        pages,
        pictures: viewer.pictures,
        starts: Vec::new(),
        start: String::new(),
        warnings: Vec::new(),
    })
}

/// The table of contents among these, made by Word or typed.
fn contents(items: &[Item]) -> Option<(usize, usize)> {
    let is = |index: usize, fits: &dyn Fn(&crate::model::Paragraph) -> bool| {
        items[index].paragraph().is_some_and(fits)
    };
    let made = |line: &crate::model::Paragraph| line.fixed == Some(Fixed::Contents);
    if let Some(index) = (0..items.len()).find(|&index| is(index, &made)) {
        return Some((index, index));
    }
    let typed = |line: &crate::model::Paragraph| line.heading.is_none() && is_entry(&line.text);
    let from = (0..items.len()).find(|&index| is(index, &typed))?;
    let goes_on = |&index: &usize| is(index, &|line| typed(line) || line.is_blank());
    let lines = (from..items.len()).take_while(goes_on);
    let to = lines.filter(|&index| is(index, &typed)).last()?;
    // One line with a number at its end is no table.
    (to > from).then_some((from, to))
}

/// The lines of the document stand where those of the sample did, and Word fills them in the same way.
fn replace_contents(dom: &mut Dom, old: &[Node], entries: Vec<Node>) {
    let Some(&first) = old.first() else { return };
    let code = |dom: &Dom, nodes: &[Node]| {
        let codes = nodes
            .iter()
            .flat_map(|&node| dom.find(node, &["instrText"]));
        codes.collect::<Vec<_>>().first().copied()
    };
    if let (Some(from), Some(to)) = (code(dom, old), code(dom, &entries)) {
        let text = dom.text(from);
        dom.set_text(to, &text);
    }
    for entry in entries {
        dom.insert_before(entry, first);
    }
    for &line in old {
        dom.detach(line);
    }
}

fn page_break(dom: &mut Dom) -> Node {
    let paragraph = dom.create_named("w:p");
    let run = dom.create_named("w:r");
    let line = dom.create_named("w:br");
    dom.set_attr(line, "w:type", "page");
    dom.append(run, line);
    dom.append(paragraph, run);
    paragraph
}
