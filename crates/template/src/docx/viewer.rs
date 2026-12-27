//! Shows what the pages of a file look like without Word. They only have to be close enough to recognise them.

use std::collections::{BTreeMap, HashMap};

use super::{
    house::{
        looks::{fill, has_head_style},
        numbers::{Counts, LEVELS, Numbers, numeral, sign},
        places::Mark,
    },
    ink::{Sheet, first, on},
    styles::is_on,
};
use crate::{
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    view::{
        drawing::crop,
        media::{Media, Pictures},
        page::{
            Around, Block, Counted, Flow, Frame, Grid, GridCell, GridRow, Line, Listed, Page,
            Piece, Spot, Text, Thing, Unseen, Varies, WordArt, add, join,
        },
        shape::{Theme, emu, frame, stretch},
        words::Words,
    },
};

/// Between the text and the sides of a cell, in points.
const PADDING: f32 = 5.4;
/// Where Fuku writes which lines of a document something was made from.
const LINES: &str = "fukuLines";
/// Between the text and the edges of a box: top, right, bottom and left.
const INSET: [f32; 4] = [3.6, 7.2, 3.6, 7.2];

/// Headers, footers, notes and the text itself. Each has its own pictures.
#[derive(Clone)]
struct Story {
    root: Node,
    media: Media,
}

pub struct Viewer<'f> {
    package: &'f Package,
    dom: &'f Dom,
    sheet: Sheet,
    theme: Theme,
    numbers: Option<Numbers>,
    /// By the id that sections use for them.
    stories: HashMap<String, Story>,
    /// Those of the section that is read now, by what they are for. A section without its own has those before it.
    running: HashMap<(bool, String), String>,
    /// Whether tables begin where the text does. In older files it is the text in them.
    aligned: bool,
    ids: HashMap<Node, String>,
    marks: HashMap<String, Vec<Mark>>,
    counts: Counts,
    /// Notes at the end of a page and at the end of the text, by their ids in the file.
    texts: [Option<Story>; 2],
    /// Those that the text leads to, in the order of their numbers.
    noted: [Vec<String>; 2],
    /// Whether the words that go across every page are shown as well. Others draw them themselves.
    pub stamped: bool,
    pub pictures: Pictures,
    /// What the text that is read now uses.
    media: Media,
    section: Option<Node>,
    number: usize,
    /// What the text that is read now puts at a fixed place.
    loose: Vec<Thing>,
    /// Fields that go on in the next paragraph.
    open: Vec<Field>,
    /// Paragraphs with a place of their own beside the next one, and what the file says about it.
    held: Vec<(String, Thing)>,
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
        let theme = match package.related(main, "theme") {
            Some(theme) => {
                let root = package.root(&theme)?;
                Theme::read(&package.dom, root)
            }
            None => Theme::default(),
        };
        let numbers = Numbers::existing(package, main)?;
        let mut texts = [None, None];
        for (texts, kind) in texts.iter_mut().zip(["footnotes", "endnotes"]) {
            if let Some(part) = package.related(main, kind) {
                let root = package.root(&part)?;
                let media = Media::load(package, &part)?;
                *texts = Some(Story { root, media });
            }
        }
        let media = Media::load(package, main)?;
        let mut stories = HashMap::new();
        for link in package.relationships(main) {
            if matches!(&link.kind[..], "header" | "footer") && package.has(&link.target) {
                let root = package.root(&link.target)?;
                let media = Media::load(package, &link.target)?;
                stories.insert(link.id, Story { root, media });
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
            theme,
            numbers,
            stories,
            running: HashMap::new(),
            aligned,
            ids,
            marks,
            counts: Counts::default(),
            texts,
            noted: Default::default(),
            stamped: false,
            pictures: Pictures::new(),
            media,
            section: None,
            number: 0,
            loose: Vec::new(),
            open: Vec::new(),
            held: Vec::new(),
        })
    }

    pub fn pages(&mut self, body: Node) -> Vec<Page> {
        let dom = self.dom;
        let blocks = inside(dom, body);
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
                    for (index, line) in self.lines(block, &[]).into_iter().enumerate() {
                        if index > 0 {
                            pages.push(self.page(section, false));
                            // Nothing is left of a paragraph that only turns the page.
                            if line.pieces.is_empty() {
                                continue;
                            }
                        }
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
                let beside = Some(page.body.len().saturating_sub(1));
                let loose = self.loose.drain(..);
                page.loose
                    .extend(loose.map(|thing| Thing { beside, ..thing }));
            }
        }
        number_contents(&mut pages);
        pages
    }

    /// The notes that the text leads to: those of the pages, and those at its end.
    pub fn notes(&mut self) -> [Vec<Vec<Block>>; 2] {
        [0, 1].map(|kind| {
            let Some(story) = self.texts[kind].take() else {
                return Vec::new();
            };
            let own = std::mem::replace(&mut self.media, story.media);
            let ids = std::mem::take(&mut self.noted[kind]);
            let all = self.dom.children(story.root);
            let mut notes = Vec::new();
            for (index, id) in ids.iter().enumerate() {
                let mut notes_of = all.iter();
                let note = notes_of.find(|&&note| self.dom.attr(note, "id") == Some(id));
                self.number = index + 1;
                notes.push(note.map_or(Vec::new(), |&note| self.blocks(note, &[])));
            }
            self.media = own;
            self.loose.clear();
            notes
        })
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
        let value = |name: &str, side: &str| {
            section.and_then(|section| dom.attr(dom.child(section, name)?, side))
        };
        let starts = value("pgNumType", "start").and_then(|start| start.parse().ok());
        let starts = starts.filter(|_| first_page);
        self.number = starts.unwrap_or(self.number + 1);
        let length =
            |name: &str, side: &str, usual: f32| points(value(name, side)).unwrap_or(usual);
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
            fill: None,
            next: None,
            width: length("pgSz", "w", 595.0),
            height: length("pgSz", "h", 842.0),
            margins,
            edges: ["header", "footer"].map(|side| length("pgMar", side, 35.4)),
            frame: section.and_then(|section| self.frame(section, margins, first_page)),
            header: Vec::new(),
            body: Vec::new(),
            footer: Vec::new(),
            loose: Vec::new(),
            stands: match value("vAlign", "val") {
                Some("center") => "center",
                Some("bottom") => "bottom",
                _ => "top",
            },
            starts,
            count: value("pgNumType", "fmt").unwrap_or("decimal").into(),
        };
        let around = self.around(if special { "first" } else { "default" });
        (page.header, page.footer, page.loose) = (around.header, around.footer, around.loose);
        page.next = special.then(|| self.around("default"));
        page
    }

    /// What stands at the top and at the bottom of some pages of the section.
    fn around(&mut self, wanted: &str) -> Around {
        let mut around = Around::default();
        for header in [true, false] {
            let id = self.running.get(&(header, wanted.to_string()));
            let story = id.and_then(|id| self.stories.get(id).cloned());
            let Some(Story { root, media }) = story else {
                continue;
            };
            let own = std::mem::replace(&mut self.media, media);
            let blocks = self.blocks(root, &[]);
            self.media = own;
            around.loose.append(&mut self.loose);
            if header {
                around.header = blocks;
            } else {
                around.footer = blocks;
            }
        }
        around
    }

    /// Paragraphs and tables of a cell, a box or a header. `around` is what the style of a table says about them.
    fn blocks(&mut self, parent: Node, around: &[Node]) -> Vec<Block> {
        let mut blocks = Vec::new();
        for block in inside(self.dom, parent) {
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
        // Nothing follows them that they could stand beside.
        for (_, thing) in std::mem::take(&mut self.held) {
            blocks.extend(thing.blocks);
        }
        blocks
    }

    /// Keeps the lines of a paragraph that has its own place for the next one. Its text can stand beside them.
    fn hold(&mut self, frame: Node, mut lines: Vec<Line>) {
        let dom = self.dom;
        let value = |name: &str| dom.attr(frame, name);
        let names = ["w", "h", "hAnchor", "vAnchor", "x", "y", "xAlign", "yAlign"];
        let key = names.map(|name| value(name).unwrap_or_default()).join(" ");
        let tall = |line: &Line| line.before + line.size * 1.2 + line.after;
        let height: f32 = lines.iter().map(tall).sum();
        let [top, right, _, left] = self.margins();
        let (from, room) = match value("hAnchor") {
            Some("page") => (-left, self.paper()[0]),
            _ => (0.0, self.paper()[0] - left - right),
        };
        let align = match value("xAlign") {
            Some("right" | "outside") => "right",
            Some("center") => "center",
            _ => "left",
        };
        let own = points(value("w")).filter(|width| *width > 0.0);
        let at = points(value("x")).unwrap_or(0.0);
        // The width of its text is not known here, so it gets all of the room.
        let width = own.unwrap_or(room - at);
        let at = match align {
            "right" => room - width,
            "center" => (room - width) / 2.0,
            _ => at,
        };
        if own.is_none() && align != "left" {
            lines.iter_mut().for_each(|line| line.align = align);
        }
        let y = points(value("y")).unwrap_or(0.0);
        // It begins where the text beside it does.
        if let Some(line) = lines.first_mut() {
            line.before = 0.0;
        }
        let mut blocks = Vec::new();
        for line in lines {
            add(&mut blocks, Block::Line(line.into()));
        }
        if let Some((_, last)) = self.held.last_mut().filter(|(last, _)| *last == key) {
            last.height += height;
            last.blocks.append(&mut blocks);
            return;
        }
        let mut thing = Thing {
            width,
            height,
            x: from + at,
            y,
            flow: Flow::Over,
            blocks,
            ..Thing::default()
        };
        match value("vAnchor") {
            Some(anchor @ ("page" | "margin")) => {
                thing.x += left;
                thing.y += if anchor == "page" { 0.0 } else { top };
                self.loose.push(thing);
            }
            _ => self.held.push((key, thing)),
        }
    }

    /// Top, right, bottom and left.
    fn margins(&self) -> [f32; 4] {
        ["top", "right", "bottom", "left"].map(|side| self.length("pgMar", side))
    }

    /// The width and the height of the pages.
    fn paper(&self) -> [f32; 2] {
        ["w", "h"].map(|side| self.length("pgSz", side))
    }

    /// About the pages of the section that is read now.
    fn length(&self, name: &str, side: &str) -> f32 {
        let value = self
            .section
            .and_then(|section| self.dom.attr(self.dom.child(section, name)?, side));
        points(value).unwrap_or(match side {
            "w" => 595.0,
            "h" => 842.0,
            _ => 72.0,
        })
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
        // A paragraph that leaves the list of its style also leaves the place that the list gave it.
        let listed = |place: &Node| dom.value(*place, &["numPr", "numId"]);
        let end = places.iter().position(|place| listed(place).is_some());
        let end = end.filter(|&end| listed(&places[end]) == Some("0"));
        let near = &places[..end.map_or(places.len(), |end| end + 1)];
        let hang = near.iter().find_map(|&place| {
            let indent = dom.child(place, "ind")?;
            let out = points(dom.attr(indent, "hanging")).map(|out| -out);
            out.or_else(|| points(dom.attr(indent, "firstLine")))
        });
        let side = |names: [&str; 2]| {
            let mut names = names.iter();
            names.find_map(|name| points(first(dom, near, "ind", name)))
        };
        let edges = places.iter().find_map(|&place| dom.child(place, "pBdr"));
        let edge = |name: &str| edge(dom, dom.child(edges?, name)?);
        let mark = dom.path(paragraph, &["pPr", "rPr"]);
        let usual = self.ink(&self.sheet.letters(dom, mark, &styles));
        let (label, counted) = list.map_or((None, None), |(text, format, counted)| {
            let places = format
                .into_iter()
                .chain(self.sheet.letters(dom, mark, &styles));
            let mut label = self.ink(&places.collect::<Vec<_>>());
            label.text = text;
            (Some(label), Some(counted))
        });
        let spaces = ["before", "after"].map(|side| value("spacing", side).unwrap_or(0.0));
        let empty = Line {
            id: self.ids.get(&paragraph).cloned(),
            lines: dom.attr(paragraph, LINES).map(Into::into),
            marks: named(dom, paragraph),
            align: match first(dom, &places, "jc", "val") {
                Some("center") => "center",
                Some("right" | "end") => "right",
                Some("both" | "distribute") => "justify",
                _ => "left",
            },
            before: spaces[0],
            after: spaces[1],
            leading: if fixed { leading } else { leading / 12.0 },
            fixed,
            least: rule == Some("atLeast"),
            left: side(["left", "start"]).unwrap_or(0.0),
            right: side(["right", "end"]).unwrap_or(0.0),
            first: hang.unwrap_or(0.0),
            label,
            counted,
            spaces,
            stops: stops(dom, &places),
            fill: places
                .iter()
                .find_map(|&place| dom.child(place, "shd"))
                .and_then(|shade| color(dom.attr(shade, "fill"))),
            rules: ["top", "right", "bottom", "left"].map(edge),
            heading: first(dom, &places, "outlineLvl", "val")
                .and_then(|level| level.parse::<usize>().ok())
                .filter(|level| *level < 9)
                .map(|level| level + 1),
            keep: ["keepNext", "keepLines"].map(|name| on(dom, &places, name)),
            turned: turned(dom, paragraph),
            size: usual.size,
            font: usual.font.clone(),
            style: dom
                .value(paragraph, &["pPr", "pStyle"])
                .unwrap_or_default()
                .into(),
            close: on(dom, &places, "contextualSpacing"),
            ..Line::default()
        };
        let frame = places.iter().find_map(|&place| dom.child(place, "framePr"));
        let frame =
            frame.filter(|&frame| dom.attr(frame, "dropCap").is_none_or(|kind| kind == "none"));
        let mut reader = Reader {
            stops: empty.stops.clone(),
            tabs: 0,
            offset: 0,
            fields: std::mem::take(&mut self.open),
            listed: None,
            parts: vec![Vec::new()],
        };
        if frame.is_none() {
            for (_, thing) in std::mem::take(&mut self.held) {
                reader.add(Piece::Thing(thing.into()));
            }
        }
        reader.lists();
        self.read(paragraph, &styles, &mut reader);
        let listed = reader.listed.take().map(|code| Listed {
            code,
            level: styles.first().map_or(1, |&style| listed_level(dom, style)),
        });
        self.open = std::mem::take(&mut reader.fields);
        // A field without a result in a broken file would hide all that follows.
        self.open.retain(|field| field.result);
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
            counted: empty.counted.clone().filter(|_| index == 0),
            listed: listed.clone(),
            pieces: join(part.into_iter().map(|(_, piece)| piece)),
            turned: empty.turned && index == 0,
            ..empty.clone()
        };
        let lines = parts.into_iter().enumerate().map(line).collect();
        let Some(frame) = frame else { return lines };
        self.hold(frame, lines);
        Vec::new()
    }

    /// The number or the sign of a paragraph in a list, with its formatting. The list also says how far in it stands.
    fn label(&mut self, places: &mut Vec<Node>) -> Option<(String, Option<Node>, Counted)> {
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
        let text = self.counts.next(dom, numbers, list, level)?;
        let place = numbers.place(dom, list, level)?;
        if let Some(format) = dom.child(place, "pPr") {
            places.insert(at + 1, format);
        }
        let counted = Counted {
            level,
            parts: self.counts.parts(list, level),
            end: match dom.value(place, &["suff"]) {
                Some("space") => "space",
                Some("nothing") => "nothing",
                _ => "tab",
            },
        };
        (!text.is_empty()).then_some((text, dom.child(place, "rPr"), counted))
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
            small_caps: on(dom, places, "smallCaps"),
            raise: match first(dom, places, "vertAlign", "val") {
                Some("superscript") => Some("super"),
                Some("subscript") => Some("sub"),
                _ => None,
            },
            spread: points(first(dom, places, "spacing", "val")).unwrap_or(0.0),
            ..Text::default()
        }
    }

    /// Reads the runs of a paragraph in the order in which their text is counted.
    fn read(&mut self, parent: Node, styles: &[Node], reader: &mut Reader) {
        let dom = self.dom;
        for node in inside(dom, parent) {
            match dom.name(node) {
                "r" => self.run(node, styles, reader),
                "fldSimple" => {
                    let code = dom.attr(node, "instr").unwrap_or_default().to_string();
                    reader.fields.push(Field::new(code, true));
                    self.read(node, styles, reader);
                    reader.fields.pop();
                }
                "hyperlink" | "dir" | "bdo" => self.read(node, styles, reader),
                "oMath" | "oMathPara" => {
                    let mut text = self.ink(&self.sheet.letters(dom, None, styles));
                    text.text = formula(dom, node);
                    text.italic = true;
                    if reader.is_shown() && !text.text.is_empty() {
                        reader.add(Piece::Text(text));
                    }
                }
                _ => {}
            }
        }
    }

    fn run(&mut self, run: Node, styles: &[Node], reader: &mut Reader) {
        let dom = self.dom;
        let own = dom.child(run, "rPr");
        let mut places = self.sheet.letters(dom, own, styles);
        // Word marks the lines of a table of contents as links, but does not show them in that way.
        let named = own.and_then(|own| dom.value(own, &["rStyle"]));
        if reader.listed.is_some() && named == Some("Hyperlink") {
            places = self.sheet.letters(dom, None, styles);
            places.splice(0..0, own);
        }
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
                            reader.add(Piece::Thing(thing.into()));
                        }
                    }
                    continue;
                }
                kind
                @ ("footnoteReference" | "endnoteReference" | "footnoteRef" | "endnoteRef") => {
                    if reader.is_shown() && !hidden {
                        reader.add(Piece::Text(self.note(node, kind, &ink)));
                    }
                    continue;
                }
                _ => continue,
            };
            let length = text.len();
            if reader.is_shown() && !hidden {
                let (text, varies) = reader.computed(self.number, text);
                if !text.is_empty() {
                    let text = Text {
                        text,
                        varies,
                        ..ink.clone()
                    };
                    reader.add(Piece::Text(text));
                }
            }
            reader.offset += length;
        }
    }

    /// The number of a note, in the text and before the note itself.
    fn note(&mut self, node: Node, kind: &str, ink: &Text) -> Text {
        let end = kind.starts_with("end");
        let mut note = None;
        let number = if kind.ends_with("Reference") {
            let id = self.dom.attr(node, "id").unwrap_or_default();
            let noted = &mut self.noted[usize::from(end)];
            noted.push(id.into());
            note = (!end).then_some(noted.len() - 1);
            noted.len()
        } else {
            self.number
        };
        let way = if end { "lowerRoman" } else { "decimal" };
        Text {
            text: numeral(number as u32, way),
            note,
            raise: Some("super"),
            ..ink.clone()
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
        let mut thing = self.shape(dom.children(data).into_iter().next()?, [width, height]);
        (thing.width, thing.height) = (width, height);
        let own = dom.child(holder, "docPr");
        let words = own.and_then(|own| dom.attr(own, "descr"));
        thing.words = words.filter(|words| !words.is_empty()).map(Into::into);
        if let Some(unseen) = &mut thing.unseen {
            let name = dom
                .child(holder, "docPr")
                .and_then(|own| dom.attr(own, "name"));
            unseen.name = name.unwrap_or_default().into();
        }
        if dom.is(holder, "inline") {
            return Some(thing);
        }
        thing.behind = dom.attr(holder, "behindDoc").is_some_and(is_on);
        let [top, right, bottom, left] = self.margins();
        let [wide, high] = self.paper();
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
    fn shape(&mut self, node: Node, size: [f32; 2]) -> Thing {
        let dom = self.dom;
        let format = dom
            .child(node, "spPr")
            .or_else(|| dom.child(node, "grpSpPr"));
        let place = format.and_then(|format| dom.child(format, "xfrm"));
        let own = place.map(|place| frame(dom, place)).unwrap_or_default();
        let mut thing = Thing::default();
        match dom.name(node) {
            "pic" => {
                if let Some(format) = format {
                    thing = self.theme.shape(dom, &[format], None, size);
                }
                let fill = dom.child(node, "blipFill");
                let id = fill.and_then(|fill| dom.attr(dom.child(fill, "blip")?, "embed"));
                self.show(&mut thing, id);
                thing.crop = fill.map_or([0.0; 4], |fill| crop(dom, fill));
            }
            "wsp" => {
                let format = format.unwrap_or(node);
                let style = dom.child(node, "style");
                thing = self.theme.shape(dom, &[format], style, size);
                if let Some(id) = thing.picture.take() {
                    self.show(&mut thing, Some(&id));
                }
                if let Some(text) = dom.path(node, &["txbx", "txbxContent"]) {
                    let body = dom.child(node, "bodyPr");
                    thing.settle(dom, body.as_slice(), INSET);
                    thing.blocks = self.blocks(text, &[]);
                }
            }
            "wgp" | "grpSp" => {
                let Some(place) = place else { return thing };
                let stretch = stretch(dom, place);
                for child in dom.children(node) {
                    let format = dom
                        .child(child, "spPr")
                        .or_else(|| dom.child(child, "grpSpPr"));
                    let Some(place) = format.and_then(|format| dom.child(format, "xfrm")) else {
                        continue;
                    };
                    let place = stretch(frame(dom, place));
                    let mut part = self.shape(child, place.size);
                    part.flow = Flow::Over;
                    [part.x, part.y] = place.at;
                    [part.width, part.height] = place.size;
                    thing.inside.push(part);
                }
            }
            "relIds" => {
                let words = Words {
                    dom,
                    theme: &self.theme,
                    lists: Vec::new(),
                    color: None,
                    strong: false,
                    size: 18.0,
                    scale: 1.0,
                    tight: 0.0,
                    number: None,
                };
                let id = dom.attr(node, "dm").unwrap_or_default();
                match self.media.drawn(id, &words, size) {
                    Some(inside) => thing.inside = inside,
                    None => thing.unseen = Some(Unseen::of("object")),
                }
            }
            "chart" => {
                let id = dom.attr(node, "id").unwrap_or_default();
                let media = &self.media;
                thing.picture = media.chart(dom, &self.theme, id, size, &mut self.pictures);
                if thing.picture.is_none() {
                    thing.unseen = Some(Unseen::of("chart"));
                }
            }
            _ => thing.unseen = Some(Unseen::of("object")),
        }
        (thing.turn, thing.flip) = (own.turn, own.flip);
        thing
    }

    /// Puts a picture into a thing, by its id. A picture that browsers do not know is only named.
    fn show(&mut self, thing: &mut Thing, id: Option<&str>) {
        let Some(id) = id else { return };
        thing.picture = self.media.picture(self.package, id, &mut self.pictures);
        if thing.picture.is_none() {
            thing.unseen = Some(Unseen::of("picture"));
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
        let length = |name: &str| style.get(name).and_then(|value| css_length(value));
        // Words behind the text of every page are drawn by whoever shows the pages.
        if let Some(words) = dom.child(shape, "textpath") {
            return self.stamp(shape, words, &style);
        }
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
            self.show(&mut thing, id);
            // Such as a drawing of Visio, which Word shows as a picture.
            let object = dom.child(node, "OLEObject");
            if let (Some(unseen), Some(object)) = (&mut thing.unseen, object) {
                let program = dom.attr(object, "ProgID").unwrap_or_default();
                let program = program.split('.').next().unwrap_or_default();
                *unseen = Unseen {
                    kind: "object",
                    name: program.into(),
                };
            }
        } else {
            thing.fill = color(
                dom.attr(shape, "fillcolor")
                    .map(|color| color.trim_start_matches('#')),
            );
        }
        if let Some(text) = dom.find(shape, &["txbxContent"]).first() {
            thing.inset = INSET;
            thing.blocks = self.blocks(*text, &[]);
        }
        Some(thing)
    }

    /// Words that go across the page, such as "Draft".
    fn stamp(
        &mut self,
        shape: Node,
        words: Node,
        style: &HashMap<String, String>,
    ) -> Option<Thing> {
        let dom = self.dom;
        let text = dom.attr(words, "string").filter(|_| self.stamped)?;
        let length = |name: &str| style.get(name).and_then(|value| css_length(value));
        let (width, height) = (length("width")?, length("height")?);
        let [top, right, bottom, left] = self.margins();
        let [wide, high] = self.paper();
        let fill = dom.attr(shape, "fillcolor").unwrap_or("silver");
        let opacity = dom.child(shape, "fill");
        let opacity = opacity.and_then(|fill| dom.attr(fill, "opacity"));
        let turn = style.get("rotation").and_then(|turn| turn.parse().ok());
        let middle = |from: f32, room: f32, own: f32| from + (room - own) / 2.0;
        self.loose.push(Thing {
            width,
            height,
            x: middle(left, wide - left - right, width),
            y: middle(top, high - top - bottom, height),
            flow: Flow::Over,
            behind: true,
            turn: turn.unwrap_or(0.0),
            art: Some(WordArt {
                text: text.into(),
                color: fill.split_whitespace().next().unwrap_or("silver").into(),
                opacity: opacity.and_then(share).unwrap_or(1.0),
            }),
            ..Thing::default()
        });
        None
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
        let margin = |side: &str| {
            formats.iter().find_map(|&format| {
                let margins = dom.child(format, "tblCellMar")?;
                points(dom.attr(dom.child(margins, side)?, "w"))
            })
        };
        let padding = ["left", "right"].map(|side| margin(side).unwrap_or(PADDING));
        let room = ["top", "bottom"].map(|side| margin(side).unwrap_or(0.0));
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
        let named = |parent: Node, name: &str| {
            let mut nodes = inside(dom, parent);
            nodes.retain(|&node| dom.is(node, name));
            nodes
        };
        let rows = named(table, "tr");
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
        let mut heads = true;
        for (index, &row) in rows.iter().enumerate() {
            let height = dom.path(row, &["trPr", "trHeight"]);
            let is = |name: &str| {
                let switch = dom.path(row, &["trPr", name]);
                switch.is_some_and(|switch| dom.attr(switch, "val").is_none_or(is_on))
            };
            // Only the first rows can be repeated.
            heads &= is("tblHeader");
            let mut cells: Vec<GridCell> = Vec::new();
            let mut column = 0;
            for cell in named(row, "tc") {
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
                let styled = |kind: &&str| {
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
                    .flat_map(styled)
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
                let own = |side: &str| {
                    let margins = dom.child(format?, "tcMar")?;
                    points(dom.attr(dom.child(margins, side)?, "w"))
                };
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
                    padding: [
                        own("left").unwrap_or(padding[0]),
                        own("right").unwrap_or(padding[1]),
                    ],
                    room: [
                        own("top").unwrap_or(room[0]),
                        own("bottom").unwrap_or(room[1]),
                    ],
                    turned: match value(&["textDirection"]) {
                        Some("btLr") => Some("up"),
                        Some("tbRl" | "tbRlV") => Some("down"),
                        _ => None,
                    },
                    blocks: self.blocks(cell, &around),
                });
            }
            let first = dom.find(row, &["p"]).first().copied();
            grid.rows.push(GridRow {
                id: self.ids.get(&row).cloned(),
                lines: dom.attr(row, LINES).map(Into::into),
                height: points(height.and_then(|height| dom.attr(height, "val"))).unwrap_or(0.0),
                head: heads,
                whole: is("cantSplit"),
                turned: first.is_some_and(|first| turned(dom, first)),
                cells,
            });
        }
        grid.widths = columns;
        grid
    }
}

/// The children of a node, with those of content controls and of changes that somebody made in their places.
fn inside(dom: &Dom, parent: Node) -> Vec<Node> {
    let mut found = Vec::new();
    for child in dom.children(parent) {
        match dom.name(child) {
            "sdt" => {
                let content = dom.child(child, "sdtContent");
                found.extend(content.map_or(Vec::new(), |content| inside(dom, content)));
            }
            "customXml" | "smartTag" | "ins" | "moveTo" => found.extend(inside(dom, child)),
            "del" | "moveFrom" => {}
            _ => found.push(child),
        }
    }
    found
}

/// Whether Word began a new page with a paragraph when it wrote the file.
fn turned(dom: &Dom, paragraph: Node) -> bool {
    let inside = dom.descend(paragraph, |name| matches!(name, "pPr" | "rPr"));
    let mut inside = inside.into_iter().map(|node| dom.name(node));
    inside.find(|name| matches!(*name, "t" | "drawing" | "pict" | "lastRenderedPageBreak"))
        == Some("lastRenderedPageBreak")
}

/// A formula in one line.
fn formula(dom: &Dom, node: Node) -> String {
    let all = |nodes: Vec<Node>| -> String {
        let nodes = nodes.into_iter();
        nodes.map(|node| formula(dom, node)).collect()
    };
    let part = |name: &str| {
        let part = dom.child(node, name);
        part.map_or(String::new(), |part| formula(dom, part))
    };
    let single = |text: String| {
        if text.chars().count() > 1 {
            format!("({text})")
        } else {
            text
        }
    };
    match dom.name(node) {
        "t" => dom.text(node),
        "f" => format!("{}/{}", single(part("num")), single(part("den"))),
        "sSup" => format!("{}^{}", part("e"), single(part("sup"))),
        "sSub" => format!("{}_{}", part("e"), single(part("sub"))),
        "rad" => format!("√{}", single(part("e"))),
        "d" => format!("({})", part("e")),
        "nary" => {
            let sign = dom.path(node, &["naryPr", "chr"]);
            let sign = sign.and_then(|sign| dom.attr(sign, "val")).unwrap_or("∫");
            format!("{sign} {}", part("e"))
        }
        name if name.ends_with("Pr") => String::new(),
        _ => all(dom.children(node)),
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
    listed: Option<String>,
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
                self.lists();
            }
            _ => {
                self.fields.pop();
            }
        }
    }

    /// Notes that the paragraph belongs to a table of contents or of figures.
    fn lists(&mut self) {
        let mut codes = self.fields.iter().map(|field| field.code.trim());
        let code = codes.find(|code| code.starts_with("TOC"));
        self.listed = code.map(Into::into).or(self.listed.take());
    }

    /// The number of the page in place of the one that Word wrote last. Other texts stay.
    fn computed(&mut self, page: usize, old: String) -> (String, Option<Varies>) {
        let Some(field) = self.fields.last_mut() else {
            return (old, None);
        };
        let (text, varies) = match field.code.split_whitespace().next() {
            Some("PAGE") => (page.to_string(), Varies::Page),
            Some("NUMPAGES" | "SECTIONPAGES") => ("…".into(), Varies::Pages),
            Some("STYLEREF") => match heading_of(&field.code) {
                Some(level) => (old, Varies::Heading(level)),
                None => return (old, None),
            },
            // What Word has written there is right.
            Some("PAGEREF") if old.trim().is_empty() => {
                let name = field.code.split_whitespace().nth(1);
                (old, Varies::PageOf(name.unwrap_or_default().into()))
            }
            _ => return (old, None),
        };
        let first = !std::mem::replace(&mut field.written, true);
        if first {
            (text, Some(varies))
        } else {
            (String::new(), None)
        }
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

/// Of a line in a table of contents, by the name of its style, such as `toc 2`.
/// Part of a whole, as in `.5`, `50%` or `32768f`.
fn share(value: &str) -> Option<f32> {
    let number = |digits: &str| digits.trim().parse::<f32>().ok();
    let share = match (value.strip_suffix('%'), value.strip_suffix('f')) {
        (Some(percent), _) => number(percent)? / 100.0,
        (_, Some(parts)) => number(parts)? / 65536.0,
        _ => number(value)?,
    };
    Some(share.clamp(0.0, 1.0))
}

/// The names that a paragraph has for other places of the text.
fn named(dom: &Dom, paragraph: Node) -> Vec<String> {
    let names = dom.find(paragraph, &["bookmarkStart"]).into_iter();
    let names = names.filter_map(|mark| dom.attr(mark, "name"));
    names
        .filter(|name| name.starts_with("_Toc"))
        .map(Into::into)
        .collect()
}

/// Word fills in a table of contents when it opens the file. Until then the lines that Fuku has written have neither the
/// numbers of the headings nor those of the pages.
fn number_contents(pages: &mut [Page]) {
    let lines = |page: &Page| {
        let lines = page.body.iter().filter_map(|block| match block {
            Block::Line(line) => line.label.as_ref().map(|label| (line, label)),
            Block::Table(_) => None,
        });
        let named = lines.flat_map(|(line, label)| {
            let names = line.marks.iter();
            names.map(|name| (name.clone(), label.text.clone()))
        });
        named.collect::<Vec<_>>()
    };
    let labels: HashMap<String, String> = pages.iter().flat_map(lines).collect();
    for block in pages.iter_mut().flat_map(|page| &mut page.body) {
        let Block::Line(line) = block else { continue };
        let leads = line.pieces.iter().find_map(|piece| match piece {
            Piece::Text(Text {
                varies: Some(Varies::PageOf(name)),
                ..
            }) => labels.get(name),
            _ => None,
        });
        if let (Some(label), Some(Piece::Text(text))) = (leads, line.pieces.first_mut()) {
            text.text.insert_str(0, &format!("{label} "));
        }
    }
}

fn listed_level(dom: &Dom, style: Node) -> usize {
    let name = dom.value(style, &["name"]).unwrap_or_default();
    let level = name.to_lowercase();
    let level = level
        .strip_prefix("toc ")
        .and_then(|level| level.trim().parse().ok());
    level.unwrap_or(1)
}

/// The level of the headings whose text a field repeats, such as 1 for `STYLEREF "Heading 1"`.
fn heading_of(code: &str) -> Option<usize> {
    let name = code.trim_start().strip_prefix("STYLEREF")?.trim_start();
    let (name, switches) = match name.strip_prefix('"') {
        Some(name) => name.split_once('"')?,
        None => name.split_once(char::is_whitespace).unwrap_or((name, "")),
    };
    // Others stand for the number of the heading.
    let numbers = ["\\n", "\\r", "\\w", "\\s"];
    let mut switches = switches.split_whitespace();
    if switches.any(|switch| numbers.contains(&switch)) {
        return None;
    }
    let digits = name.trim_end().rsplit(' ').next()?;
    digits.parse().ok().filter(|level| (1..=9).contains(level))
}

fn push(pages: &mut [Page], block: Block) {
    if let Some(page) = pages.last_mut() {
        add(&mut page.body, block);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opacity_is_written_in_several_ways() {
        let read = [".5", "50%", "32768f", "2", "x"].map(share);
        assert_eq!(read, [Some(0.5), Some(0.5), Some(0.5), Some(1.0), None]);
    }
}
