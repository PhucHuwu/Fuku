//! Moves a document into the file of the company, where it takes on the looks of the sample.

use std::collections::HashMap;

use super::{
    looks::{Kind, Look, Looks},
    numbers::{LEVELS, Numbers, headings, signs},
    start::{Heading, Typed},
};
use crate::{
    docx::{
        ink::{Sheet, first},
        order::{properties, put, set, unset},
        read::DocxFile,
    },
    model::{Item, Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// The lists of the document: 1 has bullets, and definition 2 counts the headings.
const BULLETS: &str = "1";
/// How far text inside of a list moves in with every level, in twentieths of a point.
const STEP: i32 = 425;

/// The document as Fuku writes it. Its paragraphs say what they are by their styles.
pub struct Content {
    pub blocks: Vec<Node>,
    styles: HashMap<String, Node>,
    /// Definitions of lists, by their id.
    definitions: HashMap<String, Node>,
    /// Where every numbered list begins.
    starts: HashMap<String, String>,
    /// Ending and data of every picture, by the id that the text uses.
    pictures: HashMap<String, (String, Vec<u8>)>,
}

impl Content {
    pub fn open(data: &[u8], dom: &mut Dom) -> Result<Self> {
        let package = Package::open(data)?;
        let main = package.main_part()?;
        let mut part = |kind: &str| {
            let name = package.related(&main, kind);
            let name = name.ok_or_else(|| TemplateError::new("Tài liệu thiếu định dạng."))?;
            dom.parse(&package.text(&name))
        };
        let (styles, numbering) = (part("styles")?, part("numbering")?);
        let root = dom.parse(&package.text(&main))?;
        let body = dom.child(root, "body");
        let mut blocks = body.map_or(Vec::new(), |body| dom.children(body));
        blocks.retain(|&block| !dom.is(block, "sectPr"));
        let by_id = |nodes: Vec<Node>, id: &str| {
            let named = |node: Node| Some((dom.attr(node, id)?.to_string(), node));
            nodes
                .into_iter()
                .filter_map(named)
                .collect::<HashMap<_, _>>()
        };
        let lists = by_id(dom.children_named(numbering, "num"), "numId");
        let start = |(id, list): (String, Node)| {
            let start = dom.value(list, &["lvlOverride", "startOverride"])?;
            Some((id, start.to_string()))
        };
        let mut pictures = HashMap::new();
        for rel in package.relationships(&main) {
            if rel.kind == "image" {
                let ending = rel.target.rsplit('.').next().unwrap_or("png").to_string();
                pictures.insert(rel.id, (ending, package.bytes(&rel.target)?.to_vec()));
            }
        }
        Ok(Self {
            blocks,
            styles: by_id(dom.children_named(styles, "style"), "styleId"),
            definitions: by_id(
                dom.children_named(numbering, "abstractNum"),
                "abstractNumId",
            ),
            starts: lists.into_iter().filter_map(start).collect(),
            pictures,
        })
    }

    /// Takes the table of contents out of the text.
    pub fn take_contents(&mut self, dom: &Dom) -> Vec<Node> {
        let field = |node: Node, kind: &str| {
            let marks = dom.find(node, &["fldChar"]).into_iter();
            marks
                .filter(|&mark| dom.attr(mark, "fldCharType") == Some(kind))
                .count()
                > 0
        };
        let Some(from) = self.blocks.iter().position(|&block| field(block, "begin")) else {
            return Vec::new();
        };
        let to = self.blocks[from..]
            .iter()
            .position(|&block| field(block, "end"));
        to.map_or(Vec::new(), |to| {
            self.blocks.drain(from..=from + to).collect()
        })
    }
}

/// Knows how every part of the document looks in this file.
pub struct Tailor<'f> {
    file: &'f mut DocxFile,
    sheet: Sheet,
    looks: Looks,
    numbers: Numbers,
    content: Content,
    /// Of headings, from the first level.
    heads: Vec<Look>,
    /// How many levels of the sample stand above its chapters.
    offset: usize,
    /// Lists that are ready, by their id in the document and the level.
    lists: HashMap<(String, u8), Look>,
    /// The ids that styles and definitions of the document have here.
    styles: HashMap<String, String>,
    definitions: HashMap<String, String>,
    /// Width of the text, in twentieths of a point.
    width: i32,
}

impl<'f> Tailor<'f> {
    /// `begin` is where the content of the sample begins, and `width` that of its text.
    pub fn new(
        file: &'f mut DocxFile,
        content: Content,
        begin: usize,
        sample: &[Heading],
        width: i32,
    ) -> Result<Self> {
        let main = file.main.clone();
        let sheet = Sheet::load(&mut file.package, &main)?;
        let numbers = Numbers::open(&mut file.package, &main)?;
        let sample: Vec<Heading> = sample
            .iter()
            .filter(|heading| heading.index >= begin)
            .cloned()
            .collect();
        let looks = Looks::read(file, &sheet, begin, &sample);
        let mut tailor = Self {
            file,
            sheet,
            looks,
            numbers,
            content,
            heads: Vec::new(),
            offset: 0,
            lists: HashMap::new(),
            styles: HashMap::new(),
            definitions: HashMap::new(),
            width,
        };
        tailor.prepare_headings(begin, &sample);
        Ok(tailor)
    }

    fn dom(&mut self) -> &mut Dom {
        &mut self.file.package.dom
    }

    /// Formatting that only names a style.
    fn styled(&mut self, style: &str) -> Look {
        let dom = self.dom();
        let paragraph = dom.create_named("w:pPr");
        set(dom, paragraph, "pStyle", &[("w:val", style)]);
        Look {
            paragraph: Some(paragraph),
            run: None,
        }
    }

    /// A style of the file by its usual name, or else the one of the document, which moves in.
    fn style(&mut self, own: &str, kind: &str, name: &str) -> String {
        if let Some(id) = self.styles.get(own) {
            return id.clone();
        }
        let known = self.sheet.named(&self.file.package.dom, kind, name);
        let id = known.unwrap_or_else(|| self.adopt(own, kind));
        self.styles.insert(own.into(), id.clone());
        id
    }

    /// Copies a style of the document into the file. It builds on the usual style there.
    fn adopt(&mut self, own: &str, kind: &str) -> String {
        let id = self.sheet.free_id(own);
        let Some(&style) = self.content.styles.get(own) else {
            return id;
        };
        let usual = match kind {
            "table" => self.usual_table(),
            _ => self.sheet.usual.clone(),
        };
        let dom = self.dom();
        let copy = dom.copy(style);
        dom.set_attr(copy, "w:styleId", id.as_str());
        unset(dom, copy, &["basedOn", "next"]);
        if let Some(usual) = usual {
            set(dom, copy, "basedOn", &[("w:val", &usual)]);
        }
        self.add_style(&id, copy);
        self.fit(own, copy);
        id
    }

    /// The letters in tables and of code are not larger than the text around them.
    fn fit(&mut self, own: &str, style: Node) {
        let dom = &self.file.package.dom;
        let format = dom
            .child(style, "rPr")
            .filter(|_| matches!(own, "TableText" | "Code"));
        let size = format.and_then(|format| dom.value(format, &["sz"])?.parse::<f32>().ok());
        let (Some(format), Some(size)) = (format, size) else {
            return;
        };
        if size / 2.0 >= self.usual_size() {
            unset(self.dom(), format, &["sz", "szCs"]);
        }
    }

    /// Of the text in the file, in points.
    fn usual_size(&self) -> f32 {
        let dom = &self.file.package.dom;
        let look = self.text();
        let style = look
            .paragraph
            .and_then(|format| dom.value(format, &["pStyle"]));
        let styles = self.sheet.chain(dom, style.or(self.sheet.usual.as_deref()));
        self.sheet
            .size(dom, &self.sheet.letters(dom, look.run, &styles))
    }

    fn usual_table(&self) -> Option<String> {
        self.sheet
            .named(&self.file.package.dom, "table", "Normal Table")
    }

    fn add_style(&mut self, id: &str, style: Node) {
        if let Some(root) = self.sheet.root {
            self.file.package.dom.append(root, style);
            self.sheet.add(id, style);
        }
    }

    // Headings

    /// Makes real headings of those in the sample, whether they had styles or were only typed.
    fn prepare_headings(&mut self, begin: usize, sample: &[Heading]) {
        let top = sample.iter().map(|heading| heading.level).min();
        self.offset = top.map_or(0, |top| usize::from(top) - 1);
        let by_hand = !sample.is_empty() && sample.iter().all(|heading| heading.by_hand);
        let typed: Vec<Option<Typed>> = (1..=LEVELS as u8)
            .map(|level| usual_number(sample, level))
            .collect();
        // The list and the level that count the headings above, if Word does it.
        let mut counted: Option<(String, usize)> = None;
        let mut any = false;
        let mut ids: Vec<String> = Vec::new();
        for level in 1..=LEVELS {
            let known = self.looks.get(Kind::Heading(level as u8));
            let look = match known {
                Some(look) if by_hand => self.define(level, look),
                Some(look) => look,
                None => self.unseen(level, by_hand),
            };
            let dom = &self.file.package.dom;
            let style = look
                .paragraph
                .and_then(|format| dom.value(format, &["pStyle"]));
            let style = style.unwrap_or_default().to_string();
            let own = self.list_of(look);
            let own = own.filter(|(list, depth)| self.numbers.counts(dom, list, *depth));
            counted = match (own, counted.take()) {
                (Some(own), _) => Some(own),
                // Levels that the sample does not show go on counting.
                (None, Some((list, above))) if known.is_none() && above + 1 < LEVELS => {
                    let dom = &mut self.file.package.dom;
                    self.numbers.extend(dom, &list, above + 1);
                    self.count_style(begin, &style, &list, above + 1);
                    Some((list, above + 1))
                }
                _ => None,
            };
            any |= counted.is_some();
            ids.push(style);
            self.heads.push(look);
        }
        if any {
            return;
        }
        let definition = if typed.iter().any(Option::is_some) {
            let xml = headings(&typed, &ids);
            self.dom().parse(&xml).ok()
        } else if sample.is_empty() {
            // The sample says nothing about headings, so they count as they do elsewhere.
            let own = self.content.definitions.get("2").copied();
            own.map(|own| {
                let dom = self.dom();
                let copy = dom.copy(own);
                for link in dom.find(copy, &["pStyle"]) {
                    dom.detach(link);
                }
                copy
            })
        } else {
            None
        };
        let Some(definition) = definition else { return };
        let dom = &mut self.file.package.dom;
        let definition = self.numbers.define(dom, definition);
        let list = self.numbers.list(dom, &definition, None);
        let first = typed.iter().position(Option::is_some).unwrap_or(0);
        for (level, id) in ids.iter().enumerate().skip(first) {
            self.count_style(begin, id, &list, level);
        }
    }

    /// How a heading looks that the sample does not show.
    fn unseen(&mut self, level: usize, by_hand: bool) -> Look {
        let name = format!("heading {level}");
        let existing = self.sheet.named(&self.file.package.dom, "paragraph", &name);
        match (existing, self.heads.last().copied()) {
            (Some(style), _) if !by_hand => self.styled(&style),
            (_, Some(above)) => self.continued(level, above),
            (Some(style), None) => self.styled(&style),
            (None, None) => {
                let own = format!("Heading{}", level.min(6));
                let id = self.adopt(&own, "paragraph");
                if let Some(style) = self.sheet.style(&id) {
                    let dom = self.dom();
                    set(dom, style, "name", &[("w:val", &name)]);
                    if let Some(format) = dom.child(style, "pPr") {
                        unset(dom, format, &["numPr"]);
                    }
                }
                self.styled(&id)
            }
        }
    }

    /// Everything with this style counts, but not what stands before the content.
    fn count_style(&mut self, begin: usize, id: &str, list: &str, level: usize) {
        let Some(style) = self.sheet.style(id) else {
            return;
        };
        let dom = &mut self.file.package.dom;
        let format = properties_of_style(dom, style);
        count(dom, format, list, level);
        let front = self.file.outline.parts[0].items[..begin].iter();
        for line in front.filter_map(Item::paragraph) {
            let paragraph = self.file.nodes[&line.id];
            let same = dom.value(paragraph, &["pPr", "pStyle"]) == Some(id);
            if same && dom.path(paragraph, &["pPr", "numPr"]).is_none() {
                let format = properties(dom, paragraph, "pPr");
                count(dom, format, "0", 0);
            }
        }
    }

    /// Gives the usual style for a heading the look of a typed one.
    fn define(&mut self, level: usize, look: Look) -> Look {
        let name = format!("heading {level}");
        let known = self.sheet.named(&self.file.package.dom, "paragraph", &name);
        let usual = self.sheet.usual.clone();
        let id = known.unwrap_or_else(|| self.sheet.free_id(&format!("Heading{level}")));
        let existing = self.sheet.style(&id);
        let dom = self.dom();
        let style = existing.unwrap_or_else(|| {
            let style = dom.create_named("w:style");
            dom.set_attr(style, "w:type", "paragraph");
            dom.set_attr(style, "w:styleId", id.as_str());
            set(dom, style, "name", &[("w:val", &name)]);
            set(dom, style, "qFormat", &[]);
            style
        });
        let like = look
            .paragraph
            .and_then(|format| dom.value(format, &["pStyle"]).map(String::from));
        unset(dom, style, &["basedOn", "next", "pPr", "rPr"]);
        if let Some(base) = like.or_else(|| usual.clone()).filter(|base| *base != id) {
            set(dom, style, "basedOn", &[("w:val", &base)]);
        }
        if let Some(usual) = usual {
            set(dom, style, "next", &[("w:val", &usual)]);
        }
        let format = match look.paragraph {
            Some(format) => {
                let copy = dom.copy(format);
                unset(dom, copy, &["pStyle", "rPr", "tabs", "numPr"]);
                copy
            }
            None => dom.create_named("w:pPr"),
        };
        set(dom, format, "keepNext", &[]);
        set(
            dom,
            format,
            "outlineLvl",
            &[("w:val", &(level - 1).to_string())],
        );
        put(dom, style, format);
        if let Some(run) = look.run {
            let copy = dom.copy(run);
            put(dom, style, copy);
        }
        if existing.is_none() {
            self.add_style(&id, style);
        }
        self.styled(&id)
    }

    /// A level that neither the sample nor its styles know looks like the one above.
    fn continued(&mut self, level: usize, above: Look) -> Look {
        let name = format!("heading {level}");
        let id = match self.sheet.named(&self.file.package.dom, "paragraph", &name) {
            Some(id) => id,
            None => self.sheet.free_id(&format!("Heading{level}")),
        };
        let dom = &mut self.file.package.dom;
        let like = above
            .paragraph
            .and_then(|format| dom.value(format, &["pStyle"]))
            .and_then(|style| self.sheet.style(style));
        let existing = self.sheet.style(&id);
        if let Some(like) = like {
            let style = dom.copy(like);
            dom.set_attr(style, "w:styleId", id.as_str());
            dom.remove_attr(style, "w:customStyle");
            unset(dom, style, &["aliases", "link", "rsid"]);
            set(dom, style, "name", &[("w:val", &name)]);
            let format = properties_of_style(dom, style);
            set(
                dom,
                format,
                "outlineLvl",
                &[("w:val", &(level - 1).to_string())],
            );
            if let Some(depth) = dom.path(format, &["numPr", "ilvl"]) {
                dom.set_attr(depth, "w:val", (level - 1).to_string());
            }
            if let Some(old) = existing {
                dom.insert_before(style, old);
                dom.detach(old);
                self.sheet.add(&id, style);
            } else {
                self.add_style(&id, style);
            }
        }
        let dom = self.dom();
        let paragraph = above.paragraph.map(|format| {
            let copy = dom.copy(format);
            set(dom, copy, "pStyle", &[("w:val", &id)]);
            if let Some(depth) = dom.path(copy, &["numPr", "ilvl"]) {
                dom.set_attr(depth, "w:val", (level - 1).to_string());
            }
            copy
        });
        Look { paragraph, ..above }
    }

    /// The list and the level of a look, from the look itself or from its style.
    fn list_of(&self, look: Look) -> Option<(String, usize)> {
        let dom = &self.file.package.dom;
        let format = look.paragraph?;
        let styles = self.sheet.chain(dom, dom.value(format, &["pStyle"]));
        let styles = styles
            .into_iter()
            .filter_map(|style| dom.child(style, "pPr"));
        let places: Vec<Node> = std::iter::once(format)
            .chain(styles)
            .filter_map(|place| dom.child(place, "numPr"))
            .collect();
        let list = first(dom, &places, "numId", "val").filter(|list| *list != "0")?;
        let level = first(dom, &places, "ilvl", "val").and_then(|level| level.parse().ok());
        Some((list.to_string(), level.unwrap_or(0)))
    }

    // Lists

    /// How the items of a list look, with a list of this file behind them.
    fn list(&mut self, own: &str, level: u8) -> Look {
        let key = (own.to_string(), level);
        if let Some(look) = self.lists.get(&key) {
            return *look;
        }
        let bullets = own == BULLETS;
        let kind = |level: u8| {
            if bullets {
                Kind::Bullet(level)
            } else {
                Kind::Number(level)
            }
        };
        // The same level in the sample, or the closest one above it.
        let found = (0..=level)
            .rev()
            .find_map(|other| Some((other, self.looks.get(kind(other))?)));
        let real = found.and_then(|(other, look)| {
            let (list, depth) = self.list_of(look)?;
            let depth = depth + usize::from(level - other);
            let (format, _) = self.numbers.level(&self.file.package.dom, &list, depth)?;
            let fits = (format == "bullet") == bullets && format != "none";
            fits.then_some((look, list, depth, other == level))
        });
        let look = if let Some((look, list, depth, same)) = real {
            let look = self.copied(look);
            let list = if bullets {
                list
            } else {
                self.restarted(own, &list)
            };
            if let Some(format) = look.paragraph {
                let dom = self.dom();
                if !same {
                    unset(dom, format, &["ind"]);
                }
                count(dom, format, &list, depth);
            }
            look
        } else if let (Some((other, look)), true, false) =
            (found, bullets, self.looks.signs.is_empty())
        {
            let look = self.copied(look);
            let list = self.own_list(&signs(&self.looks.signs.clone()), "signs");
            if let Some(format) = look.paragraph {
                let dom = self.dom();
                if other < level {
                    indent(dom, format, i32::from(level - other) * STEP);
                }
                count(dom, format, &list, usize::from(level));
            }
            look
        } else {
            let look = self.text();
            let look = self.copied(look);
            let list = self.moved_list(own);
            let paragraph = look
                .paragraph
                .unwrap_or_else(|| self.dom().create_named("w:pPr"));
            let dom = self.dom();
            unset(dom, paragraph, &["ind"]);
            count(dom, paragraph, &list, usize::from(level));
            Look {
                paragraph: Some(paragraph),
                ..look
            }
        };
        self.lists.insert(key, look);
        look
    }

    fn copied(&mut self, look: Look) -> Look {
        let dom = self.dom();
        Look {
            paragraph: Some(match look.paragraph {
                Some(format) => dom.copy(format),
                None => dom.create_named("w:pPr"),
            }),
            run: look.run,
        }
    }

    /// Another list with the numbers of the sample, which begins where the one in the document does.
    fn restarted(&mut self, own: &str, like: &str) -> String {
        let start = self.content.starts.get(own).cloned();
        let dom = &mut self.file.package.dom;
        match self.numbers.definition(dom, like) {
            Some(definition) => {
                let start = start.as_deref().unwrap_or("1");
                self.numbers.list(dom, &definition, Some(start))
            }
            None => like.to_string(),
        }
    }

    /// A list that the file does not have yet. `name` tells it from others.
    fn own_list(&mut self, definition: &str, name: &str) -> String {
        if let Some(list) = self.definitions.get(name) {
            return list.clone();
        }
        let dom = &mut self.file.package.dom;
        let Ok(definition) = dom.parse(definition) else {
            return "0".into();
        };
        let definition = self.numbers.define(dom, definition);
        let list = self.numbers.list(dom, &definition, None);
        self.definitions.insert(name.into(), list.clone());
        list
    }

    /// A list of the document with its own bullets or numbers.
    fn moved_list(&mut self, own: &str) -> String {
        let bullets = own == BULLETS;
        let kind = if bullets { "0" } else { "1" };
        let dom = &mut self.file.package.dom;
        let definition = match self.definitions.get(kind) {
            Some(definition) => definition.clone(),
            None => {
                let Some(&definition) = self.content.definitions.get(kind) else {
                    return "0".into();
                };
                let copy = dom.copy(definition);
                let id = self.numbers.define(dom, copy);
                self.definitions.insert(kind.into(), id.clone());
                id
            }
        };
        if bullets {
            if let Some(list) = self.definitions.get("bullets") {
                return list.clone();
            }
            let list = self.numbers.list(dom, &definition, None);
            self.definitions.insert("bullets".into(), list.clone());
            return list;
        }
        let start = self.content.starts.get(own).map_or("1", |start| start);
        self.numbers.list(dom, &definition, Some(start))
    }

    // The text

    fn text(&self) -> Look {
        self.looks.get(Kind::Text).unwrap_or_default()
    }

    /// Everything of the document in the looks of the file.
    pub fn blocks(&mut self) -> Vec<Node> {
        let blocks = std::mem::take(&mut self.content.blocks);
        for &block in &blocks {
            self.block(block);
        }
        blocks
    }

    pub fn contents(&mut self) -> Vec<Node> {
        let contents = self.content.take_contents(&self.file.package.dom);
        for &line in &contents {
            self.block(line);
        }
        contents
    }

    fn block(&mut self, block: Node) {
        if self.file.package.dom.is(block, "tbl") {
            return self.table(block);
        }
        let dom = &self.file.package.dom;
        let value = |names: &[&str]| dom.value(block, names).map(String::from);
        let style = value(&["pPr", "pStyle"]).unwrap_or_default();
        let list = value(&["pPr", "numPr", "numId"]);
        let level = value(&["pPr", "numPr", "ilvl"]).and_then(|level| level.parse().ok());
        if dom.has(block, &["drawing"]) {
            self.picture(block);
        } else if let Some(level) = style.strip_prefix("Heading") {
            let level = level.parse::<usize>().unwrap_or(1);
            let look = self.heads[(level - 1 + self.offset).min(LEVELS - 1)];
            // Headings that bring their own numbers are not counted again.
            let plain = list.as_deref() == Some("0");
            self.dress(block, look, false);
            if plain {
                let dom = self.dom();
                let format = properties(dom, block, "pPr");
                count(dom, format, "0", 0);
            }
        } else if let Some(level) = style.strip_prefix("TOC") {
            let level = level.to_string();
            let id = self.contents_style(&style, &level);
            let look = self.styled(&id);
            self.dress(block, look, true);
        } else if style == "ListParagraph" {
            let look = self.list(&list.unwrap_or_default(), level.unwrap_or(0));
            self.dress(block, look, true);
        } else if style == "Caption" {
            self.caption(block);
        } else if style == "Title" || style == "Code" {
            let id = self.style(&style, "paragraph", &style);
            let look = self.styled(&id);
            self.dress(block, look, style == "Code");
        } else if style == "TableText" {
            let look = self.looks.get(Kind::Cell).unwrap_or_else(|| self.text());
            self.dress(block, look, true);
        } else {
            let look = self.text();
            self.dress(block, look, true);
        }
    }

    fn contents_style(&mut self, own: &str, level: &str) -> String {
        let known = self.styles.contains_key(own);
        let id = self.style(own, "paragraph", &format!("toc {level}"));
        // Page numbers stand at the end of the line, wherever that is here.
        let moved = !known && id.starts_with("TOC");
        if moved
            && let Some(style) = self.sheet.style(&id)
            && self.content.styles.contains_key(own)
        {
            let width = self.width.to_string();
            let dom = self.dom();
            if let Some(tab) = dom.path(style, &["pPr", "tabs", "tab"])
                && dom.attr(tab, "leader") == Some("dot")
            {
                dom.set_attr(tab, "w:pos", width);
            }
        }
        id
    }

    /// Gives a paragraph the look of others in the file. What the document says about this one stays:
    /// that it belongs to the next one, stands in the middle or further in. `emphasis` keeps bold words and the like.
    fn dress(&mut self, paragraph: Node, look: Look, emphasis: bool) {
        let dom = self.dom();
        let own = dom.child(paragraph, "pPr");
        let format = match look.paragraph {
            Some(format) => dom.copy(format),
            None => dom.create_named("w:pPr"),
        };
        if let Some(own) = own {
            if dom.child(own, "keepNext").is_some() {
                set(dom, format, "keepNext", &[]);
            }
            if let Some(place) = dom.child(own, "jc") {
                // The middle of the page, not of what a first line leaves.
                unset(dom, format, &["ind"]);
                put(dom, format, place);
            }
            let left = dom
                .child(own, "ind")
                .and_then(|place| dom.attr(place, "left")?.parse::<i32>().ok());
            if let Some(left) = left {
                indent(dom, format, left);
            }
            dom.detach(own);
        }
        dom.prepend(paragraph, format);
        for run in dom.find(paragraph, &["r"]) {
            let own = dom.child(run, "rPr");
            let format = match look.run {
                Some(format) => dom.copy(format),
                None => dom.create_named("w:rPr"),
            };
            if let Some(own) = own {
                if emphasis {
                    for word in dom.children(own) {
                        put(dom, format, word);
                    }
                }
                dom.detach(own);
            }
            if !dom.children(format).is_empty() {
                dom.prepend(run, format);
            }
        }
    }

    fn caption(&mut self, paragraph: Node) {
        if let Some(look) = self.looks.get(Kind::Caption) {
            if let Some(format) = self.dom().child(paragraph, "pPr") {
                unset(self.dom(), format, &["jc"]);
            }
            return self.dress(paragraph, look, false);
        }
        let known = self
            .sheet
            .named(&self.file.package.dom, "paragraph", "caption");
        match known {
            Some(style) => {
                let look = self.styled(&style);
                self.dress(paragraph, look, false);
            }
            None => {
                let look = self.text();
                self.dress(paragraph, look, true);
            }
        }
    }

    /// Lines of a fixed height would cut a picture off.
    fn picture(&mut self, paragraph: Node) {
        let look = self.looks.get(Kind::Picture).unwrap_or_else(|| self.text());
        let look = self.copied(look);
        let format = look.paragraph.expect("copies have a format");
        let dom = self.dom();
        unset(dom, format, &["ind"]);
        match dom.child(format, "spacing") {
            Some(spacing) => {
                dom.set_attr(spacing, "w:line", "240");
                dom.set_attr(spacing, "w:lineRule", "auto");
            }
            None => {
                set(
                    dom,
                    format,
                    "spacing",
                    &[("w:line", "240"), ("w:lineRule", "auto")],
                );
            }
        }
        set(dom, format, "ind", &[("w:left", "0"), ("w:firstLine", "0")]);
        self.dress(paragraph, look, true);
        let format = properties(self.dom(), paragraph, "pPr");
        set(
            self.dom(),
            format,
            "ind",
            &[("w:left", "0"), ("w:firstLine", "0")],
        );
        for picture in self.dom().find(paragraph, &["blip"]) {
            let own = self.dom().attr(picture, "embed").map(String::from);
            let Some((ending, data)) = own.and_then(|own| self.content.pictures.get(&own)) else {
                continue;
            };
            let kind = if ending == "png" {
                "image/png"
            } else {
                "image/jpeg"
            };
            let main = self.file.main.clone();
            let folder = main.rsplit_once('/').map_or("", |(folder, _)| folder);
            let name = format!("{folder}/media/image1.{ending}");
            let part = self.file.package.add_part(&name, kind, data.clone());
            let id = self.file.package.relate(&main, "image", &part);
            let dom = self.dom();
            dom.set_attr(picture, "r:embed", id);
        }
        // The file may not know these names yet.
        const NAMES: [(&str, &str); 2] = [
            (
                "xmlns:wp",
                "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
            ),
            (
                "xmlns:r",
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
            ),
        ];
        for drawing in self.dom().find(paragraph, &["inline"]) {
            for (name, space) in NAMES {
                self.dom().set_attr(drawing, name, space);
            }
        }
    }

    fn table(&mut self, table: Node) {
        let dom = &self.file.package.dom;
        // People sign in a table without lines.
        if dom.path(table, &["tblPr", "tblStyle"]).is_none() {
            let look = self.text();
            for paragraph in dom.find(table, &["p"]) {
                self.dress(paragraph, look, true);
            }
            return;
        }
        if self.looks.table.is_none() {
            return self.plain_table(table);
        }
        let cell = self.looks.get(Kind::Cell).or(self.looks.get(Kind::Text));
        let cell = cell.unwrap_or_default();
        let head = self.looks.get(Kind::Head).unwrap_or(cell);
        let title = self.looks.get(Kind::Title).unwrap_or(head);
        let Some(known) = &self.looks.table else {
            return;
        };
        let (format, bold, first) = (known.table, known.bold, known.first);
        let [title_cell, head_cell, body_cell] =
            [known.title.or(known.head), known.head, known.cell];
        let dom = self.dom();
        let own = properties(dom, table, "tblPr");
        let format = dom.copy(format);
        for name in ["tblW", "tblLayout"] {
            if let Some(place) = dom.child(own, name) {
                put(dom, format, place);
            }
        }
        dom.insert_before(format, own);
        dom.detach(own);
        let color = head_cell.and_then(|_| self.head_color());
        for (index, row) in self
            .dom()
            .children_named(table, "tr")
            .into_iter()
            .enumerate()
        {
            let dom = &self.file.package.dom;
            let on_top = dom.path(row, &["trPr", "tblHeader"]).is_some();
            for place in dom.children_named(row, "tc") {
                let dom = self.dom();
                let own = properties(dom, place, "tcPr");
                // The name of the table or of a group of rows goes over all columns.
                let whole = dom.child(own, "gridSpan").is_some();
                let (like, look) = match (on_top, whole) {
                    (true, true) => (title_cell, title),
                    (true, false) => (head_cell, head),
                    (false, _) => (body_cell, cell),
                };
                let shade = dom.child(own, "shd").filter(|_| whole && !on_top);
                let shade = shade.and_then(|shade| dom.attr(shade, "fill").map(String::from));
                unset(dom, own, &["shd"]);
                for property in like.map_or(Vec::new(), |like| dom.children(like)) {
                    let copy = dom.copy(property);
                    put(dom, own, copy);
                }
                if let Some(shade) = shade {
                    let fill = tinted(&shade, color.as_deref());
                    let clear = [("w:val", "clear"), ("w:color", "auto"), ("w:fill", &*fill)];
                    set(dom, own, "shd", &clear);
                }
                for line in dom.children_named(place, "p") {
                    if on_top && !bold {
                        for format in self.dom().find(line, &["rPr"]) {
                            unset(self.dom(), format, &["b"]);
                        }
                    }
                }
                self.cell(place, look);
                // The style of the table only knows the first row.
                if let (Some(first), true) = (first, on_top && index > 0) {
                    self.like_first(place, first);
                }
            }
        }
    }

    /// A table when the file has none that could be a sample.
    fn plain_table(&mut self, table: Node) {
        let style = self.style("TableGrid", "table", "Table Grid");
        let text = self.style("TableText", "paragraph", "Table Text");
        let look = self.styled(&text);
        let dom = self.dom();
        if let Some(format) = dom.child(table, "tblPr") {
            set(dom, format, "tblStyle", &[("w:val", &style)]);
        }
        for row in dom.children_named(table, "tr") {
            for place in self.dom().children_named(row, "tc") {
                self.cell(place, look);
            }
        }
    }

    /// Dresses what stands in a cell: mostly words, but a step can hold lists, code, pictures and tables.
    fn cell(&mut self, place: Node, look: Look) {
        for inner in self.dom().children(place) {
            let dom = &self.file.package.dom;
            if dom.is(inner, "tbl") {
                self.table(inner);
            } else if dom.is(inner, "p") {
                let value = |names: &[&str]| dom.value(inner, names).map(String::from);
                let plain = value(&["pPr", "pStyle"]).as_deref() == Some("TableText");
                let list = value(&["pPr", "numPr", "numId"]);
                let level = value(&["pPr", "numPr", "ilvl"]).and_then(|level| level.parse().ok());
                if dom.has(inner, &["drawing"]) || !plain {
                    self.block(inner);
                } else if let Some(list) = list {
                    let look = self.list_in_cell(&list, level.unwrap_or(0), look);
                    self.dress(inner, look, true);
                } else {
                    self.dress(inner, look, true);
                }
            }
        }
    }

    /// The bullets and numbers of lists outside of tables, with the letters of a cell.
    fn list_in_cell(&mut self, list: &str, level: u8, cell: Look) -> Look {
        let outside = self.list(list, level);
        let look = self.copied(cell);
        let dom = self.dom();
        if let (Some(format), Some(outside)) = (look.paragraph, outside.paragraph) {
            unset(dom, format, &["ind"]);
            for name in ["numPr", "ind"] {
                if let Some(place) = dom.child(outside, name) {
                    let copy = dom.copy(place);
                    put(dom, format, copy);
                }
            }
        }
        look
    }

    /// The colour behind the names of the columns.
    fn head_color(&self) -> Option<String> {
        let known = self.looks.table.as_ref()?;
        let dom = &self.file.package.dom;
        let color = |format: Node| {
            let shade = dom.child(format, "shd")?;
            dom.attr(shade, "fill").map(String::from)
        };
        let first = known.first.and_then(|first| dom.child(first, "tcPr"));
        known.head.and_then(color).or(first.and_then(color))
    }

    fn like_first(&mut self, place: Node, first: Node) {
        let dom = self.dom();
        let own = properties(dom, place, "tcPr");
        let part = dom.child(first, "tcPr");
        for property in part.map_or(Vec::new(), |part| dom.children(part)) {
            let known = dom.name(property).to_string();
            if dom.child(own, &known).is_none() {
                let copy = dom.copy(property);
                put(dom, own, copy);
            }
        }
        let Some(part) = dom.child(first, "rPr") else {
            return;
        };
        for run in dom.find(place, &["r"]) {
            let own = properties(dom, run, "rPr");
            for word in dom.children(part) {
                let known = dom.name(word).to_string();
                if dom.child(own, &known).is_none() {
                    let copy = dom.copy(word);
                    put(dom, own, copy);
                }
            }
        }
    }
}

/// As light as `own`, but in the tone of the file. Without a colour it becomes grey.
fn tinted(own: &str, tone: Option<&str>) -> String {
    let parts = |color: &str| -> Option<[u32; 3]> {
        let all = u32::from_str_radix(color, 16)
            .ok()
            .filter(|_| color.len() == 6)?;
        Some([all >> 16 & 0xFF, all >> 8 & 0xFF, all & 0xFF])
    };
    let darkest = |[red, green, blue]: [u32; 3]| 255 - red.min(green).min(blue);
    let Some(strength) = parts(own).map(darkest) else {
        return own.into();
    };
    let tone = tone.and_then(parts).filter(|tone| darkest(*tone) > 0);
    let tone = tone.unwrap_or([0; 3]);
    let most = darkest(tone);
    let mixed = tone.map(|part| 255 - (255 - part) * strength / most);
    let [red, green, blue] = mixed;
    format!("{red:02X}{green:02X}{blue:02X}")
}

/// The number that most headings of a level have, if they were typed.
fn usual_number(sample: &[Heading], level: u8) -> Option<Typed> {
    let all = sample.iter().filter(|heading| heading.level == level);
    let numbers: Vec<Option<&Typed>> = all.map(|heading| heading.typed.as_ref()).collect();
    let mut best: Option<(&Typed, usize)> = None;
    for typed in numbers.iter().flatten() {
        let alike = |other: &&Typed| other.form == typed.form && other.after == typed.after;
        let count = numbers
            .iter()
            .flatten()
            .filter(|other| alike(other))
            .count();
        if best.is_none_or(|(_, most)| count > most) {
            best = Some((typed, count));
        }
    }
    let (typed, count) = best?;
    (count * 2 >= numbers.len()).then(|| typed.clone())
}

fn properties_of_style(dom: &mut Dom, style: Node) -> Node {
    match dom.child(style, "pPr") {
        Some(format) => format,
        None => set(dom, style, "pPr", &[]),
    }
}

/// Makes a paragraph or a style a part of a list. List 0 stands for none.
fn count(dom: &mut Dom, format: Node, list: &str, level: usize) {
    let place = dom.create_named("w:numPr");
    set(dom, place, "ilvl", &[("w:val", &level.to_string())]);
    set(dom, place, "numId", &[("w:val", list)]);
    put(dom, format, place);
}

/// Moves a paragraph further in, with all of its lines.
fn indent(dom: &mut Dom, format: Node, more: i32) {
    let old = dom.child(format, "ind").and_then(|place| {
        let left = dom.attr(place, "left").or(dom.attr(place, "start"))?;
        left.parse::<i32>().ok()
    });
    let left = (old.unwrap_or(0) + more).to_string();
    set(dom, format, "ind", &[("w:left", &left)]);
}
