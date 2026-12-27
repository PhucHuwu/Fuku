//! Writes what stands on the pages of a Word file as LaTeX, with the commands of `sample.sty`.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
    io::Cursor,
};

use fuku_latex::{File, escape};
use fuku_template::view::page::{
    Block, Flow, Frame, Grid, GridCell, Line, Page, Piece, Text, Thing, Varies,
};
use image::ImageFormat;

use super::fonts::{Fonts, Metric, USUAL};

/// Between text and something that it runs around.
const BESIDE: f32 = 6.0;
/// Where the text goes on behind a tab when nothing is said about it.
const TAB: f32 = 36.0;
/// Of the capitals that stand for small letters, as a part of the size.
const SMALL: f32 = 0.8;
/// Coloured text that fits on one line. In characters.
const LONGEST_MARKED: usize = 60;
/// The faces of a font, in the order in which they are found.
const FACES: [&str; 4] = ["Upright", "Bold", "Italic", "BoldItalic"];

/// A length as Word means it: 72 points are one inch.
pub(super) fn bp(length: f32) -> String {
    let text = format!("{length:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    // A minus and nothing behind it.
    let text = if text == "-0" { "0" } else { text };
    format!("{text}bp")
}

/// Six digits for `#1F3A5F`.
pub(super) fn hex(color: &str) -> &str {
    color.trim_start_matches('#')
}

/// A line such as `0.5pt solid #000000`.
pub(super) struct Rule<'a> {
    pub width: String,
    kind: &'a str,
    pub color: &'a str,
}

pub(super) fn rule(line: Option<&String>) -> Option<Rule<'_>> {
    let mut parts = line?.split(' ');
    let width = parts.next()?.trim_end_matches("pt").parse().ok()?;
    Some(Rule {
        width: bp(width),
        kind: parts.next()?,
        color: hex(parts.next()?),
    })
}

/// How the lines of a paragraph are made: how high they are above and below the foot of the letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Heights {
    pub above: f32,
    pub below: f32,
}

impl Heights {
    pub fn whole(self) -> f32 {
        self.above + self.below
    }
}

/// Writes blocks, and collects the fonts and the pictures that they need.
pub(super) struct Writer<'a> {
    pictures: &'a BTreeMap<String, Vec<u8>>,
    fonts: &'static Fonts,
    /// The command that switches to a font, by its name.
    families: HashMap<String, Known>,
    /// Texts that stand for commands.
    pub raw: HashMap<String, String>,
    /// Defines these commands.
    pub commands: String,
    pub files: Vec<File>,
    /// Files of pictures by the names that the pages use. Nothing for those that LaTeX cannot show.
    known: HashMap<String, Option<String>>,
    /// Names of fonts that this computer does not have.
    pub missing: BTreeSet<String>,
    cells: usize,
}

#[derive(Clone)]
pub(super) struct Known {
    command: String,
    metric: Metric,
    /// Name, file and options, as `\\samplefont` takes them. Nothing for a font that is not here.
    pub source: Option<String>,
}

/// A, B, ... Z, AA and so on: names of commands have no digits.
fn letters(mut number: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + (number % 26) as u8));
        if number < 26 {
            return name;
        }
        number = number / 26 - 1;
    }
}

impl<'a> Writer<'a> {
    pub fn new(pictures: &'a BTreeMap<String, Vec<u8>>) -> Self {
        Self {
            pictures,
            fonts: Fonts::installed(),
            families: HashMap::new(),
            raw: HashMap::new(),
            commands: String::new(),
            files: Vec::new(),
            known: HashMap::new(),
            missing: BTreeSet::new(),
            cells: 0,
        }
    }

    // Fonts

    pub fn family(&mut self, name: Option<&str>) -> Known {
        let name = name.unwrap_or("Times New Roman");
        if let Some(known) = self.families.get(name) {
            return known.clone();
        }
        let known = self.new_family(name);
        self.families.insert(name.into(), known.clone());
        known
    }

    fn new_family(&mut self, name: &str) -> Known {
        let Some(family) = self.fonts.find(name) else {
            self.missing.insert(name.into());
            return Known {
                command: "\\rmfamily".into(),
                metric: USUAL,
                source: None,
            };
        };
        let number = self.families.len();
        let command = format!("\\sample{}", letters(number));
        let mut options = Vec::new();
        let mut first = String::new();
        for (kind, face) in FACES.into_iter().zip(&family.faces) {
            let Some((face, data)) = face
                .as_ref()
                .and_then(|face| Some((face, std::fs::read(&face.file).ok()?)))
            else {
                continue;
            };
            let end = face.file.extension().and_then(|end| end.to_str());
            let end = end.unwrap_or("ttf").to_ascii_lowercase();
            let file = self.file("font", &end, data);
            if matches!(&end[..], "ttc" | "otc") {
                options.push(format!("{kind}Features={{FontIndex={}}}", face.index));
            }
            if first.is_empty() {
                first = file;
            } else {
                options.push(format!("{kind}Font={file}"));
            }
        }
        // Letters that the font does not have are made from the regular ones.
        if family.faces[1].is_none() {
            options.push("AutoFakeBold=2".into());
        }
        if family.faces[2].is_none() {
            options.push("AutoFakeSlant=0.2".into());
        }
        let source = format!("{{{}}}{{{first}}}{{{}}}", escape(name), options.join(","));
        let _ = writeln!(self.commands, "\\samplefont{command}{source}%");
        Known {
            command,
            metric: family.metric(),
            source: Some(source),
        }
    }

    pub fn file(&mut self, kind: &str, end: &str, data: Vec<u8>) -> String {
        if let Some(same) = self.files.iter().find(|file| file.data == data) {
            return same.name.clone();
        }
        let name = format!("sample-{kind}-{}.{end}", self.files.len() + 1);
        self.files.push(File {
            name: name.clone(),
            data,
        });
        name
    }

    /// Switches to the font, the size and so on of a text.
    pub fn ink(&mut self, text: &Text) -> String {
        self.spaced(text, text.size)
    }

    /// The same for several lines, which are so far apart.
    pub fn spaced(&mut self, text: &Text, height: f32) -> String {
        let (size, height) = (bp(text.size), bp(height));
        let Known { command, .. } = self.family(text.font.as_deref());
        let mut ink = format!("\\normalfont{command}\\fontsize{{{size}}}{{{height}}}\\selectfont");
        if text.bold {
            ink.push_str("\\bfseries");
        }
        if text.italic {
            ink.push_str("\\itshape");
        }
        if let Some(color) = &text.color {
            let _ = write!(ink, "\\color[HTML]{{{}}}", hex(color));
        }
        ink
    }

    // Text

    fn text(&mut self, text: &Text) -> String {
        let varying = |command: &str| format!("{command}{{}}");
        let written = match &text.varies {
            Some(Varies::Page) => varying("\\thepage"),
            Some(Varies::Pages) => varying("\\samplepages"),
            Some(Varies::Heading(level)) => format!("\\sampleheading{{{level}}}"),
            Some(Varies::PageOf(name)) => format!("\\pageref{{{name}}}"),
            None if self.raw.contains_key(&text.text) => {
                let raw = &self.raw[&text.text];
                let words = match (text.caps, text.small_caps) {
                    (true, _) => format!("\\MakeUppercase{{{raw}}}"),
                    (_, true) => format!("\\samplesmall{{{}}}{{{raw}}}", bp(text.size * SMALL)),
                    _ => raw.clone(),
                };
                lined(text, words)
            }
            None => {
                let words = if text.caps {
                    text.text.to_uppercase()
                } else {
                    text.text.clone()
                };
                let small = text.small_caps && !text.caps;
                let letters = |line: &str| match small {
                    true => small_caps(line, text.size),
                    false => words_of(line),
                };
                // A line below the words ends with each of their lines.
                let lines = words.split('\n').map(|line| lined(text, letters(line)));
                lines.collect::<Vec<_>>().join("\\samplebreak{}")
            }
        };
        let written = match &text.back {
            Some(back)
                if text.text.chars().count() < LONGEST_MARKED && !text.text.contains('\n') =>
            {
                format!(
                    "\\begingroup\\fboxsep0pt\\colorbox[HTML]{{{}}}{{\\strut {written}}}\\endgroup{{}}",
                    hex(back)
                )
            }
            _ => written,
        };
        format!("{{{}{{}}{written}}}", self.ink(text))
    }

    /// How high the lines of a paragraph are.
    pub fn heights(&mut self, line: &Line) -> Heights {
        let mut letters: Vec<(Option<String>, f32)> = Vec::new();
        let mut picture = 0.0_f32;
        for piece in &line.pieces {
            match piece {
                Piece::Text(text) => letters.push((text.font.clone(), text.size)),
                Piece::Thing(thing) if thing.flow == Flow::Inline => {
                    picture = picture.max(thing.height);
                }
                _ => {}
            }
        }
        if letters.is_empty() {
            letters.push((line.font.clone(), line.size));
        }
        let (mut above, mut below) = (0.0_f32, 0.0_f32);
        for (font, size) in letters {
            let Known { metric, .. } = self.family(font.as_deref());
            above = above.max(metric.up * size);
            below = below.max(metric.down * size);
        }
        let natural = above + below;
        let whole = match (line.fixed, line.least) {
            (true, true) => natural.max(line.leading),
            (true, false) => line.leading,
            (false, _) => natural * line.leading,
        };
        let above = whole - below;
        // Lines of a fixed height cut a picture off, and nobody wants to see that.
        Heights {
            above: above.max(picture),
            below,
        }
    }

    /// What stands in a line, with its number or sign.
    fn pieces(&mut self, line: &Line) -> String {
        let label = line.label.as_ref().map(|label| Piece::Text(label.clone()));
        let end = line.counted.as_ref().map_or("tab", |counted| counted.end);
        let behind = match (&label, end) {
            (None, _) | (_, "nothing") => None,
            (_, "space") => Some(Piece::Text(Text {
                text: " ".into(),
                ..line.label.clone().unwrap_or_default()
            })),
            _ => Some(Piece::Tab {
                stop: None,
                align: "left",
                leader: false,
            }),
        };
        let pieces: Vec<Piece> = label
            .into_iter()
            .chain(behind)
            .chain(line.pieces.iter().cloned())
            .collect();
        let tab = |piece: &Piece| matches!(piece, Piece::Tab { .. });
        if !pieces.iter().any(tab) {
            return pieces.iter().map(|piece| self.piece(piece)).collect();
        }
        if matches!(line.align, "center" | "right") {
            // A tab in the middle of such a line only moves the text a little.
            let mut written = String::new();
            for piece in &pieces {
                written.push_str(&self.piece(piece));
                if tab(piece) {
                    let _ = write!(written, "\\hskip{}{{}}", bp(TAB / 2.0));
                }
            }
            return written;
        }
        let mut stops: Vec<(f32, &str, bool)> = line.stops.clone();
        if line.first < 0.0 {
            stops.push((line.left, "left", false));
        }
        stops.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut written = String::from("\\samplestops{");
        for (at, align, leader) in stops {
            let how = align.chars().next().unwrap_or('l');
            let _ = write!(written, "{{{}}}{{{how}}}{{{}}}", bp(at), u8::from(leader));
        }
        written.push_str("}\\samplestart{");
        let last = pieces.iter().rposition(tab);
        for (index, piece) in pieces.iter().enumerate() {
            let Piece::Tab { align, leader, .. } = piece else {
                written.push_str(&self.piece(piece));
                continue;
            };
            // Newer headers name the middle or the end of the line.
            let named = line.stops.is_empty() && *align != "left";
            let command = match *align {
                "center" if named => {
                    format!("\\sampletabto{{.5\\hsize}}{{c}}{{{}}}", u8::from(*leader))
                }
                "right" if named => {
                    format!("\\sampletabto{{\\hsize}}{{r}}{{{}}}", u8::from(*leader))
                }
                _ if Some(index) == last => "\\sampletablast".into(),
                _ => "\\sampletab".into(),
            };
            let _ = write!(written, "}}{command}{{");
        }
        written.push('}');
        written
    }

    fn piece(&mut self, piece: &Piece) -> String {
        match piece {
            Piece::Text(text) => self.text(text),
            Piece::Thing(thing) if thing.flow == Flow::Inline => {
                let height = bp(thing.height);
                format!("\\raise{height}\\hbox{{{}}}{{}}", self.thing(thing))
            }
            Piece::Thing(_) | Piece::Tab { .. } => String::new(),
        }
    }

    // Paragraphs

    pub fn blocks(&mut self, blocks: &[Block], room: f32) -> String {
        let blocks = blocks.iter().map(|block| match block {
            Block::Line(line) => self.line(line, room),
            Block::Table(grid) => self.grid(grid, room),
        });
        blocks.collect()
    }

    pub fn line(&mut self, line: &Line, room: f32) -> String {
        let mut written = String::new();
        if line.before > 0.0 {
            let _ = writeln!(written, "\\samplespace{{{}}}%", bp(line.before));
        }
        let (mut left, mut right) = (line.left, line.right);
        let mut below = String::new();
        for piece in &line.pieces {
            let Piece::Thing(thing) = piece else { continue };
            let (x, y) = (bp(thing.x), bp(thing.y));
            match thing.flow {
                Flow::Inline => {}
                Flow::Block => {
                    let _ = writeln!(below, "\\sampleblock{{{x}}}{{{}}}%", self.thing(thing));
                }
                flow => {
                    let _ = writeln!(
                        written,
                        "\\samplebeside{{{x}}}{{{y}}}{{{}}}%",
                        self.thing(thing)
                    );
                    let end = thing.x + thing.width + BESIDE;
                    match flow {
                        Flow::Left => left = left.max(end),
                        Flow::Right => right = right.max(room - thing.x + BESIDE),
                        _ => {}
                    }
                }
            }
        }
        let heights = self.heights(line);
        let align = match line.align {
            "center" => 'c',
            "right" => 'r',
            "justify" => 'j',
            _ => 'l',
        };
        let mut lines = String::new();
        let edge = |line: Option<&String>| {
            let Rule { width, kind, color } = rule(line)?;
            let (left, right) = (bp(left), bp(right));
            Some(format!(
                "\\sampleedge{{{left}}}{{{right}}}{{{width}}}{{{color}}}{{{kind}}}%\n"
            ))
        };
        lines.extend(edge(line.rules[0].as_ref()));
        let _ = writeln!(
            lines,
            "\\sampleline{{{align}}}{{{}}}{{{}}}{{{}}}{{{}}}{{{}}}{{{}}}%",
            bp(left),
            bp(right),
            bp(line.first),
            bp(heights.above),
            bp(heights.below),
            self.pieces(line)
        );
        lines.extend(edge(line.rules[2].as_ref()));
        match &line.fill {
            Some(fill) => {
                let _ = writeln!(written, "\\sampleshade{{{}}}{{{lines}}}%", hex(fill));
            }
            None => written.push_str(&lines),
        }
        written.push_str(&below);
        if line.after > 0.0 {
            let _ = writeln!(written, "\\samplespace{{{}}}%", bp(line.after));
        }
        written
    }

    // Pictures and boxes

    /// Something that hangs down from where it is put.
    fn thing(&mut self, thing: &Thing) -> String {
        let (width, height) = (bp(thing.width), bp(thing.height));
        let picture = thing.picture.as_ref();
        let picture = picture.and_then(|name| self.picture(name));
        let picture = picture.map(|file| {
            format!("\\vtop{{\\kern0pt\\hbox{{\\samplepicture{{{file}}}{{{width}}}{{{height}}}}}}}")
        });
        let plain = thing.fill.is_none() && thing.line.is_none();
        if plain && thing.blocks.is_empty() && thing.inside.is_empty() {
            let empty =
                || format!("\\vtop to{height}{{\\hsize{width}\\kern0pt\\hbox to{width}{{}}\\vss}}");
            return picture.unwrap_or_else(empty);
        }
        let mut content = String::new();
        if let Some(picture) = picture {
            let _ = writeln!(content, "\\samplebeside{{0pt}}{{0pt}}{{{picture}}}%");
        }
        for part in &thing.inside {
            let (x, y) = (bp(part.x), bp(part.y));
            let _ = writeln!(
                content,
                "\\samplebeside{{{x}}}{{{y}}}{{{}}}%",
                self.thing(part)
            );
        }
        if !thing.blocks.is_empty() {
            let [above, right, _, left] = thing.inset;
            let room = (thing.width - left - right).max(1.0);
            let _ = writeln!(
                content,
                "\\samplebeside{{{}}}{{{}}}{{\\vtop{{\\hsize{}\\linewidth\\hsize\\kern0pt\n{}}}}}%",
                bp(left),
                bp(above),
                bp(room),
                self.blocks(&thing.blocks, room)
            );
        }
        let line = thing.line.as_deref().filter(|line| line.starts_with('#'));
        format!(
            "\\sampleframe{{{width}}}{{{height}}}{{{}}}{{{}}}{{{content}}}",
            thing.flat().unwrap_or_default(),
            line.map(hex).unwrap_or_default()
        )
    }

    /// The file of a picture, in a format that LaTeX knows.
    fn picture(&mut self, name: &str) -> Option<String> {
        if let Some(known) = self.known.get(name) {
            return known.clone();
        }
        let end = name
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let data = self.pictures.get(name)?;
        let file = match &end[..] {
            "png" => Some(("png", data.clone())),
            "jpg" | "jpeg" => Some(("jpg", data.clone())),
            _ => image::load_from_memory(data).ok().and_then(|picture| {
                let mut png = Cursor::new(Vec::new());
                picture.write_to(&mut png, ImageFormat::Png).ok()?;
                Some(("png", png.into_inner()))
            }),
        };
        let file = file.map(|(end, data)| self.file("picture", end, data));
        self.known.insert(name.into(), file.clone());
        file
    }

    // Tables

    pub fn grid(&mut self, grid: &Grid, room: f32) -> String {
        let places = Places::of(grid, room);
        let mut written = String::from("\\begingroup\n");
        let first = self.cells + 1;
        for place in &places.cells {
            self.cells += 1;
            let number = self.cells;
            let [left, right] = place.cell.padding;
            let room = (place.width - left - right).max(1.0);
            // Tables in cells have cells of their own.
            let blocks = self.blocks(&place.cell.blocks, room);
            let _ = writeln!(
                written,
                "\\samplecell{{{number}}}{{{}}}{{%\n{blocks}}}%",
                bp(room)
            );
        }
        let numbered = || places.cells.iter().enumerate();
        let rows = grid.rows.len();
        for (index, row) in grid.rows.iter().enumerate() {
            let own = numbered().filter(|(_, place)| place.row == index && place.last() == index);
            let own: Vec<String> = own.map(|(at, _)| (first + at).to_string()).collect();
            let _ = writeln!(
                written,
                "\\sampleheight{{{}}}{{{}}}{{{}}}%",
                index + 1,
                bp(row.height),
                own.join(",")
            );
        }
        for (at, place) in numbered().filter(|(_, place)| place.cell.rows > 1) {
            let (from, to) = (place.row + 1, place.last().min(rows - 1) + 1);
            let _ = writeln!(written, "\\samplespan{{{}}}{{{from}}}{{{to}}}%", first + at);
        }
        for index in 0..rows {
            let drawn = places.row(index, first, rows);
            let _ = writeln!(
                written,
                "\\samplerow{{{}}}{{{}}}{{%\n{drawn}}}%",
                index + 1,
                bp(places.left)
            );
            let held = places
                .cells
                .iter()
                .any(|place| place.row <= index && place.last() > index);
            written.push_str(if held { "\\nobreak\n" } else { "\\penalty0\n" });
        }
        written.push_str("\\endgroup\n");
        written
    }

    // Pages

    /// Header, footer and everything with a place of its own, as the arguments of `\samplestyle`. `front` are things
    /// that lie on this page only.
    pub fn around(&mut self, page: &Page, things: &[Thing]) -> String {
        let room = page.width - page.margins[1] - page.margins[3];
        let mut over = String::new();
        if let Some(frame) = &page.frame {
            over.push_str(&border(frame, page));
        }
        for thing in things {
            let (x, y) = (bp(thing.x), bp(thing.y));
            let _ = writeln!(over, "\\sampleover{{{x}}}{{{y}}}{{{}}}%", self.thing(thing));
        }
        let header = self.blocks(&page.header, room);
        let footer = self.blocks(&page.footer, room);
        format!("{{%\n{header}}}{{%\n{footer}}}{{%\n{over}}}")
    }
}

/// The four lines around a page.
fn border(frame: &Frame, page: &Page) -> String {
    let [top, right, bottom, left] = frame.sides;
    let (width, height) = (page.width - left - right, page.height - top - bottom);
    let mut written = String::new();
    let places = [
        (left, top, width, true),
        (page.width - right, top, height, false),
        (left, page.height - bottom, width, true),
        (left, top, height, false),
    ];
    for ((x, y, length, across), line) in places.into_iter().zip(&frame.lines) {
        let Some(Rule { width, color, .. }) = rule(line.as_ref()) else {
            continue;
        };
        let (wide, high) = if across {
            (bp(length), width)
        } else {
            (width, bp(length))
        };
        let _ = writeln!(
            written,
            "\\samplerule{{{}}}{{{}}}{{{wide}}}{{{high}}}{{{color}}}%",
            bp(x),
            bp(y)
        );
    }
    written
}

/// Words with the lines that go below or through them.
fn lined(text: &Text, words: String) -> String {
    if words.is_empty() {
        return words;
    }
    let words = if text.underline {
        format!("\\uline{{{words}}}")
    } else {
        words
    };
    if text.strike {
        format!("\\sout{{{words}}}")
    } else {
        words
    }
}

/// Most fonts have no letters for this.
fn small_caps(text: &str, size: f32) -> String {
    let small = bp(size * SMALL);
    let mut written = String::new();
    let mut part = String::new();
    let mut end = |part: &mut String, lower: bool| {
        let words = words_of(&part.to_uppercase());
        part.clear();
        if lower {
            let _ = write!(
                written,
                "{{\\fontsize{{{small}}}{{{small}}}\\selectfont {words}}}"
            );
        } else {
            written.push_str(&words);
        }
    };
    let mut was = false;
    for char in text.chars() {
        let lower = char.is_lowercase();
        if lower != was && !part.is_empty() {
            end(&mut part, was);
        }
        was = lower;
        part.push(char);
    }
    end(&mut part, was);
    written
}

/// Text that looks as it is written, with all of its spaces.
pub(super) fn words_of(text: &str) -> String {
    let mut written = String::new();
    let mut space = true;
    for char in text.chars() {
        match char {
            ' ' if space => written.push_str("\\ "),
            '\u{a0}' => written.push('~'),
            char => match sign(char) {
                Some(sign) => written.push_str(sign),
                None => written.push_str(&escape(char.encode_utf8(&mut [0; 4]))),
            },
        }
        space = char == ' ';
    }
    written
}

/// Signs that the letters of a document often do not have.
pub(super) fn sign(char: char) -> Option<&'static str> {
    Some(match char {
        '▪' | '■' | '▬' | '\u{25fc}' | '\u{25fe}' => "\\samplesquare{}",
        '□' | '☐' | '\u{25ab}' => "\\ding{113}",
        '☑' | '✓' | '✔' | '√' => "\\ding{51}",
        '✗' | '✘' | '☒' => "\\ding{55}",
        '●' | '⚫' => "\\ding{108}",
        '○' | '◦' => "\\ensuremath{\\circ}",
        '➢' | '➤' | '►' | '▶' | '‣' => "\\ding{226}",
        '❖' => "\\ding{118}",
        '◆' | '♦' => "\\ding{117}",
        '➔' | '→' | '➝' => "\\ding{222}",
        '★' => "\\ding{72}",
        '☆' => "\\ding{73}",
        '☎' => "\\ding{37}",
        '✉' => "\\ding{41}",
        // What is left of fonts with signs only.
        '\u{e000}'..='\u{f8ff}' => "\\textbullet{}",
        _ => return None,
    })
}

/// How LaTeX writes the number of a level, such as `\Roman{section}`.
pub(super) fn counter(level: usize, format: &str) -> String {
    const COUNTERS: [&str; 5] = [
        "section",
        "subsection",
        "subsubsection",
        "paragraph",
        "subparagraph",
    ];
    let counter = COUNTERS[level.min(COUNTERS.len() - 1)];
    let command = match format {
        "upperRoman" => "\\Roman",
        "lowerRoman" => "\\roman",
        "upperLetter" => "\\Alph",
        "lowerLetter" => "\\alph",
        "decimalZero" => "\\sampletwodigits",
        _ => "\\arabic",
    };
    format!("{command}{{{counter}}}")
}

/// Where the cells of a table are.
struct Places<'a> {
    left: f32,
    cells: Vec<Place<'a>>,
}

struct Place<'a> {
    row: usize,
    x: f32,
    width: f32,
    cell: &'a GridCell,
}

impl Place<'_> {
    fn last(&self) -> usize {
        self.row + self.cell.rows.max(1) - 1
    }
}

impl<'a> Places<'a> {
    fn of(grid: &'a Grid, room: f32) -> Self {
        let columns = grid.rows.iter();
        let columns = columns.map(|row| row.cells.iter().map(|cell| cell.columns).sum::<usize>());
        let columns = columns.max().unwrap_or(0).max(grid.widths.len()).max(1);
        let mut widths = grid.widths.clone();
        if widths.iter().sum::<f32>() <= 0.0 {
            widths = vec![room / columns as f32; columns];
        }
        widths.resize(columns, 0.0);
        let whole: f32 = widths.iter().sum();
        let left = match grid.align {
            "center" => (room - whole) / 2.0,
            "right" => room - whole,
            _ => grid.indent,
        };
        // How many rows every column is still taken by a cell above.
        let mut taken = vec![0_usize; columns];
        let mut cells = Vec::new();
        for (row, line) in grid.rows.iter().enumerate() {
            let mut column = 0;
            for cell in &line.cells {
                while column < columns && taken[column] > 0 {
                    column += 1;
                }
                let from = column.min(columns);
                let to = (from + cell.columns.max(1)).min(columns);
                cells.push(Place {
                    row,
                    x: widths[..from].iter().sum(),
                    width: widths[from..to].iter().sum(),
                    cell,
                });
                taken[from..to].fill(cell.rows.max(1));
                column = to;
            }
            for rows in &mut taken {
                *rows = rows.saturating_sub(1);
            }
        }
        Self { left, cells }
    }

    /// Fills lie below everything else, and lines on top.
    fn row(&self, index: usize, first: usize, rows: usize) -> String {
        let (mut fills, mut content, mut lines) = (String::new(), String::new(), String::new());
        let numbered = self.cells.iter().enumerate();
        for (at, place) in numbered.filter(|(_, place)| place.row == index) {
            let (x, width) = (bp(place.x), bp(place.width));
            let (from, to) = (index + 1, place.last().min(rows - 1) + 1);
            if let Some(fill) = &place.cell.fill {
                let fill = hex(fill);
                let _ = writeln!(
                    fills,
                    "\\samplefill{{{x}}}{{{width}}}{{{from}}}{{{to}}}{{{fill}}}%"
                );
            }
            let align = place.cell.align.chars().next().unwrap_or('t');
            let _ = writeln!(
                content,
                "\\sampleput{{{}}}{{{}}}{{{from}}}{{{to}}}{{{align}}}%",
                first + at,
                bp(place.x + place.cell.padding[0])
            );
            let [top, right, bottom, left] = &place.cell.lines;
            // The fill of this row covers half of the line that the one above has drawn.
            let above = self.cells.iter().find(|above| {
                let beside = above.x < place.x + place.width && place.x < above.x + above.width;
                index > 0 && above.last() == index - 1 && beside
            });
            let top = top
                .as_ref()
                .or(above.and_then(|above| above.cell.lines[2].as_ref()));
            for (line, side) in [(top, 't'), (bottom.as_ref(), 'b')] {
                if let Some(Rule {
                    width: thick,
                    kind,
                    color,
                }) = rule(line)
                {
                    let _ = writeln!(
                        lines,
                        "\\samplelevel{{{x}}}{{{width}}}{{{from}}}{{{to}}}{{{side}}}{{{thick}}}{{{color}}}{{{kind}}}%"
                    );
                }
            }
            for (line, x) in [(left, place.x), (right, place.x + place.width)] {
                if let Some(Rule {
                    width: thick,
                    kind,
                    color,
                }) = rule(line.as_ref())
                {
                    let x = bp(x);
                    let _ = writeln!(
                        lines,
                        "\\sampleupright{{{x}}}{{{from}}}{{{to}}}{{{thick}}}{{{color}}}{{{kind}}}%"
                    );
                }
            }
        }
        fills + &content + &lines
    }
}
