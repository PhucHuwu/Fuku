//! Shows what the pages of a file look like without Word. They only have to be close enough to recognise them.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use super::{
    looks::{fill, has_head_style},
    numbers::{LEVELS, Numbers},
    places::Mark,
    roles::Role,
};
use crate::{
    docx::{
        ink::{Sheet, first, on},
        styles::is_on,
    },
    ooxml::{
        dom::{Dom, Node},
        package::{Package, Relationship},
    },
};

/// Of drawings, for one point.
const EMU: f32 = 12700.0;
/// Between the text and the sides of a cell, in points.
const PADDING: f32 = 5.4;

/// Lengths are in points here.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub width: f32,
    pub height: f32,
    /// Top, right, bottom and left.
    pub margins: [f32; 4],
    /// How far the header is from the top, and the footer from the bottom.
    pub edges: [f32; 2],
    pub frame: Option<Frame>,
    pub header: Vec<Block>,
    pub body: Vec<Block>,
    pub footer: Vec<Block>,
    /// What has its own place on the page.
    pub loose: Vec<Thing>,
}

/// Lines around a page. Top, right, bottom and left.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// From the edges of the page.
    pub sides: [f32; 4],
    pub lines: [Option<String>; 4],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Block {
    Line(Box<Line>),
    Table(Grid),
}

/// One paragraph.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Of those that can be the first line of the content.
    pub id: Option<String>,
    pub align: &'static str,
    pub before: f32,
    pub after: f32,
    /// Times the height of the letters, or in points if it is fixed.
    pub leading: f32,
    pub fixed: bool,
    pub left: f32,
    pub right: f32,
    /// Further in than the other lines, or further out.
    pub first: f32,
    pub label: Option<Text>,
    pub fill: Option<String>,
    /// Above and below, as borders of a page on the web.
    pub rules: [Option<String>; 2],
    /// Of the letters, for paragraphs without any.
    pub size: f32,
    pub font: Option<String>,
    pub pieces: Vec<Piece>,
    #[serde(skip)]
    style: String,
    /// No space between paragraphs with the same style.
    #[serde(skip)]
    close: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Piece {
    Text(Text),
    /// The text goes on at a place of the line, or around it.
    Tab {
        stop: Option<f32>,
        align: &'static str,
        leader: bool,
    },
    Thing(Thing),
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub text: String,
    pub size: f32,
    pub font: Option<String>,
    pub color: Option<String>,
    pub back: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub caps: bool,
    pub spot: Option<Spot>,
}

/// A text of the front that is different in every document.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    pub id: String,
    pub role: Option<Role>,
    pub missing: bool,
}

/// A picture, a box with text, or several of them.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thing {
    pub width: f32,
    pub height: f32,
    pub x: f32,
    pub y: f32,
    pub flow: Flow,
    /// The name of a picture.
    pub picture: Option<String>,
    pub fill: Option<String>,
    pub line: Option<String>,
    pub blocks: Vec<Block>,
    pub inside: Vec<Thing>,
}

/// How a thing stands in the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Flow {
    #[default]
    Inline,
    /// Above or behind the text.
    Over,
    /// With no text beside it.
    Block,
    Left,
    Right,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    pub widths: Vec<f32>,
    pub align: &'static str,
    pub indent: f32,
    pub rows: Vec<GridRow>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridRow {
    pub height: f32,
    pub cells: Vec<GridCell>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridCell {
    pub columns: usize,
    pub rows: usize,
    pub fill: Option<String>,
    /// Top, right, bottom and left.
    pub lines: [Option<String>; 4],
    pub align: &'static str,
    /// To the left and to the right.
    pub padding: [f32; 2],
    pub blocks: Vec<Block>,
}

/// Headers, footers and the text itself. Each has its own pictures.
struct Story {
    root: Node,
    links: Vec<Relationship>,
}

pub struct Viewer<'f> {
    package: &'f Package,
    dom: &'f Dom,
    sheet: Sheet,
    numbers: Option<Numbers>,
    /// By the id that sections use for them.
    stories: HashMap<String, Story>,
    /// Those of the section that is read now, by what they are for. A section without its own has those before it.
    running: HashMap<(bool, String), String>,
    /// Whether tables begin where the text does. In older files it is the text in them.
    aligned: bool,
    ids: HashMap<Node, String>,
    marks: HashMap<String, Vec<Mark>>,
    /// How far every list has counted.
    counts: HashMap<String, [u32; LEVELS]>,
    begun: HashSet<String>,
    pub pictures: BTreeMap<String, Vec<u8>>,
    /// Where the text that is read now belongs.
    links: Vec<Relationship>,
    section: Option<Node>,
    number: usize,
    /// What the text that is read now puts at a fixed place.
    loose: Vec<Thing>,
}

impl<'f> Viewer<'f> {
    /// `ids` are those of the paragraphs that stood in the file before the document came in.
    pub fn new(
        package: &'f mut Package,
        main: &str,
        ids: HashMap<Node, String>,
        marks: HashMap<String, Vec<Mark>>,
    ) -> crate::model::Result<Self> {
        let sheet = Sheet::load(package, main)?;
        let numbers = match package.related(main, "numbering") {
            Some(_) => Some(Numbers::open(package, main)?),
            None => None,
        };
        let mut stories = HashMap::new();
        for link in package.relationships(main) {
            if matches!(&link.kind[..], "header" | "footer") && package.has(&link.target) {
                let root = package.root(&link.target)?;
                let links = package.relationships(&link.target);
                stories.insert(link.id, Story { root, links });
            }
        }
        let aligned = match package.related(main, "settings") {
            Some(settings) => {
                let settings = package.root(&settings)?;
                let dom = &package.dom;
                let mut switches = dom.find(settings, &["compatSetting"]).into_iter();
                let mode = switches.find(|&one| dom.attr(one, "name") == Some("compatibilityMode"));
                let mode = mode.and_then(|mode| dom.attr(mode, "val")?.parse::<u32>().ok());
                mode.is_some_and(|mode| mode >= 15)
            }
            None => false,
        };
        let package: &Package = package;
        Ok(Self {
            package,
            dom: &package.dom,
            sheet,
            numbers,
            stories,
            running: HashMap::new(),
            aligned,
            ids,
            marks,
            counts: HashMap::new(),
            begun: HashSet::new(),
            pictures: BTreeMap::new(),
            links: package.relationships(main),
            section: None,
            number: 0,
            loose: Vec::new(),
        })
    }

    pub fn pages(&mut self, body: Node) -> Vec<Page> {
        let dom = self.dom;
        let blocks = dom.children(body);
        // The settings of a section stand at its end.
        let mut sections = Vec::new();
        let mut section = dom.child(body, "sectPr");
        for &block in blocks.iter().rev() {
            section = dom.path(block, &["pPr", "sectPr"]).or(section);
            sections.push(section);
        }
        sections.reverse();
        let mut pages: Vec<Page> = Vec::new();
        for (block, section) in blocks.into_iter().zip(sections) {
            let other = self.section != section;
            let turned = other && {
                let kind = section.and_then(|section| dom.value(section, &["type"]));
                kind != Some("continuous")
            };
            if let Some(section) = section.filter(|_| other || pages.is_empty()) {
                self.enter(section);
            }
            if turned || pages.is_empty() {
                pages.push(self.page(section, true));
            }
            self.section = section;
            match dom.name(block) {
                "p" => {
                    let places = self.sheet.paragraph(dom, block);
                    let first_line = pages.last().is_some_and(|page| page.body.is_empty());
                    if on(dom, &places, "pageBreakBefore") && !first_line {
                        pages.push(self.page(section, false));
                    }
                    let top = self.ids.get(&block).cloned();
                    for (index, mut line) in self.lines(block, &[]).into_iter().enumerate() {
                        if index > 0 {
                            pages.push(self.page(section, false));
                            // Nothing is left of a paragraph that only turns the page.
                            if line.pieces.is_empty() {
                                continue;
                            }
                        }
                        line.id.clone_from(&top);
                        push(&mut pages, Block::Line(line.into()));
                    }
                }
                "tbl" => {
                    let table = self.table(block);
                    push(&mut pages, Block::Table(table));
                }
                _ => {}
            }
            if let Some(page) = pages.last_mut() {
                page.loose.append(&mut self.loose);
            }
        }
        pages
    }

    /// Finds the headers and footers of a section.
    fn enter(&mut self, section: Node) {
        for (name, header) in [("headerReference", true), ("footerReference", false)] {
            for link in self.dom.children_named(section, name) {
                let kind = self.dom.attr(link, "type").unwrap_or("default");
                if let Some(id) = self.dom.attr(link, "r:id") {
                    self.running.insert((header, kind.into()), id.into());
                }
            }
        }
    }

    /// The lines around the pages of a section.
    fn frame(&self, section: Node, margins: [f32; 4], first_page: bool) -> Option<Frame> {
        let dom = self.dom;
        let borders = dom.child(section, "pgBorders")?;
        let shown = match dom.attr(borders, "display") {
            Some("firstPage") => first_page,
            Some("notFirstPage") => !first_page,
            _ => true,
        };
        let from_page = dom.attr(borders, "offsetFrom") == Some("page");
        let side = |name: &str| dom.child(borders, name);
        let names = ["top", "right", "bottom", "left"];
        let lines = names.map(|name| edge(dom, side(name)?));
        let mut margins = margins.into_iter();
        let sides = names.map(|name| {
            let margin = margins.next().unwrap_or(0.0);
            let space = side(name).and_then(|side| dom.attr(side, "space")?.parse::<f32>().ok());
            let space = space.unwrap_or(0.0);
            if from_page {
                space
            } else {
                (margin - space).max(0.0)
            }
        });
        (shown && lines.iter().any(Option::is_some)).then_some(Frame { sides, lines })
    }

    /// An empty page with its header and its footer.
    fn page(&mut self, section: Option<Node>, first_page: bool) -> Page {
        let dom = self.dom;
        self.number += 1;
        let length = |name: &str, side: &str, usual: f32| {
            let value = section.and_then(|section| dom.attr(dom.child(section, name)?, side));
            points(value).unwrap_or(usual)
        };
        let special = first_page
            && section.is_some_and(|section| {
                let title = dom.child(section, "titlePg");
                title.is_some_and(|title| dom.attr(title, "val").is_none_or(is_on))
            });
        let margins = [
            ("top", 72.0),
            ("right", 72.0),
            ("bottom", 72.0),
            ("left", 72.0),
        ]
        .map(|(side, usual)| length("pgMar", side, usual).abs());
        let mut page = Page {
            width: length("pgSz", "w", 595.0),
            height: length("pgSz", "h", 842.0),
            margins,
            edges: ["header", "footer"].map(|side| length("pgMar", side, 35.4)),
            frame: section.and_then(|section| self.frame(section, margins, first_page)),
            header: Vec::new(),
            body: Vec::new(),
            footer: Vec::new(),
            loose: Vec::new(),
        };
        let wanted = if special { "first" } else { "default" };
        for header in [true, false] {
            let id = self.running.get(&(header, wanted.to_string()));
            let story = id.and_then(|id| {
                let story = self.stories.get(id)?;
                Some((story.root, story.links.clone()))
            });
            let Some((root, links)) = story else { continue };
            let own = std::mem::replace(&mut self.links, links);
            let blocks = self.blocks(root, &[]);
            self.links = own;
            page.loose.append(&mut self.loose);
            if header {
                page.header = blocks;
            } else {
                page.footer = blocks;
            }
        }
        page
    }

    /// Paragraphs and tables of a cell, a box or a header. `around` is what the style of a table says about them.
    fn blocks(&mut self, parent: Node, around: &[Node]) -> Vec<Block> {
        let mut blocks = Vec::new();
        for block in self.dom.children(parent) {
            match self.dom.name(block) {
                "p" => {
                    for line in self.lines(block, around) {
                        add(&mut blocks, Block::Line(line.into()));
                    }
                }
                "tbl" => {
                    let table = self.table(block);
                    blocks.push(Block::Table(table));
                }
                _ => {}
            }
        }
        blocks
    }

    /// The styles of a paragraph, the strongest first. Those of a table come last.
    fn styles(&self, paragraph: Node, around: &[Node]) -> Vec<Node> {
        let mut styles = self.sheet.styles_of(self.dom, paragraph);
        styles.extend(around);
        styles
    }

    /// A paragraph, in several parts if it goes on on the next page.
    fn lines(&mut self, paragraph: Node, around: &[Node]) -> Vec<Line> {
        let dom = self.dom;
        let styles = self.styles(paragraph, around);
        let mut places = self.sheet.lines(dom, dom.child(paragraph, "pPr"), &styles);
        let list = self.label(&mut places);
        let value = |name: &str, side: &str| points(first(dom, &places, name, side));
        let leading = value("spacing", "line").unwrap_or(12.0);
        let rule = first(dom, &places, "spacing", "lineRule");
        let fixed = matches!(rule, Some("exact" | "atLeast"));
        let hang = places.iter().find_map(|&place| {
            let indent = dom.child(place, "ind")?;
            let out = points(dom.attr(indent, "hanging")).map(|out| -out);
            out.or_else(|| points(dom.attr(indent, "firstLine")))
        });
        let side = |names: [&str; 2]| names.iter().find_map(|name| value("ind", name));
        let edges = places.iter().find_map(|&place| dom.child(place, "pBdr"));
        let edge = |name: &str| edge(dom, dom.child(edges?, name)?);
        let mark = dom.path(paragraph, &["pPr", "rPr"]);
        let usual = self.ink(&self.sheet.letters(dom, mark, &styles));
        let label = list.map(|(text, format)| {
            let places = format
                .into_iter()
                .chain(self.sheet.letters(dom, mark, &styles));
            let mut label = self.ink(&places.collect::<Vec<_>>());
            label.text = text;
            label
        });
        let empty = Line {
            align: match first(dom, &places, "jc", "val") {
                Some("center") => "center",
                Some("right" | "end") => "right",
                Some("both" | "distribute") => "justify",
                _ => "left",
            },
            before: value("spacing", "before").unwrap_or(0.0),
            after: value("spacing", "after").unwrap_or(0.0),
            leading: if fixed { leading } else { leading / 12.0 },
            fixed,
            left: side(["left", "start"]).unwrap_or(0.0),
            right: side(["right", "end"]).unwrap_or(0.0),
            first: hang.unwrap_or(0.0),
            label,
            fill: places
                .iter()
                .find_map(|&place| dom.child(place, "shd"))
                .and_then(|shade| color(dom.attr(shade, "fill"))),
            rules: [edge("top"), edge("bottom")],
            size: usual.size,
            font: usual.font.clone(),
            style: dom
                .value(paragraph, &["pPr", "pStyle"])
                .unwrap_or_default()
                .into(),
            close: on(dom, &places, "contextualSpacing"),
            ..Line::default()
        };
        let mut reader = Reader {
            stops: stops(dom, &places),
            tabs: 0,
            offset: 0,
            fields: Vec::new(),
            parts: vec![Vec::new()],
        };
        self.read(paragraph, &styles, &mut reader);
        let id = self.ids.get(&paragraph);
        let marks = id.and_then(|id| self.marks.get(id)).cloned();
        let parts = reader.parts.into_iter();
        let mut parts: Vec<Vec<(usize, Piece)>> = parts.collect();
        if let Some(marks) = marks {
            for mark in marks {
                spot(&mut parts, &mark, &usual);
            }
        }
        let last = parts.len() - 1;
        let line = |(index, part): (usize, Vec<(usize, Piece)>)| Line {
            before: if index == 0 { empty.before } else { 0.0 },
            after: if index == last { empty.after } else { 0.0 },
            label: empty.label.clone().filter(|_| index == 0),
            pieces: join(part),
            ..empty.clone()
        };
        parts.into_iter().enumerate().map(line).collect()
    }

    /// The number or the sign of a paragraph in a list, with its formatting. The list also says how far in it stands.
    fn label(&mut self, places: &mut Vec<Node>) -> Option<(String, Option<Node>)> {
        let dom = self.dom;
        let numbers = self.numbers.as_ref()?;
        let holds = |place: &Node| dom.path(*place, &["numPr", "numId"]).is_some();
        let at = places.iter().position(holds)?;
        let list = dom
            .value(places[at], &["numPr", "numId"])
            .filter(|list| *list != "0")?;
        let level = places
            .iter()
            .find_map(|&place| dom.value(place, &["numPr", "ilvl"]));
        let level = level.and_then(|level| level.parse().ok()).unwrap_or(0);
        let level = usize::min(level, LEVELS - 1);
        let definition = numbers.definition(dom, list)?;
        let place = numbers.place(dom, list, level)?;
        let start = |level: usize| {
            let place = numbers.place(dom, list, level);
            let start = place.and_then(|place| dom.value(place, &["start"])?.parse().ok());
            start.unwrap_or(1)
        };
        let counts = self.counts.entry(definition).or_insert([0; LEVELS]);
        if self.begun.insert(list.to_string())
            && let Some(start) = numbers.restart(dom, list, level)
        {
            counts[level] = start.saturating_sub(1);
            counts[level + 1..].fill(0);
        }
        for (outer, count) in counts.iter_mut().enumerate().take(level) {
            if *count == 0 {
                *count = start(outer);
            }
        }
        counts[level] = if counts[level] == 0 {
            start(level)
        } else {
            counts[level] + 1
        };
        counts[level + 1..].fill(0);
        let kind = |level: usize| {
            let place = numbers.place(dom, list, level);
            place
                .and_then(|place| dom.value(place, &["numFmt"]))
                .unwrap_or("decimal")
        };
        let mut text = dom
            .value(place, &["lvlText"])
            .unwrap_or_default()
            .to_string();
        if kind(level) == "bullet" {
            text = text.chars().map(sign).collect();
        } else {
            let plain = dom.child(place, "isLgl").is_some();
            for (outer, count) in counts.iter().enumerate().take(level + 1) {
                let kind = if plain { "decimal" } else { kind(outer) };
                text = text.replace(&format!("%{}", outer + 1), &numeral(*count, kind));
            }
        }
        if let Some(format) = dom.child(place, "pPr") {
            places.insert(at + 1, format);
        }
        (!text.is_empty()).then_some((text, dom.child(place, "rPr")))
    }

    fn ink(&self, places: &[Node]) -> Text {
        let dom = self.dom;
        let line = first(dom, places, "u", "val");
        let back = first(dom, places, "highlight", "val").filter(|back| *back != "none");
        let back = back.map(|back| match back {
            "darkYellow" => "olive".to_string(),
            _ => back.to_ascii_lowercase(),
        });
        let shade = places.iter().find_map(|&place| dom.child(place, "shd"));
        Text {
            text: String::new(),
            size: self.sheet.size(dom, places),
            font: self.sheet.font(dom, places),
            color: color(first(dom, places, "color", "val")),
            back: back.or_else(|| color(dom.attr(shade?, "fill"))),
            bold: on(dom, places, "b"),
            italic: on(dom, places, "i"),
            underline: line.is_some_and(|line| line != "none"),
            strike: on(dom, places, "strike"),
            caps: on(dom, places, "caps"),
            spot: None,
        }
    }

    /// Reads the runs of a paragraph in the order in which their text is counted.
    fn read(&mut self, parent: Node, styles: &[Node], reader: &mut Reader) {
        let dom = self.dom;
        for node in dom.children(parent) {
            match dom.name(node) {
                "r" => self.run(node, styles, reader),
                "fldSimple" => {
                    let code = dom.attr(node, "instr").unwrap_or_default().to_string();
                    reader.fields.push(Field::new(code, true));
                    self.read(node, styles, reader);
                    reader.fields.pop();
                }
                "hyperlink" | "ins" | "smartTag" | "dir" | "bdo" => {
                    self.read(node, styles, reader);
                }
                _ => {}
            }
        }
    }

    fn run(&mut self, run: Node, styles: &[Node], reader: &mut Reader) {
        let dom = self.dom;
        let places = self.sheet.letters(dom, dom.child(run, "rPr"), styles);
        let hidden = on(dom, &places, "vanish");
        let ink = self.ink(&places);
        for node in dom.children(run) {
            let text = match dom.name(node) {
                "t" => dom.text(node).replace('\n', " "),
                "noBreakHyphen" => "-".into(),
                "cr" => "\n".into(),
                "br" => match dom.attr(node, "type") {
                    Some("page") => {
                        reader.parts.push(Vec::new());
                        continue;
                    }
                    Some("column") => continue,
                    _ => "\n".into(),
                },
                "sym" => {
                    let code = dom.attr(node, "char").unwrap_or_default();
                    let char = u32::from_str_radix(code, 16).ok().and_then(char::from_u32);
                    let text = char.map(|char| sign(char).to_string());
                    let text = Text {
                        text: text.unwrap_or_default(),
                        ..ink.clone()
                    };
                    reader.add(Piece::Text(text));
                    continue;
                }
                "tab" | "ptab" => {
                    let tab = reader.tab(dom, node);
                    if reader.is_shown() && !hidden {
                        reader.add(tab);
                    }
                    reader.offset += 1;
                    continue;
                }
                "fldChar" => {
                    reader.mark(dom.attr(node, "fldCharType").unwrap_or_default());
                    continue;
                }
                "instrText" => {
                    if let Some(field) = reader.fields.last_mut() {
                        field.code.push_str(&dom.text(node));
                    }
                    continue;
                }
                "drawing" | "pict" | "object" | "AlternateContent" => {
                    if reader.is_shown() && !hidden {
                        for thing in self.things(node) {
                            reader.add(Piece::Thing(thing));
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            let length = text.len();
            let shown = if reader.is_shown() && !hidden {
                reader.computed(self.number).unwrap_or(text)
            } else {
                String::new()
            };
            if !shown.is_empty() {
                let text = Text {
                    text: shown,
                    ..ink.clone()
                };
                reader.add(Piece::Text(text));
            }
            reader.offset += length;
        }
    }

    // Pictures and boxes

    /// What a drawing shows in the text. Things with a fixed place go to the page.
    fn things(&mut self, node: Node) -> Vec<Thing> {
        let dom = self.dom;
        match dom.name(node) {
            "AlternateContent" => {
                let choice = dom
                    .child(node, "Choice")
                    .or_else(|| dom.child(node, "Fallback"));
                let inside = choice.map_or(Vec::new(), |choice| dom.children(choice));
                inside
                    .into_iter()
                    .flat_map(|node| self.things(node))
                    .collect()
            }
            "drawing" => {
                let holders = dom.children(node).into_iter();
                holders.filter_map(|holder| self.drawing(holder)).collect()
            }
            "pict" | "object" => self.old_picture(node).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    fn drawing(&mut self, holder: Node) -> Option<Thing> {
        let dom = self.dom;
        let extent = dom.child(holder, "extent")?;
        let size = |side: &str| emu(dom.attr(extent, side)).unwrap_or(0.0);
        let (width, height) = (size("cx"), size("cy"));
        let data = dom.path(holder, &["graphic", "graphicData"])?;
        let mut thing = self.shape(dom.children(data).into_iter().next()?);
        (thing.width, thing.height) = (width, height);
        if dom.is(holder, "inline") {
            return Some(thing);
        }
        let section = self.section;
        let length = |name: &str, side: &str| {
            let value = section.and_then(|section| dom.attr(dom.child(section, name)?, side));
            points(value).unwrap_or(if name == "pgSz" { 595.0 } else { 72.0 })
        };
        let (left, right) = (length("pgMar", "left"), length("pgMar", "right"));
        let (top, bottom) = (length("pgMar", "top"), length("pgMar", "bottom"));
        let (wide, high) = (length("pgSz", "w"), length("pgSz", "h"));
        // Where it stands on one side, from the start of an area.
        let place = |name: &str, own: f32, areas: &dyn Fn(&str) -> (f32, f32)| {
            let position = dom.child(holder, name);
            let from = position.and_then(|position| dom.attr(position, "relativeFrom"));
            let from = from.unwrap_or("column");
            let (start, room) = areas(from);
            let offset = position.and_then(|position| {
                let offset = dom.child(position, "posOffset")?;
                emu(Some(dom.text(offset).trim()))
            });
            let align = position.and_then(|position| Some(dom.text(dom.child(position, "align")?)));
            let at = match align.as_deref().map(str::trim) {
                Some("center") => (room - own) / 2.0,
                Some("right" | "bottom" | "outside") => room - own,
                _ => offset.unwrap_or(0.0),
            };
            (start + at, from.to_string())
        };
        let (x, _) = place("positionH", width, &|from| match from {
            "page" | "leftMargin" => (0.0, wide),
            "rightMargin" => (wide - right, right),
            _ => (left, wide - left - right),
        });
        let (y, from) = place("positionV", height, &|from| match from {
            "page" | "topMargin" => (0.0, high),
            "bottomMargin" => (high - bottom, bottom),
            "margin" => (top, high - top - bottom),
            _ => (0.0, 0.0),
        });
        if matches!(&from[..], "page" | "margin" | "topMargin" | "bottomMargin") {
            thing.flow = Flow::Over;
            (thing.x, thing.y) = (x, y);
            self.loose.push(thing);
            return None;
        }
        (thing.x, thing.y) = (x - left, y);
        let middle = thing.x + width / 2.0;
        thing.flow = if dom.child(holder, "wrapTopAndBottom").is_some() {
            Flow::Block
        } else if dom.child(holder, "wrapSquare").is_some()
            || dom.child(holder, "wrapTight").is_some()
        {
            if middle < (wide - left - right) / 2.0 {
                Flow::Left
            } else {
                Flow::Right
            }
        } else {
            Flow::Over
        };
        Some(thing)
    }

    /// A picture, a shape or a group of them.
    fn shape(&mut self, node: Node) -> Thing {
        let dom = self.dom;
        let format = dom
            .child(node, "spPr")
            .or_else(|| dom.child(node, "grpSpPr"));
        let mut thing = Thing::default();
        match dom.name(node) {
            "pic" => {
                let blip = dom.path(node, &["blipFill", "blip"]);
                let id = blip.and_then(|blip| dom.attr(blip, "embed"));
                thing.picture = id.and_then(|id| self.picture(id));
            }
            "wsp" => {
                let format = format.unwrap_or(node);
                thing.fill = self.paint(format);
                let line = dom.child(format, "ln");
                thing.line = line.and_then(|line| self.paint(line));
                if let Some(text) = dom.path(node, &["txbx", "txbxContent"]) {
                    thing.blocks = self.blocks(text, &[]);
                }
            }
            "wgp" | "grpSp" => {
                let frame = format.and_then(|format| dom.child(format, "xfrm"));
                let pair = |frame: Node, name: &str, sides: [&str; 2]| {
                    let pair = dom.child(frame, name);
                    sides
                        .map(|side| emu(dom.attr(pair?, side)))
                        .map(|side| side.unwrap_or(0.0))
                };
                let Some(frame) = frame else { return thing };
                let size = pair(frame, "ext", ["cx", "cy"]);
                let inner = pair(frame, "chExt", ["cx", "cy"]);
                let start = pair(frame, "chOff", ["x", "y"]);
                let scale = [0, 1].map(|side| {
                    if inner[side] > 0.0 {
                        size[side] / inner[side]
                    } else {
                        1.0
                    }
                });
                for child in dom.children(node) {
                    let own = dom
                        .child(child, "spPr")
                        .or_else(|| dom.child(child, "grpSpPr"));
                    let Some(own) = own.and_then(|own| dom.child(own, "xfrm")) else {
                        continue;
                    };
                    let mut part = self.shape(child);
                    let (at, room) = (pair(own, "off", ["x", "y"]), pair(own, "ext", ["cx", "cy"]));
                    part.flow = Flow::Over;
                    part.x = (at[0] - start[0]) * scale[0];
                    part.y = (at[1] - start[1]) * scale[1];
                    part.width = room[0] * scale[0];
                    part.height = room[1] * scale[1];
                    thing.inside.push(part);
                }
            }
            // Charts and the like are only seen in Word.
            _ => thing.fill = Some("#EEF0F3".into()),
        }
        thing
    }

    /// The colour of a shape or of its line.
    fn paint(&self, format: Node) -> Option<String> {
        let dom = self.dom;
        let fill = dom.child(format, "solidFill")?;
        match dom.children(fill).into_iter().next() {
            Some(own) if dom.is(own, "srgbClr") => color(dom.attr(own, "val")),
            Some(own) if dom.is(own, "schemeClr") => self.sheet.color(dom.attr(own, "val")?),
            _ => None,
        }
    }

    /// Pictures in the format of old versions of Word.
    fn old_picture(&mut self, node: Node) -> Option<Thing> {
        let dom = self.dom;
        let shapes = dom.find(node, &["shape", "rect", "roundrect"]);
        let shape = *shapes.first()?;
        let style: HashMap<String, String> = dom
            .attr(shape, "style")?
            .split(';')
            .filter_map(|part| part.split_once(':'))
            .map(|(name, value)| (name.trim().into(), value.trim().into()))
            .collect();
        // Words behind the text of every page are drawn by whoever shows the pages.
        if dom.child(shape, "textpath").is_some() {
            return None;
        }
        let length = |name: &str| style.get(name).and_then(|value| css_length(value));
        let mut thing = Thing {
            width: length("width")?,
            height: length("height")?,
            x: length("margin-left").unwrap_or(0.0),
            y: length("margin-top").unwrap_or(0.0),
            ..Thing::default()
        };
        if style
            .get("position")
            .is_some_and(|position| position == "absolute")
        {
            thing.flow = Flow::Over;
        }
        if let Some(image) = dom.child(shape, "imagedata") {
            let id = dom.attr(image, "r:id").or(dom.attr(image, "id"));
            thing.picture = id.and_then(|id| self.picture(id));
        } else {
            thing.fill = color(
                dom.attr(shape, "fillcolor")
                    .map(|color| color.trim_start_matches('#')),
            );
        }
        if let Some(text) = dom.find(shape, &["txbxContent"]).first() {
            thing.blocks = self.blocks(*text, &[]);
        }
        Some(thing)
    }

    /// Takes a picture that browsers know. Returns its name.
    fn picture(&mut self, id: &str) -> Option<String> {
        const KNOWN: [&str; 6] = ["png", "jpg", "jpeg", "gif", "bmp", "svg"];
        let link = self.links.iter().find(|link| link.id == id)?;
        let ending = link.target.rsplit('.').next()?.to_ascii_lowercase();
        if !KNOWN.contains(&&ending[..]) {
            return None;
        }
        let data = self.package.bytes(&link.target).ok()?;
        self.pictures
            .entry(link.target.clone())
            .or_insert_with(|| data.to_vec());
        Some(link.target.clone())
    }

    // Tables

    fn table(&mut self, table: Node) -> Grid {
        let dom = self.dom;
        let style = dom.value(table, &["tblPr", "tblStyle"]);
        let chain = self.sheet.chain(dom, style);
        let own = dom.child(table, "tblPr");
        let formats: Vec<Node> = own
            .into_iter()
            .chain(chain.iter().filter_map(|&style| dom.child(style, "tblPr")))
            .collect();
        let columns = dom.child(table, "tblGrid").map_or(Vec::new(), |grid| {
            let columns = dom.children_named(grid, "gridCol").into_iter();
            columns
                .map(|column| points(dom.attr(column, "w")).unwrap_or(0.0))
                .collect()
        });
        let padding = ["left", "right"].map(|side| {
            let own = formats.iter().find_map(|&format| {
                let margins = dom.child(format, "tblCellMar")?;
                points(dom.attr(dom.child(margins, side)?, "w"))
            });
            own.unwrap_or(PADDING)
        });
        let borders: Vec<Node> = formats
            .iter()
            .filter_map(|&format| dom.child(format, "tblBorders"))
            .collect();
        let has_head = has_head_style(dom, &self.sheet, table);
        let switch = |name: &str, bit: u32| {
            let look = own.and_then(|own| dom.child(own, "tblLook"));
            look.is_some_and(|look| {
                let bits = u32::from_str_radix(dom.attr(look, "val").unwrap_or("0"), 16);
                let bits = bits.unwrap_or(0) & bit != 0;
                dom.attr(look, name).map_or(bits, is_on)
            })
        };
        let first_column = switch("firstColumn", 0x80);
        let plain = switch("noHBand", 0x200);
        let rows = dom.children_named(table, "tr");
        let mut grid = Grid {
            align: match first(dom, &formats, "jc", "val") {
                Some("center") => "center",
                Some("right" | "end") => "right",
                _ => "left",
            },
            indent: points(first(dom, &formats, "tblInd", "w")).unwrap_or(0.0)
                - if self.aligned { 0.0 } else { padding[0] },
            ..Grid::default()
        };
        // The cell that goes on below, by its first column.
        let mut open: HashMap<usize, (usize, usize)> = HashMap::new();
        for (index, &row) in rows.iter().enumerate() {
            let height = dom.path(row, &["trPr", "trHeight"]);
            let mut cells: Vec<GridCell> = Vec::new();
            let mut column = 0;
            for cell in dom.children_named(row, "tc") {
                let format = dom.child(cell, "tcPr");
                let value = |names: &[&str]| dom.value(format?, names);
                let span = value(&["gridSpan"]).and_then(|span| span.parse().ok());
                let span = usize::max(span.unwrap_or(1), 1);
                let from = column;
                column += span;
                let merged = format.and_then(|format| dom.child(format, "vMerge"));
                if let Some(merged) = merged {
                    if dom.attr(merged, "val") != Some("restart") {
                        if let Some(&(row, at)) = open.get(&from) {
                            let above: &mut GridCell = &mut grid.rows[row].cells[at];
                            above.rows += 1;
                        }
                        continue;
                    }
                    open.insert(from, (index, cells.len()));
                }
                let mut parts: Vec<&str> = Vec::new();
                if has_head && index == 0 {
                    parts.push("firstRow");
                }
                if first_column && from == 0 {
                    parts.push("firstCol");
                }
                if !plain && !(has_head && index == 0) {
                    let odd = (index + usize::from(!has_head)) % 2 == 1;
                    parts.push(if odd { "band1Horz" } else { "band2Horz" });
                }
                let named = |kind: &&str| {
                    let kind = *kind;
                    let styles = chain
                        .iter()
                        .flat_map(|&style| dom.children_named(style, "tblStylePr"));
                    styles
                        .filter(|&part| dom.attr(part, "type") == Some(kind))
                        .collect::<Vec<_>>()
                };
                let around: Vec<Node> = parts
                    .iter()
                    .flat_map(named)
                    .chain(chain.iter().copied())
                    .collect();
                let shade = around.iter().find_map(|&part| {
                    let shade = dom.path(part, &["tcPr", "shd"])?;
                    color(dom.attr(shade, "fill"))
                });
                let edges = [
                    ("top", "insideH", index == 0),
                    ("right", "insideV", column >= columns.len()),
                    ("bottom", "insideH", index + 1 == rows.len()),
                    ("left", "insideV", from == 0),
                ];
                let lines = edges.map(|(side, inner, outside)| {
                    let own = format.and_then(|format| dom.child(format, "tcBorders"));
                    let own = own.and_then(|own| dom.child(own, side));
                    let styled = || {
                        let mut parts = around
                            .iter()
                            .filter_map(|&part| dom.path(part, &["tcPr", "tcBorders"]));
                        parts.find_map(|borders| dom.child(borders, side))
                    };
                    let usual = || {
                        let name = if outside { side } else { inner };
                        borders.iter().find_map(|&borders| dom.child(borders, name))
                    };
                    edge(dom, own.or_else(styled).or_else(usual)?)
                });
                cells.push(GridCell {
                    columns: span,
                    rows: 1,
                    fill: fill(dom, cell).map(|fill| format!("#{fill}")).or(shade),
                    lines,
                    align: match value(&["vAlign"]) {
                        Some("center") => "middle",
                        Some("bottom") => "bottom",
                        _ => "top",
                    },
                    padding,
                    blocks: self.blocks(cell, &around),
                });
            }
            grid.rows.push(GridRow {
                height: points(height.and_then(|height| dom.attr(height, "val"))).unwrap_or(0.0),
                cells,
            });
        }
        grid.widths = columns;
        grid
    }
}

struct Field {
    code: String,
    /// Whether the text behind the code is read now.
    result: bool,
    written: bool,
}

impl Field {
    fn new(code: String, result: bool) -> Self {
        Self {
            code,
            result,
            written: false,
        }
    }
}

/// What is read of a paragraph so far.
struct Reader {
    /// Places in the line, how text stands there, and whether dots lead to it.
    stops: Vec<(f32, &'static str, bool)>,
    tabs: usize,
    /// In the text of the paragraph.
    offset: usize,
    fields: Vec<Field>,
    /// Pieces with their places in the text, for every page.
    parts: Vec<Vec<(usize, Piece)>>,
}

impl Reader {
    fn add(&mut self, piece: Piece) {
        let part = self.parts.last_mut().expect("there is always one");
        part.push((self.offset, piece));
    }

    fn is_shown(&self) -> bool {
        self.fields.iter().all(|field| field.result)
    }

    fn mark(&mut self, kind: &str) {
        match kind {
            "begin" => self.fields.push(Field::new(String::new(), false)),
            "separate" => {
                if let Some(field) = self.fields.last_mut() {
                    field.result = true;
                }
            }
            _ => {
                self.fields.pop();
            }
        }
    }

    /// The number of the page in place of the one that Word wrote last.
    fn computed(&mut self, page: usize) -> Option<String> {
        let field = self.fields.last_mut()?;
        let text = match field.code.split_whitespace().next()? {
            "PAGE" => page.to_string(),
            "NUMPAGES" | "SECTIONPAGES" => "…".into(),
            _ => return None,
        };
        let first = !std::mem::replace(&mut field.written, true);
        Some(if first { text } else { String::new() })
    }

    fn tab(&mut self, dom: &Dom, node: Node) -> Piece {
        // Newer headers say where the text goes on themselves.
        if let Some(align) = dom.attr(node, "alignment") {
            let align = match align {
                "center" => "center",
                "right" => "right",
                _ => "left",
            };
            let leader = dom
                .attr(node, "leader")
                .is_some_and(|leader| leader != "none");
            return Piece::Tab {
                stop: None,
                align,
                leader,
            };
        }
        let stop = self.stops.get(self.tabs).copied();
        self.tabs += 1;
        let (stop, align, leader) = stop.map_or((None, "left", false), |(at, align, leader)| {
            (Some(at), align, leader)
        });
        Piece::Tab {
            stop,
            align,
            leader,
        }
    }
}

fn push(pages: &mut [Page], block: Block) {
    if let Some(page) = pages.last_mut() {
        add(&mut page.body, block);
    }
}

fn add(blocks: &mut Vec<Block>, mut block: Block) {
    if let (Some(Block::Line(above)), Block::Line(line)) = (blocks.last_mut(), &mut block) {
        if above.style == line.style {
            if above.close {
                above.after = 0.0;
            }
            if line.close {
                line.before = 0.0;
            }
        }
        // Word takes the larger one of the two spaces.
        line.before = (line.before - above.after).max(0.0);
    }
    blocks.push(block);
}

/// Text with the same letters in one piece.
fn join(part: Vec<(usize, Piece)>) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    for (_, piece) in part {
        if let (Some(Piece::Text(last)), Piece::Text(text)) = (pieces.last_mut(), &piece) {
            let same = Text {
                text: last.text.clone(),
                ..text.clone()
            };
            if last.spot.is_none() && format!("{same:?}") == format!("{last:?}") {
                last.text.push_str(&text.text);
                continue;
            }
        }
        pieces.push(piece);
    }
    pieces
}

/// Cuts the text where a place begins and ends. Places without a text get an empty piece.
fn spot(parts: &mut [Vec<(usize, Piece)>], mark: &Mark, usual: &Text) {
    let spot = Spot {
        id: mark.place.clone(),
        role: mark.role,
        missing: mark.missing,
    };
    if mark.range.is_empty() {
        let part = parts.last_mut().expect("there is always one");
        let at = part
            .iter()
            .position(|(start, _)| *start >= mark.range.start);
        let at = at.unwrap_or(part.len());
        let text = Text {
            spot: Some(spot),
            ..usual.clone()
        };
        part.insert(at, (mark.range.start, Piece::Text(text)));
        return;
    }
    for part in parts {
        let mut cut = Vec::new();
        for (start, piece) in part.drain(..) {
            let Piece::Text(text) = piece else {
                cut.push((start, piece));
                continue;
            };
            let end = start + text.text.len();
            let from = mark.range.start.clamp(start, end);
            let to = mark.range.end.clamp(from, end);
            // A number of a page can be shorter than what stands in the file.
            let whole =
                text.text.is_char_boundary(from - start) && text.text.is_char_boundary(to - start);
            if from == to || !whole {
                cut.push((start, Piece::Text(text)));
                continue;
            }
            let pieces = [(start, from, false), (from, to, true), (to, end, false)];
            for (begin, stop, marked) in pieces {
                if begin < stop {
                    let piece = Text {
                        text: text.text[begin - start..stop - start].into(),
                        spot: if marked {
                            Some(spot.clone())
                        } else {
                            text.spot.clone()
                        },
                        ..text.clone()
                    };
                    cut.push((begin, Piece::Text(piece)));
                }
            }
        }
        *part = cut;
    }
}

/// All places in a line where text goes on behind a tab.
fn stops(dom: &Dom, places: &[Node]) -> Vec<(f32, &'static str, bool)> {
    let mut all: BTreeMap<i32, Option<(&'static str, bool)>> = BTreeMap::new();
    for &place in places {
        let Some(tabs) = dom.child(place, "tabs") else {
            continue;
        };
        for tab in dom.children_named(tabs, "tab") {
            let Some(at) = dom.attr(tab, "pos").and_then(|at| at.parse().ok()) else {
                continue;
            };
            let leader = dom.attr(tab, "leader");
            let leader = leader.is_some_and(|leader| leader != "none");
            let stop = match dom.attr(tab, "val") {
                Some("clear" | "bar") => None,
                Some("center") => Some(("center", leader)),
                Some("right" | "end" | "decimal") => Some(("right", leader)),
                _ => Some(("left", leader)),
            };
            // The closest place decides.
            all.entry(at).or_insert(stop);
        }
    }
    let stops = all.into_iter();
    stops
        .filter_map(|(at, stop)| stop.map(|(align, leader)| (at as f32 / 20.0, align, leader)))
        .collect()
}

/// A line as the web writes it.
fn edge(dom: &Dom, line: Node) -> Option<String> {
    let kind = dom.attr(line, "val")?;
    if matches!(kind, "nil" | "none") {
        return None;
    }
    let width = dom
        .attr(line, "sz")
        .and_then(|size| size.parse::<f32>().ok());
    let width = (width.unwrap_or(4.0) / 8.0).clamp(0.5, 6.0);
    let kind = match kind {
        "double" => "double",
        "dotted" => "dotted",
        kind if kind.contains("ash") => "dashed",
        _ => "solid",
    };
    let width = if kind == "double" {
        width.max(2.0)
    } else {
        width
    };
    let color = color(dom.attr(line, "color")).unwrap_or_else(|| "#000000".into());
    Some(format!("{width}pt {kind} {color}"))
}

/// Six hexadecimal digits as the web writes them. Nothing for the usual colour.
pub fn color(value: Option<&str>) -> Option<String> {
    let value = value?;
    let real = value.len() == 6 && value.chars().all(|char| char.is_ascii_hexdigit());
    real.then(|| format!("#{}", value.to_ascii_uppercase()))
}

/// From twentieths of a point.
fn points(value: Option<&str>) -> Option<f32> {
    let value = value?.trim_end_matches("pt").parse::<f32>().ok()?;
    Some(value / 20.0)
}

fn emu(value: Option<&str>) -> Option<f32> {
    let value = value?.parse::<f32>().ok()?;
    Some((value / EMU * 10.0).round() / 10.0)
}

fn css_length(value: &str) -> Option<f32> {
    let end = value.find(|char: char| char.is_ascii_alphabetic());
    let (number, unit) = value.split_at(end.unwrap_or(value.len()));
    let number: f32 = number.trim().parse().ok()?;
    Some(match unit {
        "in" => number * 72.0,
        "cm" => number * 28.35,
        "mm" => number * 2.835,
        "px" => number * 0.75,
        _ => number,
    })
}

/// Signs of the fonts Symbol and Wingdings, which lists use as bullets.
fn sign(char: char) -> char {
    match char {
        '\u{f0b7}' => '•',
        '\u{f0a7}' | '\u{f06e}' => '▪',
        '\u{f0fc}' => '✓',
        '\u{f0d8}' => '➢',
        '\u{f076}' => '❖',
        '\u{f0e0}' => '→',
        '\u{f0fe}' => '☒',
        '\u{f0a8}' | '\u{f06f}' => '☐',
        '\u{f02d}' => '–',
        'o' => '○',
        '\u{f000}'..='\u{f0ff}' => '•',
        _ => char,
    }
}

fn numeral(number: u32, kind: &str) -> String {
    const ROMAN: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let roman = || {
        let mut left = number;
        let mut text = String::new();
        for (value, sign) in ROMAN {
            while left >= value {
                text.push_str(sign);
                left -= value;
            }
        }
        text
    };
    let letter = || {
        let char = char::from_u32('a' as u32 + number.saturating_sub(1) % 26).unwrap_or('a');
        char.to_string()
            .repeat((number.saturating_sub(1) / 26 + 1) as usize)
    };
    match kind {
        "upperRoman" => roman().to_uppercase(),
        "lowerRoman" => roman(),
        "upperLetter" => letter().to_uppercase(),
        "lowerLetter" => letter(),
        "decimalZero" => format!("{number:02}"),
        "none" => String::new(),
        _ => number.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers_like_word() {
        let all = [
            (4, "upperRoman"),
            (14, "lowerRoman"),
            (28, "lowerLetter"),
            (3, "upperLetter"),
        ];
        let all = all.map(|(number, kind)| numeral(number, kind));
        assert_eq!(all, ["IV", "xiv", "bb", "C"]);
        assert_eq!(numeral(7, "decimalZero"), "07");
    }
}
