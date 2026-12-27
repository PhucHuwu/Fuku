//! Pages as people see them, whatever program made the file. All lengths are in points.

use serde::Serialize;

use super::shape::emu;
use crate::{
    docx::house::Role,
    ooxml::dom::{Dom, Node},
};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub width: f32,
    pub height: f32,
    /// Top, right, bottom and left.
    pub margins: [f32; 4],
    /// How far the header is from the top, and the footer from the bottom.
    pub edges: [f32; 2],
    /// Behind everything, as the web writes backgrounds.
    pub fill: Option<String>,
    pub frame: Option<Frame>,
    pub header: Vec<Block>,
    pub body: Vec<Block>,
    pub footer: Vec<Block>,
    /// What has its own place on the page.
    pub loose: Vec<Thing>,
    /// What stands around the text when it goes on on more pages. Nothing if that is the same.
    pub next: Option<Around>,
    /// Where the text stands on a page that it does not fill: `top`, `center` or `bottom`.
    pub stands: &'static str,
    /// The number of the page, if the pages are counted anew from here.
    pub starts: Option<usize>,
    /// How Word names the way in which the pages are counted, such as `lowerRoman`.
    pub count: String,
}

/// The same on many pages.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Around {
    pub header: Vec<Block>,
    pub footer: Vec<Block>,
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
    /// What the paragraph is called where the text of the file is read.
    pub id: Option<String>,
    /// The first and the last line of the document that it was made from, as `3-5`. Only in what Fuku writes to be shown.
    pub lines: Option<String>,
    /// Names by which other places of the text find it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<String>,
    pub align: &'static str,
    pub before: f32,
    pub after: f32,
    /// Times the height of the letters, or in points if it is fixed.
    pub leading: f32,
    pub fixed: bool,
    /// Whether higher letters still get more than that.
    pub least: bool,
    pub left: f32,
    pub right: f32,
    /// Further in than the other lines, or further out.
    pub first: f32,
    pub label: Option<Text>,
    pub fill: Option<String>,
    /// Lines around the paragraph as the web writes them: top, right, bottom and left.
    pub rules: [Option<String>; 4],
    /// Whether the paragraph above and the one below stand in the same box.
    pub joined: [bool; 2],
    /// Of the letters, for paragraphs without any.
    pub size: f32,
    pub font: Option<String>,
    pub pieces: Vec<Piece>,
    /// The depth of a heading, from 1.
    pub heading: Option<usize>,
    /// Whether it stands on the same page as what follows, and whether all of it stands on one page.
    pub keep: [bool; 2],
    /// Whether it was the first on its page when the file was written.
    pub turned: bool,
    /// The spaces above and below, before the larger one of two neighbours was taken.
    #[serde(skip)]
    pub spaces: [f32; 2],
    #[serde(skip)]
    pub counted: Option<Counted>,
    /// Places where text goes on behind a tab, how it stands there, and whether dots lead to it.
    #[serde(skip)]
    pub stops: Vec<(f32, &'static str, bool)>,
    /// For the lines of a table of contents or of figures.
    #[serde(skip)]
    pub listed: Option<Listed>,
    #[serde(skip)]
    pub(crate) style: String,
    /// No space between paragraphs with the same style.
    #[serde(skip)]
    pub(crate) close: bool,
}

impl Line {
    /// Its text without the number or the sign before it.
    pub fn words(&self) -> String {
        let text = |piece: &Piece| match piece {
            Piece::Text(text) => text.text.clone(),
            Piece::Tab { .. } => "\t".into(),
            Piece::Thing(_) => String::new(),
        };
        self.pieces.iter().map(text).collect()
    }

    /// The space between this paragraph and one with that look right below it.
    pub fn gap(&self, below: &Self) -> f32 {
        let same = self.style == below.style;
        let after = if same && self.close {
            0.0
        } else {
            self.spaces[1]
        };
        let before = if same && below.close {
            0.0
        } else {
            below.spaces[0]
        };
        // Word takes the larger one of the two spaces.
        after.max(before)
    }

    /// Whether Word draws one box around both.
    fn is_boxed_with(&self, below: &Self) -> bool {
        let boxed = self.fill.is_some() || self.rules.iter().any(Option::is_some);
        boxed
            && self.fill == below.fill
            && self.rules == below.rules
            && (self.left, self.right) == (below.left, below.right)
    }
}

/// A line of a table that Word makes from the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    /// Of the field, such as `TOC \o "1-3"`.
    pub code: String,
    /// From 1.
    pub level: usize,
}

/// How the list of a paragraph counts, whatever its number is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    /// From 0.
    pub level: usize,
    /// Numbers and other signs between them.
    pub parts: Vec<Part>,
    /// What stands behind it: `tab`, `space` or `nothing`.
    pub end: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Sign(String),
    /// The number of a level, from 0, and how Word names the way in which it is written.
    Number(usize, String),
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
    Thing(Box<Thing>),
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
    /// Small letters are written as capitals of their height.
    pub small_caps: bool,
    /// `super` or `sub` for letters that stand higher or lower.
    pub raise: Option<&'static str>,
    /// More space between the letters.
    pub spread: f32,
    /// The number of a note at the end of the page, from 0.
    pub note: Option<usize>,
    pub spot: Option<Spot>,
    pub varies: Option<Varies>,
}

/// What only the finished pages know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Varies {
    Page,
    Pages,
    /// The text of the heading that the page is about, with its level.
    Heading(usize),
    /// The page of the paragraph with that name.
    PageOf(String),
}

/// A text of the front that is different in every document.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    pub id: String,
    pub role: Option<Role>,
    pub missing: bool,
}

/// A picture, a shape, a box with text, or several of them.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thing {
    pub width: f32,
    pub height: f32,
    pub x: f32,
    pub y: f32,
    pub flow: Flow,
    /// Of the blocks on the page, the one that it goes along with. Nothing for what is on every page.
    pub beside: Option<usize>,
    /// Whether the text stands on top of it.
    pub behind: bool,
    /// Clockwise, in degrees.
    pub turn: f32,
    /// From left to right, and from top to bottom.
    pub flip: [bool; 2],
    /// The name of a picture.
    pub picture: Option<String>,
    /// What it shows, in words.
    pub words: Option<String>,
    /// How much of the picture is cut off on each side, as parts of its size: top, right, bottom and left.
    pub crop: [f32; 4],
    /// What cannot be shown here.
    pub unseen: Option<Unseen>,
    /// Words that fill all of the room.
    pub art: Option<WordArt>,
    /// As the web writes backgrounds.
    pub fill: Option<String>,
    pub line: Option<String>,
    /// Of the line.
    pub thick: f32,
    /// Lengths of the strokes and of the gaps between them.
    pub dashes: Vec<f32>,
    /// The outline as the web writes paths. Rectangles have none.
    pub path: Option<String>,
    /// More lines inside of the shape.
    pub inner: Option<String>,
    /// Arrow heads, in the colour of the line.
    pub tips: Option<String>,
    /// Between the edge and the text: top, right, bottom and left.
    pub inset: [f32; 4],
    /// Around the room for text in a shape that is no rectangle, as parts of its size.
    #[serde(skip)]
    pub(crate) round: [f32; 4],
    /// Where the text stands in the box: `top`, `center` or `bottom`.
    pub stands: &'static str,
    /// `up` or `down` for text that stands on its side.
    pub turned: Option<&'static str>,
    /// Whether the lines of its text go on past its sides.
    pub wide: bool,
    pub blocks: Vec<Block>,
    pub inside: Vec<Thing>,
}

impl Thing {
    /// Its fill as six hexadecimal digits, for programs that know nothing else.
    pub fn flat(&self) -> Option<String> {
        let fill = self.fill.as_deref()?;
        if let Some(at) = fill.find('#') {
            return fill.get(at + 1..at + 7).map(Into::into);
        }
        // On white paper.
        let parts = fill.strip_prefix("rgba(")?.trim_end_matches(')').split(',');
        let parts: Vec<f32> = parts.filter_map(|part| part.trim().parse().ok()).collect();
        let [red, green, blue, share] = parts[..] else {
            return None;
        };
        let [red, green, blue] =
            [red, green, blue].map(|part| (part * share + 255.0 * (1.0 - share)).round() as u8);
        Some(format!("{red:02X}{green:02X}{blue:02X}"))
    }

    /// Finds the room for text in a box, from what the file says about its body. Of several bodies, the first one that
    /// says something counts. `usual` is what programs take without that: top, right, bottom and left.
    pub(crate) fn settle(&mut self, dom: &Dom, bodies: &[Node], usual: [f32; 4]) {
        let value = |name: &str| bodies.iter().find_map(|&body| dom.attr(body, name));
        let own = ["tIns", "rIns", "bIns", "lIns"].map(|side| emu(value(side)));
        let size = [self.height, self.width, self.height, self.width];
        self.inset = [0, 1, 2, 3]
            .map(|side| own[side].unwrap_or(usual[side]) + self.round[side] * size[side]);
        self.stands = match value("anchor") {
            Some("ctr") => "center",
            Some("b") => "bottom",
            _ => "top",
        };
        self.turned = match value("vert") {
            Some("vert270") => Some("up"),
            Some("vert" | "eaVert") => Some("down"),
            _ => None,
        };
        self.wide = value("wrap") == Some("none");
    }
}

/// Words that are stretched to the size of a thing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordArt {
    pub text: String,
    /// As the web writes it.
    pub color: String,
    /// Between 0 and 1.
    pub opacity: f32,
}

/// What stands in the place of something that cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unseen {
    /// `chart`, `object` or `picture`.
    pub kind: &'static str,
    pub name: String,
}

impl Unseen {
    pub(crate) fn of(kind: &'static str) -> Self {
        Self {
            kind,
            name: String::new(),
        }
    }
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
    /// What the row is called where the text of the file is read.
    pub id: Option<String>,
    /// See `Line::lines`.
    pub lines: Option<String>,
    pub height: f32,
    /// Whether it stands on every page that the table goes on on.
    pub head: bool,
    /// Whether all of it stands on one page.
    pub whole: bool,
    /// Whether it was the first on its page when the file was written.
    pub turned: bool,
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
    /// Above and below.
    pub room: [f32; 2],
    /// `up` or `down` for text that stands on its side.
    pub turned: Option<&'static str>,
    pub blocks: Vec<Block>,
}

/// Puts a block below others. Spaces and boxes of neighbours become one.
pub fn add(blocks: &mut Vec<Block>, mut block: Block) {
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
        if above.is_boxed_with(line) {
            above.joined[1] = true;
            line.joined[0] = true;
        }
    }
    blocks.push(block);
}

/// Text with the same letters in one piece.
pub fn join(pieces: impl IntoIterator<Item = Piece>) -> Vec<Piece> {
    let mut joined: Vec<Piece> = Vec::new();
    for piece in pieces {
        if let (Some(Piece::Text(last)), Piece::Text(text)) = (joined.last_mut(), &piece) {
            let same = Text {
                text: last.text.clone(),
                ..text.clone()
            };
            if last.spot.is_none() && format!("{same:?}") == format!("{last:?}") {
                last.text.push_str(&text.text);
                continue;
            }
        }
        joined.push(piece);
    }
    joined
}
