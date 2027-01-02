//! Lays out slides: what stands where, and how large the letters can be. The preview and the PowerPoint file
//! follow the same plan, so that the user sees what will be shown.

use std::{collections::BTreeMap, ops::Range};

use fuku_diagram::{Diagram, Font};
use fuku_template::stage::{Board, Mark, Paint, Scene, Stage};
use pulldown_cmark::{Event, Parser, Tag};
use serde::Serialize;

use crate::{
    Citation, Files, Look,
    columns::{Column, share},
    documents::CITATION,
    files::whereabouts,
    grid::{Grid, Row, is_empty},
    layout::is_caption,
    markdown::{Block, Span, options, parse, plain, without_sources},
    pictures,
};

/// Of a slide, in points. This is 16:9 as in PowerPoint.
pub(crate) const WIDTH: f32 = 960.0;
pub(crate) const HEIGHT: f32 = 540.0;
/// Between two lines, compared with the size of the letters.
const LEADING: f32 = 1.2;
/// Below a paragraph and below an item of a list, compared with the size of the letters.
pub(crate) const AFTER: f32 = 0.5;
pub(crate) const AFTER_ITEM: f32 = 0.35;
/// How far the text of a list stands in, compared with the size of the letters.
pub(crate) const INDENT: f32 = 1.2;
/// Between the edge of a card and its text.
pub(crate) const INSET: f32 = 16.0;
/// The same for a cell of a table, at its sides and above and below.
pub(crate) const CELL: (f32, f32) = (8.0, 5.0);
/// The heading of a card compared with its text, and a number to remember, such as 85%.
pub(crate) const HEADING: f32 = 1.2;
pub(crate) const NUMBER: f32 = 2.4;
/// Captions and code are smaller than the text.
pub(crate) const CAPTION: f32 = 0.75;
pub(crate) const CODE: f32 = 0.8;

const EDGE: f32 = 48.0;
pub(crate) const TITLE: Area = Area {
    left: EDGE,
    top: 28.0,
    width: WIDTH - 2.0 * EDGE,
    height: 72.0,
};
pub(crate) const BODY: Area = Area {
    left: EDGE,
    top: 114.0,
    width: WIDTH - 2.0 * EDGE,
    height: 376.0,
};
pub(crate) const COVER: Area = Area {
    left: 72.0,
    top: 116.0,
    width: 760.0,
    height: 170.0,
};
pub(crate) const BELOW_COVER: Area = Area {
    left: 72.0,
    top: 310.0,
    width: 760.0,
    height: 170.0,
};
const TITLES: [f32; 5] = [32.0, 30.0, 28.0, 26.0, 24.0];
const COVERS: [f32; 5] = [44.0, 40.0, 36.0, 32.0, 28.0];
/// Between columns, and between cards.
const BETWEEN: f32 = 18.0;
/// A slide with more cards than this says too much.
const MOST_CARDS: usize = 8;
const LOWEST_CARD: f32 = 90.0;
/// Of the height that is there, so that cards with few words do not leave half of the slide empty.
const HIGHER: f32 = 0.55;
/// Rows of a table get this much higher when there is room.
const AIRY: f32 = 1.6;
/// The same for the room between paragraphs, and how much of the free room it may take.
const LOOSEST: f32 = 2.6;
const TAKEN: f32 = 0.6;
/// How many points every unit of a drawing gets at most. Its letters have 13 units.
const LARGEST: f32 = 1.5;
/// Nobody can read the words of a drawing below this.
const LEGIBLE: f32 = 0.72;
/// A drawing needs this height at least.
const LOWEST: f32 = 120.0;
/// Of the width, for words that stand next to a drawing.
const WORDS: f32 = 0.36;
/// Points for every pixel of a photo.
const PIXEL: f32 = 0.75;
/// A number to remember has no more letters than this.
const LONGEST_NUMBER: usize = 12;
/// A sentence on its own is shown large.
const SENTENCE: usize = 220;
/// Nobody reads more words than this while somebody speaks.
const MOST_WORDS: usize = 110;

/// Below this, words of a cover cannot be read from the seats.
const SMALLEST_COVER: f32 = 12.0;
/// Between a title and what stands below it, when a layout has no place for that.
const BELOW_TITLE: f32 = 12.0;
/// Fonts whose width is not known can be as wide as this, compared with Times New Roman.
const WIDE: f32 = 1.18;
/// Capitals are wider than other letters.
const CAPITALS: f32 = 1.3;

/// The letters of a slide, in points.
#[derive(Clone, Copy, Debug)]
struct Letters {
    text: f32,
    table: f32,
    card: f32,
}

const fn letters(text: f32, table: f32, card: f32) -> Letters {
    Letters { text, table, card }
}

/// From the best to the smallest that people can read from their seats.
const SIZES: [Letters; 6] = [
    letters(24.0, 18.0, 24.0),
    letters(22.0, 18.0, 22.0),
    letters(20.0, 16.0, 20.0),
    letters(18.0, 14.0, 18.0),
    letters(16.0, 12.0, 16.0),
    letters(16.0, 12.0, 14.0),
];
const LARGE: [Letters; 2] = [letters(32.0, 18.0, 24.0), letters(28.0, 18.0, 24.0)];
/// Narrow cards look better with smaller letters. For one card, two cards and so on in a row.
const IN_CARDS: [f32; 4] = [24.0, 24.0, 22.0, 20.0];
/// So that nothing sticks out when there is far too much.
const TOO_SMALL: [Letters; 5] = [
    letters(14.0, 11.0, 12.0),
    letters(12.0, 10.0, 10.0),
    letters(10.0, 8.0, 8.0),
    letters(8.0, 6.0, 6.0),
    letters(6.0, 4.0, 4.0),
];

/// All slides, and what they have in common.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Deck {
    pub slides: Vec<Slide>,
    pub font: String,
    /// Of the cover, of titles and of the heads of tables, as `#1f3a5f`. White letters can be read on it.
    pub color: String,
    /// Of cards.
    pub tint: String,
    /// Stands below every slide, such as the name of the company.
    pub footer: String,
    pub numbers: bool,
    /// Of a slide, in points.
    pub width: f32,
    pub height: f32,
    /// The file of a company that the slides are written into.
    pub stage: Option<Staged>,
}

/// What a file of a company says about slides.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Staged {
    /// Changes with the file and with what the user has chosen for it.
    pub key: String,
    pub boards: BTreeMap<Scene, Places>,
    pub paint: Paint,
}

/// Where the words of a layout stand, and how they look.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Places {
    pub title: Mark,
    pub body: Option<Mark>,
    pub footer: Option<Mark>,
    pub number: Option<Mark>,
}

impl Deck {
    /// `stage` is the file that the slides are written into, if there is one.
    pub(crate) fn of(text: &str, files: &Files, look: &Look, stage: Option<&Staging>) -> Self {
        let look = look.checked();
        let (color, tint) = shades(&look.slide_color);
        let own = Plan::own(&look.slide_font);
        let plan = stage.map_or(own, |staging| Plan::of(&staging.stage));
        let mut deck = Self {
            slides: slides(text, files, &plan),
            color,
            tint,
            font: look.slide_font,
            footer: look.header,
            numbers: look.numbers,
            width: plan.width,
            height: plan.height,
            stage: None,
        };
        if let Some(Staging { key, stage }) = stage {
            let board = &stage.boards[&Scene::Content];
            deck.font = font(board.body.as_ref().unwrap_or(&board.title)).into();
            if deck.footer.is_empty() {
                let mut texts = stage.boards.values().map(|board| &board.footer_text);
                let text = texts.rfind(|text| !text.is_empty());
                deck.footer = text.cloned().unwrap_or_default();
            }
            let places = |board: &Board| Places {
                title: board.title.clone(),
                body: board.body.clone(),
                footer: board.footer.clone(),
                number: board.number.clone(),
            };
            let boards = stage.boards.iter();
            deck.stage = Some(Staged {
                key: key.clone(),
                boards: boards
                    .map(|(scene, board)| (*scene, places(board)))
                    .collect(),
                paint: stage.paint.clone(),
            });
        }
        deck
    }

    /// What the agent should correct.
    pub(crate) fn remarks(&self) -> Vec<String> {
        let slides = self.slides.iter().zip(1..);
        let remarks = slides.flat_map(|(slide, number)| {
            let title = slide.title.as_ref().map(|title| words(&title.blocks));
            let title = title.map_or(String::new(), |title| format!(" \"{title}\""));
            let told = slide.remarks.iter();
            told.map(move |told| format!("Slide {number}{title}: {told}."))
        });
        remarks.collect()
    }
}

/// A file of a company that has been read.
#[derive(Clone, Debug)]
pub struct Staging {
    pub key: String,
    pub stage: Stage,
}

/// Where everything stands on the slides of one kind.
#[derive(Clone, Debug)]
struct Room {
    title: Area,
    body: Area,
    /// The letters of the title, from the largest.
    titles: Vec<f32>,
    /// The same for the words of covers and chapters.
    texts: Vec<f32>,
    /// How much wider the letters of the title are than those of Times New Roman.
    wider: f32,
}

/// The size of the slides and the places on them.
#[derive(Clone, Debug)]
struct Plan {
    width: f32,
    height: f32,
    /// How much wider the letters are than those of Times New Roman.
    wider: f32,
    rooms: BTreeMap<Scene, Room>,
    /// Whether this is the look of Fuku.
    own: bool,
}

/// How much wider the letters of a font are than those of Times New Roman, and a little more: small letters are rounded
/// to whole pixels, and a line that just fits in PowerPoint would take two in the preview.
fn wider(font: &str) -> f32 {
    match font {
        "Times New Roman" | "Cambria" | "Garamond" => 1.04,
        "Calibri" | "Calibri Light" | "Carlito" => 1.07,
        "Arial" | "Helvetica" | "Liberation Sans" | "Segoe UI" | "Tahoma" | "Roboto" => 1.18,
        "Verdana" => 1.37,
        _ => WIDE,
    }
}

fn font(mark: &Mark) -> &str {
    mark.font.as_deref().unwrap_or("Arial")
}

fn area(mark: &Mark) -> Area {
    Area {
        left: mark.left,
        top: mark.top,
        width: mark.width,
        height: mark.height,
    }
}

/// From the letters that a layout has to smaller ones.
fn smaller(size: f32, shares: &[f32], least: f32) -> Vec<f32> {
    let sizes = shares.iter().map(|share| (size * share).round().max(least));
    let mut sizes: Vec<f32> = sizes.collect();
    sizes.dedup();
    sizes
}

impl Plan {
    fn own(font: &str) -> Self {
        let wider = match font {
            "Arial" => 1.13,
            "Calibri" => 1.03,
            _ => 1.0,
        };
        let room = |scene: Scene| {
            let (title, body, titles) = match scene {
                Scene::Cover | Scene::Chapter => (COVER, BELOW_COVER, COVERS),
                Scene::Content | Scene::Open => (TITLE, BODY, TITLES),
            };
            let room = Room {
                title,
                body,
                titles: titles.into(),
                texts: vec![20.0, 18.0, 16.0, 14.0],
                wider,
            };
            (scene, room)
        };
        Self {
            width: WIDTH,
            height: HEIGHT,
            wider,
            rooms: Scene::ALL.map(room).into(),
            own: true,
        }
    }

    fn of(stage: &Stage) -> Self {
        // Nothing stands below the footer, or too close to the edge of a slide.
        let lowest = |board: &Board| {
            let edges = [&board.footer, &board.number].into_iter().flatten();
            let tops = edges.map(|edge| edge.top - 4.0);
            let below = tops.filter(|top| *top > stage.height * 0.7);
            below.fold(stage.height - 24.0, f32::min)
        };
        let content = &stage.boards[&Scene::Content];
        let room = |scene: Scene| {
            let board = &stage.boards[&scene];
            let title = area(&board.title);
            let under = title.top + title.height + BELOW_TITLE;
            let free = Area {
                top: under,
                height: (lowest(board) - under).max(40.0),
                ..title
            };
            let body = match (&board.body, scene) {
                (Some(body), _) => area(body),
                // Both kinds of slides look the same, so the text goes where it stands on the others.
                (None, Scene::Open) => match &content.body {
                    Some(body) if body.top >= title.top + title.height - 1.0 => area(body),
                    Some(body) => Area {
                        left: body.left,
                        width: body.width,
                        ..free
                    },
                    None => free,
                },
                (None, _) => free,
            };
            let Mark { size, caps, .. } = board.title;
            let capitals = if caps { CAPITALS } else { 1.0 };
            let text = board.body.as_ref().map_or(20.0, |body| body.size);
            let room = Room {
                title,
                body,
                titles: smaller(size, &[1.0, 0.92, 0.85, 0.78, 0.7, 0.62], 16.0),
                texts: smaller(text, &[1.0, 0.9, 0.8, 0.7, 0.6], SMALLEST_COVER),
                wider: wider(font(&board.title)) * capitals,
            };
            (scene, room)
        };
        let body = content.body.as_ref().unwrap_or(&content.title);
        Self {
            width: stage.width,
            height: stage.height,
            wider: wider(font(body)),
            rooms: Scene::ALL.map(room).into(),
            own: false,
        }
    }
}

/// Of red, green and blue.
type Color = [u8; 3];
/// Dark blue.
const USUAL: Color = [0x1f, 0x3a, 0x5f];
/// How much white the colour of cards has.
const TINT: f32 = 0.92;
/// Of white letters on a colour, as in the guidelines for the web.
const CONTRAST: f32 = 4.5;

/// The parts of a colour such as `#1f3a5f`.
fn channels(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// A colour that white letters can be read on, and one for large areas with dark letters.
pub(crate) fn shades(color: &str) -> (String, String) {
    let color = readable(channels(color).unwrap_or(USUAL));
    let tint = color.map(|channel| lighter(channel, TINT));
    (hex(color), hex(tint))
}

fn hex([red, green, blue]: Color) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn lighter(channel: u8, share: f32) -> u8 {
    (f32::from(channel) + (255.0 - f32::from(channel)) * share).round() as u8
}

/// The colour, or a darker one when white letters could not be read on it.
fn readable(mut color: Color) -> Color {
    let linear = |channel: u8| {
        let share = f32::from(channel) / 255.0;
        if share <= 0.04045 {
            share / 12.92
        } else {
            ((share + 0.055) / 1.055).powf(2.4)
        }
    };
    let light = |[red, green, blue]: Color| {
        0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    };
    while 1.05 / (light(color) + 0.05) < CONTRAST {
        color = color.map(|channel| (f32::from(channel) * 0.95) as u8);
    }
    color
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SlideKind {
    Cover,
    Chapter,
    #[default]
    Content,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Slide {
    pub kind: SlideKind,
    /// The layout that it has.
    pub scene: Scene,
    pub title: Option<Part>,
    pub parts: Vec<Part>,
    /// What the speaker says.
    pub notes: Vec<Note>,
    /// What makes the slide hard to follow, to be read after "Slide".
    pub remarks: Vec<String>,
    #[serde(skip)]
    pub(crate) said: Vec<Block>,
    /// Files and places in them that the slide relies on.
    #[serde(skip)]
    pub(crate) cited: Vec<String>,
}

/// What the speaker says, in Markdown, and how many lines of the document come before it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Note {
    pub text: String,
    pub start: usize,
}

/// Something on a slide, with its place in points.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Part {
    #[serde(flatten)]
    pub area: Area,
    /// Of the letters, in points.
    pub size: f32,
    /// How much of the usual room is between paragraphs.
    pub loose: f32,
    /// Extra room above the text of a card, in points, so that numbers in a row stand at the same height.
    pub lift: f32,
    pub look: PartLook,
    /// As it stands in the document, in Markdown.
    pub text: String,
    /// How many lines of the document come before the text. Nothing for text that Fuku has written itself.
    pub start: Option<usize>,
    /// Where the drawing itself is, without its caption.
    pub drawing: Area,
    /// Of the columns of a table.
    pub widths: Vec<f32>,
    /// Of the rows of a table.
    pub heights: Vec<f32>,
    #[serde(skip)]
    pub(crate) blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PartLook {
    #[default]
    Text,
    /// Has a background and starts with its heading. What else is in it are parts of their own.
    Card,
    /// A card whose heading is a number to remember.
    Number,
    Table,
    Drawing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    fn inside(self, edge: f32) -> Self {
        Self {
            left: self.left + edge,
            top: self.top + edge,
            width: self.width - 2.0 * edge,
            height: self.height - 2.0 * edge,
        }
    }

    /// What is left below something of some height.
    fn below(self, height: f32) -> Self {
        Self {
            top: self.top + height,
            height: (self.height - height).max(0.0),
            ..self
        }
    }
}

/// What is laid out as one.
#[derive(Clone, Debug)]
struct Piece {
    /// Of the document, counted from 0.
    lines: Range<usize>,
    /// Text that Fuku writes itself, such as the list of the chapters.
    own: Option<String>,
    blocks: Vec<Block>,
    sort: Sort,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Text,
    Table,
    /// Its width and height, and whether it holds words that have to be read.
    Drawing(f32, f32, bool),
}

/// A slide before anything has its place.
#[derive(Default)]
struct Draft {
    /// How deep its heading is.
    level: usize,
    title: Option<Piece>,
    pieces: Vec<Piece>,
    /// Every card starts with its heading.
    cards: Vec<Vec<Piece>>,
    notes: Vec<Piece>,
    cited: Vec<String>,
    remarks: Vec<String>,
}

/// How everything comes out with letters of some size.
#[derive(Default)]
struct Flow {
    parts: Vec<Part>,
    height: f32,
    fits: bool,
    /// How many points a unit of the smallest drawing with words gets.
    scale: f32,
}

fn slides(text: &str, files: &Files, plan: &Plan) -> Vec<Slide> {
    let lines: Vec<&str> = text.lines().collect();
    let mut drafts = drafts(&lines, files);
    fill_contents(&mut drafts);
    let ruler = Ruler {
        lines: &lines,
        plan,
        wider: plan.wider,
    };
    let slides = drafts.iter().zip(1..);
    slides
        .map(|(draft, number)| ruler.slide(draft, number))
        .collect()
}

/// The blocks of a text by the lines they take. Pictures that follow each other are blocks of their own.
fn chunks(lines: &[&str]) -> Vec<Range<usize>> {
    let text = lines.join("\n");
    let line = |at: usize| text[..at].matches('\n').count();
    let mut found = Vec::new();
    let mut depth = 0;
    for (event, range) in Parser::new_ext(&text, options()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    let first = line(range.start);
                    let end = first + text[range].trim_end().matches('\n').count() + 1;
                    let alone = |at: &usize| {
                        let line = lines[*at].trim();
                        tag == Tag::Paragraph && line.starts_with("![") && line.ends_with(')')
                    };
                    let mut start = first;
                    for at in (first..end).filter(alone) {
                        found.extend((start < at).then_some(start..at));
                        found.push(at..at + 1);
                        start = at + 1;
                    }
                    found.extend((start < end).then_some(start..end));
                }
                depth += 1;
            }
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    found
}

fn drafts(lines: &[&str], files: &Files) -> Vec<Draft> {
    let mut drafts: Vec<Draft> = Vec::new();
    for range in chunks(lines) {
        let written = lines[range.clone()].join("\n");
        let mut blocks = parse(&without_sources(&written), files).blocks;
        blocks
            .iter_mut()
            .for_each(|block| say_what_lacks(block, files));
        let piece = |blocks| Piece {
            lines: range.clone(),
            own: None,
            blocks,
            sort: Sort::Text,
        };
        let heading = match &blocks[..] {
            [Block::Heading(level, _)] => *level,
            _ => 0,
        };
        // Text above the first heading.
        if drafts.is_empty() || (1..=2).contains(&heading) {
            drafts.push(Draft {
                level: heading.clamp(1, 2),
                ..Draft::default()
            });
        }
        let Some(draft) = drafts.last_mut() else {
            continue;
        };
        for found in CITATION.captures_iter(&written) {
            let Citation { path, first, last } = Citation::from(&found);
            let place = whereabouts(files.read(&path).ok().as_deref(), first, last);
            let cited = format!("{path}, {place}");
            if !draft.cited.contains(&cited) {
                draft.cited.push(cited);
            }
        }
        match &mut blocks[..] {
            [Block::Heading(1..=2, spans)] => {
                let spans = std::mem::take(spans);
                // Whoever adds a slide may not have a title for it yet.
                if !is_empty(&spans) {
                    draft.title = Some(piece(vec![Block::Paragraph(spans)]));
                }
                continue;
            }
            [Block::Heading(3, _)] => {
                draft.cards.push(vec![piece(blocks)]);
                continue;
            }
            [Block::Quote(inner)] => {
                let inner = std::mem::take(inner);
                draft.notes.push(piece(inner));
                continue;
            }
            [Block::PageBreak] | [] => continue,
            _ => {}
        }
        let pieces = draft.cards.last_mut().unwrap_or(&mut draft.pieces);
        let drawings: Vec<Sort> = blocks
            .iter()
            .filter_map(|block| drawing(block, files))
            .collect();
        if drawings.len() > 1 || blocks.iter().any(hides_drawing) {
            let told = "có hình nằm chung dòng hoặc nằm trong danh sách nên không hiện đủ, hãy để mỗi hình một đoạn riêng";
            draft.remarks.push(told.into());
        }
        let table = matches!(blocks[..], [Block::Table(_)]);
        let caption = matches!(&blocks[..], [block] if is_caption(block));
        let contents = matches!(blocks[..], [Block::Contents]);
        match (drawings.first(), pieces.last_mut()) {
            (Some(&sort), _) => pieces.push(Piece {
                sort,
                ..piece(blocks)
            }),
            (None, Some(last)) if caption && last.is_drawing() => last.add(piece(blocks)),
            (None, Some(last)) if !table && !contents && last.goes_on(&range, lines) => {
                last.add(piece(blocks));
            }
            _ => pieces.push(Piece {
                sort: if table { Sort::Table } else { Sort::Text },
                ..piece(blocks)
            }),
        }
    }
    drafts
}

/// Writes the chapters where the document asks for its contents. Without chapters, these are the slides.
fn fill_contents(drafts: &mut [Draft]) {
    let titles = |level: usize| {
        let titled = drafts.iter().skip(1).filter(|draft| draft.level == level);
        let titles = titled.filter_map(|draft| draft.title.as_ref());
        titles.map(|title| title.blocks.clone()).collect::<Vec<_>>()
    };
    let listed = Some(titles(1)).filter(|titles| !titles.is_empty());
    let own = |draft: &Draft| {
        let mut pieces = draft.pieces.iter().chain(draft.cards.iter().flatten());
        pieces.any(|piece| matches!(piece.blocks[..], [Block::Contents]))
    };
    let mut items = listed.unwrap_or_else(|| titles(2));
    // The slide with the contents does not list itself.
    let itself = drafts.iter().find(|draft| own(draft));
    let itself = itself.and_then(|draft| draft.title.as_ref());
    if let Some(title) = itself {
        items.retain(|item| *item != title.blocks);
    }
    let words = |item: &Vec<Block>| match &item[..] {
        [Block::Paragraph(spans)] => plain(spans),
        _ => String::new(),
    };
    let text: Vec<String> = items
        .iter()
        .zip(1..)
        .map(|(item, number)| format!("{number}. {}", words(item)))
        .collect();
    let list = Block::List {
        start: Some(1),
        items,
    };
    for draft in drafts {
        for piece in draft
            .pieces
            .iter_mut()
            .chain(draft.cards.iter_mut().flatten())
        {
            if matches!(piece.blocks[..], [Block::Contents]) {
                piece.own = Some(text.join("\n"));
                piece.blocks = vec![list.clone()];
            }
        }
    }
}

/// What cannot be drawn stays text, and a picture that is missing leaves its name.
fn say_what_lacks(block: &mut Block, files: &Files) {
    if drawing(block, files).is_some() {
        return;
    }
    let lacking = match block {
        Block::Diagram((_, text)) => Block::Code(std::mem::take(text)),
        Block::Picture { path, .. } => Block::Paragraph(vec![Span {
            text: format!("[Thiếu ảnh {path}]"),
            ..Span::default()
        }]),
        _ => return,
    };
    *block = lacking;
}

/// The size of what is drawn or inserted. Without one, it stays text.
fn drawing(block: &Block, files: &Files) -> Option<Sort> {
    match block {
        Block::Diagram((kind, text)) => {
            let picture = Diagram::parse(kind, text).ok()?.draw();
            Some(Sort::Drawing(picture.width, picture.height, true))
        }
        Block::Picture { path, .. } => {
            let (width, height) = pictures::size(&files.picture(path).ok()?.1)?;
            let (width, height) = (width as f32 * PIXEL, height as f32 * PIXEL);
            Some(Sort::Drawing(width, height, false))
        }
        _ => None,
    }
}

/// Whether there is a drawing inside of something else.
fn hides_drawing(block: &Block) -> bool {
    let drawn = |block: &Block| matches!(block, Block::Diagram(_) | Block::Picture { .. });
    match block {
        Block::List { items, .. } | Block::Steps { items, .. } => items
            .iter()
            .flatten()
            .any(|block| drawn(block) || hides_drawing(block)),
        Block::Quote(blocks) => blocks.iter().any(drawn),
        _ => false,
    }
}

impl Draft {
    /// Whether the slide has one text and nothing else.
    fn is_text(&self) -> bool {
        self.cards.is_empty() && matches!(&self.pieces[..], [piece] if piece.sort == Sort::Text)
    }

    /// How many words people have to read, without those of tables and drawings.
    fn words(&self) -> usize {
        fn count(blocks: &[Block]) -> usize {
            let words = |spans: &[Span]| plain(spans).split_whitespace().count();
            let counts = blocks.iter().map(|block| match block {
                Block::Heading(_, spans) | Block::Paragraph(spans) => words(spans),
                Block::List { items, .. } | Block::Steps { items, .. } => {
                    items.iter().map(|item| count(item)).sum()
                }
                Block::Quote(blocks) => count(blocks),
                _ => 0,
            });
            counts.sum()
        }
        let pieces = self.pieces.iter().chain(self.cards.iter().flatten());
        pieces.map(|piece| count(&piece.blocks)).sum()
    }
}

impl Piece {
    fn is_drawing(&self) -> bool {
        matches!(self.sort, Sort::Drawing(..))
    }

    /// Whether text at some lines belongs to this text, with nothing but empty lines between them.
    fn goes_on(&self, range: &Range<usize>, lines: &[&str]) -> bool {
        let between = &lines[self.lines.end..range.start.max(self.lines.end)];
        self.sort == Sort::Text
            && self.own.is_none()
            && between.iter().all(|line| line.trim().is_empty())
    }

    fn add(&mut self, other: Self) {
        self.lines.end = other.lines.end;
        self.blocks.extend(other.blocks);
    }

    fn caption(&self) -> Option<&[Span]> {
        match self.blocks.last() {
            Some(block @ Block::Paragraph(spans)) if is_caption(block) => Some(spans),
            _ => None,
        }
    }

    fn rows(&self) -> &[Vec<Vec<Span>>] {
        match &self.blocks[..] {
            [Block::Table(rows)] => rows,
            _ => &[],
        }
    }

    /// Whether this is a card with a number to remember, such as "85%" or "13 use case".
    fn is_number(&self) -> bool {
        matches!(&self.blocks[..], [Block::Heading(_, spans), ..] if is_number(&plain(spans)))
    }
}

pub(crate) fn is_number(text: &str) -> bool {
    let text = text.trim();
    let first = text.trim_start_matches([
        '~', '≈', '<', '>', '≤', '≥', '+', '-', '−', '–', ' ', '$', '€',
    ]);
    let counts = first.starts_with(|char: char| char.is_ascii_digit());
    // A number with a dot after it counts the cards, such as "1. Đăng ký".
    let numbered = first
        .trim_start_matches(|char: char| char.is_ascii_digit())
        .starts_with(['.', ')', ':'])
        && text.contains(' ');
    counts && !numbered && text.chars().count() <= LONGEST_NUMBER
}

/// Measures text in the font of the slides, and puts everything in its place.
#[derive(Clone, Copy)]
struct Ruler<'a> {
    lines: &'a [&'a str],
    plan: &'a Plan,
    /// How much wider the letters are than those of Times New Roman.
    wider: f32,
}

impl Ruler<'_> {
    fn width(&self, text: &str, size: f32, bold: bool) -> f32 {
        Font::new(size, bold).width(text) * self.wider
    }

    /// How many lines some words take.
    fn wrapped(&self, spans: &[Span], width: f32, size: f32, bold: bool) -> usize {
        let space = self.width(" ", size, bold);
        let (mut lines, mut used, mut word) = (1, 0.0, 0.0);
        let mut close = |word: &mut f32, lines: &mut usize, ends: bool| {
            if *word > 0.0 {
                let needed = if used > 0.0 { used + space } else { 0.0 } + *word;
                if needed > width && used > 0.0 {
                    *lines += 1;
                    used = 0.0;
                } else {
                    used = needed - *word;
                }
                // Words that are longer than a line are broken.
                *lines += ((*word / width).ceil() as usize).saturating_sub(1);
                used += *word % width.max(1.0);
                *word = 0.0;
            }
            if ends {
                *lines += 1;
                used = 0.0;
            }
        };
        for span in spans {
            for char in span.text.chars() {
                if char.is_whitespace() && char != '\u{a0}' {
                    close(&mut word, &mut lines, char == '\n');
                } else {
                    let letter = char.encode_utf8(&mut [0; 4]).to_string();
                    word += self.width(&letter, size, bold || span.bold);
                }
            }
        }
        close(&mut word, &mut lines, false);
        lines
    }

    fn text(&self, spans: &[Span], width: f32, size: f32, bold: bool) -> f32 {
        self.wrapped(spans, width, size, bold) as f32 * size * LEADING
    }

    /// How high some text gets, with more or less room between the paragraphs.
    fn height(&self, blocks: &[Block], width: f32, size: f32, loose: f32) -> f32 {
        let gaps = blocks.len().saturating_sub(1) as f32 * size * AFTER * loose;
        let heights = blocks
            .iter()
            .map(|block| self.block(block, width, size, loose));
        heights.sum::<f32>() + gaps
    }

    fn block(&self, block: &Block, width: f32, size: f32, loose: f32) -> f32 {
        match block {
            Block::Heading(level, spans) => {
                self.text(spans, width, heading(*level, &plain(spans), size), true)
            }
            Block::Paragraph(spans) => self.text(spans, width, size, false),
            Block::List { items, .. } | Block::Steps { items, .. } => {
                let width = width - size * INDENT;
                let gaps = items.len().saturating_sub(1) as f32 * size * AFTER_ITEM * loose;
                let heights = items
                    .iter()
                    .map(|item| self.height(item, width, size, loose));
                heights.sum::<f32>() + gaps
            }
            Block::Code(text) => {
                let size = size * CODE;
                // Every letter of Consolas is as wide as the others.
                let most = (width / (size * 0.55)).max(1.0) as usize;
                let lines = text
                    .lines()
                    .map(|line| line.chars().count().div_ceil(most).max(1));
                lines.sum::<usize>() as f32 * size * LEADING
            }
            Block::Table(rows) => self.table(rows, width, size).1.iter().sum(),
            Block::Quote(blocks) => self.height(blocks, width, size, loose),
            Block::Diagram(_) | Block::Picture { .. } | Block::Contents | Block::PageBreak => 0.0,
        }
    }

    /// The widths of the columns and the heights of the rows that are drawn.
    fn table(&self, rows: &[Vec<Vec<Span>>], width: f32, size: f32) -> (Vec<f32>, Vec<f32>) {
        let grid = Grid::of(rows);
        let edges = 2.0 * CELL.0;
        let line = |text: &str| f64::from(self.width(text, size, true) + edges);
        let column = |at: usize| {
            let texts: Vec<String> = grid
                .cells()
                .filter_map(|row| row.get(at))
                .map(|cell| plain(cell))
                .collect();
            let words = texts.iter().flat_map(|text| text.split_whitespace());
            let cells: Vec<Vec<f64>> = texts
                .iter()
                .map(|text| text.split('\n').map(line).collect())
                .collect();
            Column {
                width: words.map(line).fold(line("0"), f64::max),
                most: cells.iter().flatten().copied().fold(0.0, f64::max),
                cells,
            }
        };
        let mut columns: Vec<Column> = (0..grid.width.max(1)).map(column).collect();
        let needed: f64 = columns.iter().map(|column| column.width).sum();
        let whole = f64::from(width);
        if needed < whole {
            share(&mut columns, whole - needed, 4.0, f64::from(edges));
        }
        let total: f64 = columns.iter().map(|column| column.width).sum();
        let widths: Vec<f32> = columns
            .iter()
            .map(|column| (column.width / total * whole) as f32)
            .collect();
        let heights = grid.rows.iter().map(|row| {
            let text = |words: &[Span], width: f32| {
                let bold = !matches!(row, Row::Cells(_));
                self.text(words, width - edges, size, bold)
            };
            let height = match row {
                Row::Title(name) => text(name, width),
                Row::Group(level, name) => text(name, width - *level as f32 * size),
                Row::Head(cells) | Row::Cells(cells) => {
                    let cells = cells.iter().zip(&widths);
                    cells
                        .map(|(cell, width)| text(cell, *width))
                        .fold(0.0, f32::max)
                }
            };
            height.max(size * LEADING) + 2.0 * CELL.1
        });
        let heights = heights.collect();
        (widths, heights)
    }

    /// Something in its place, as wide as the area.
    fn part(&self, piece: &Piece, area: Area, size: f32, look: PartLook) -> Part {
        Part {
            area,
            size,
            loose: 1.0,
            look,
            text: piece
                .own
                .clone()
                .unwrap_or_else(|| self.lines[piece.lines.clone()].join("\n")),
            start: piece.own.is_none().then_some(piece.lines.start),
            blocks: piece.blocks.clone(),
            ..Part::default()
        }
    }

    /// Puts things below each other, and shares the height that is left among the drawings. With `spread`,
    /// paragraphs move apart when there is room.
    fn stack(&self, pieces: &[Piece], area: Area, sizes: Letters, spread: bool) -> Flow {
        let Letters { text, table, .. } = sizes;
        let caption = |piece: &Piece| match piece.caption() {
            Some(spans) => self.text(spans, area.width, text * CAPTION, false) + text * AFTER,
            None => 0.0,
        };
        let fixed = |piece: &Piece| match piece.sort {
            Sort::Text => self.height(&piece.blocks, area.width, text, 1.0),
            Sort::Table => self.table(piece.rows(), area.width, table).1.iter().sum(),
            Sort::Drawing(..) => caption(piece),
        };
        let best = |piece: &Piece| match piece.sort {
            Sort::Drawing(width, height, _) => height * LARGEST.min(area.width / width),
            _ => 0.0,
        };
        let sum = |height: &dyn Fn(&Piece) -> f32| pieces.iter().map(height).sum::<f32>();
        let gap = text * 0.8;
        let taken = sum(&fixed) + gap * pieces.len().saturating_sub(1) as f32;
        let room = area.height - taken;
        let part = (room / sum(&best).max(1.0)).clamp(0.05, 1.0);
        // What the drawings leave makes tables easier to read.
        let spare = (room - sum(&best) * part).max(0.0);
        let tables = |piece: &Piece| match piece.sort {
            Sort::Table => fixed(piece),
            _ => 0.0,
        };
        let airy = (1.0 + spare / sum(&tables).max(1.0)).min(AIRY);
        let paragraphs = |piece: &Piece, loose: f32| match piece.sort {
            Sort::Text => self.height(&piece.blocks, area.width, text, loose) - fixed(piece),
            _ => 0.0,
        };
        // What twice the room between paragraphs would take.
        let gaps = sum(&|piece| paragraphs(piece, 2.0));
        let loose = match spread && sum(&tables) == 0.0 && gaps > 0.0 {
            true => (1.0 + spare * TAKEN / gaps).min(LOOSEST),
            false => 1.0,
        };
        let mut flow = Flow {
            fits: room + 0.5 >= sum(&|piece| best(piece).min(LOWEST)),
            scale: f32::MAX,
            ..Flow::default()
        };
        let mut rest = area;
        if pieces.iter().all(Piece::is_drawing) {
            rest = rest.below(((room - sum(&best) * part) / 2.0).max(0.0));
        }
        for piece in pieces {
            let height = fixed(piece)
                + best(piece) * part
                + tables(piece) * (airy - 1.0)
                + paragraphs(piece, loose);
            let place = Area { height, ..rest };
            flow.height += height + if flow.parts.is_empty() { 0.0 } else { gap };
            flow.parts.push(match piece.sort {
                Sort::Text => Part {
                    loose,
                    ..self.part(piece, place, text, PartLook::Text)
                },
                Sort::Table => {
                    let (widths, heights) = self.table(piece.rows(), area.width, table);
                    Part {
                        widths,
                        heights: heights.iter().map(|height| height * airy).collect(),
                        ..self.part(piece, place, table, PartLook::Table)
                    }
                }
                Sort::Drawing(width, height, words) => {
                    let scale = best(piece) * part / height;
                    if words {
                        flow.scale = flow.scale.min(scale);
                    }
                    let drawing = Area {
                        left: place.left + (place.width - width * scale) / 2.0,
                        top: place.top,
                        width: width * scale,
                        height: height * scale,
                    };
                    Part {
                        drawing,
                        ..self.part(piece, place, text * CAPTION, PartLook::Drawing)
                    }
                }
            });
            rest = rest.below(height + gap);
        }
        flow
    }

    /// Words to the left of a drawing.
    fn beside(&self, pieces: &[Piece], area: Area, sizes: Letters) -> Option<Flow> {
        let (drawings, words): (Vec<Piece>, Vec<Piece>) =
            pieces.iter().cloned().partition(Piece::is_drawing);
        let only_text = words.iter().all(|piece| piece.sort == Sort::Text);
        if drawings.len() != 1 || words.is_empty() || !only_text {
            return None;
        }
        let left = Area {
            width: area.width * WORDS,
            ..area
        };
        let step = left.width + 2.0 * BETWEEN;
        let right = Area {
            left: area.left + step,
            width: area.width - step,
            ..area
        };
        let mut flow = self.stack(&words, left, sizes, true);
        let drawn = self.stack(&drawings, right, sizes, true);
        flow.parts.extend(drawn.parts);
        flow.fits &= drawn.fits;
        flow.scale = drawn.scale;
        Some(flow)
    }

    /// Cards next to each other, `count` in a row, all with the same letters.
    fn cards(&self, draft: &Draft, area: Area, sizes: Letters, count: usize) -> Flow {
        let rows: Vec<&[Vec<Piece>]> = draft.cards.chunks(count).collect();
        // The cards of the last row take all of its width.
        let width =
            |row: &[Vec<Piece>]| (area.width - BETWEEN * (row.len() - 1) as f32) / row.len() as f32;
        let inside = |width: f32, height: f32| {
            Area {
                width,
                height,
                ..area
            }
            .inside(INSET)
        };
        let inner = Letters {
            text: sizes.card.min(IN_CARDS[count.min(IN_CARDS.len()) - 1]),
            ..sizes
        };
        // Cards next to each other would look different if their paragraphs moved apart.
        let stack = |card: &[Piece], area| self.stack(card, area, inner, false);
        let needed = |row: &[Vec<Piece>]| {
            let heights = row.iter().map(|card| {
                let drawings = card.iter().filter(|piece| piece.is_drawing()).count();
                // With a height of nothing, drawings are as low as they can be.
                stack(card, inside(width(row), 0.0)).height + LOWEST * drawings as f32
            });
            heights.fold(0.0, f32::max).max(LOWEST_CARD - 2.0 * INSET) + 2.0 * INSET
        };
        // With all the height that they want, drawings are as large as they can be.
        let wanted = |row: &[Vec<Piece>]| {
            let whole = inside(width(row), HEIGHT * 10.0);
            let heights = row.iter().map(|card| stack(card, whole).height);
            heights.fold(0.0, f32::max) + 2.0 * INSET
        };
        let needed: Vec<f32> = rows.iter().map(|row| needed(row)).collect();
        let gaps = BETWEEN * rows.len().saturating_sub(1) as f32;
        let cards = needed.iter().sum::<f32>() + gaps;
        let above = Area {
            height: (area.height - cards - BETWEEN).max(0.0),
            ..area
        };
        let mut flow = self.stack(&draft.pieces, above, sizes, false);
        let mut rest = match draft.pieces.is_empty() {
            true => area,
            false => area.below(flow.height + BETWEEN),
        };
        flow.fits = (draft.pieces.is_empty() || flow.fits) && cards <= rest.height + 0.5;
        let wanted = rows.iter().map(|row| wanted(row)).sum::<f32>() + gaps;
        let most = wanted.max(rest.height * HIGHER).min(rest.height);
        let more = ((most - cards) / rows.len() as f32).max(0.0);
        for (row, needed) in rows.iter().zip(needed) {
            let (width, height) = (width(row), needed + more);
            let is_number = |card: &Vec<Piece>| card.first().is_some_and(Piece::is_number);
            let whole = inside(width, height);
            let lift = match row.iter().all(|card| is_number(card) && card.len() == 1) {
                true => {
                    let heights = row.iter().map(|card| stack(card, whole).height);
                    ((whole.height - heights.fold(0.0, f32::max)) / 2.0).max(0.0)
                }
                false => 0.0,
            };
            for (index, card) in row.iter().enumerate() {
                let place = Area {
                    left: area.left + (width + BETWEEN) * index as f32,
                    width,
                    height,
                    ..rest
                };
                let filled = stack(card, place.inside(INSET));
                flow.fits &= filled.fits;
                flow.scale = flow.scale.min(filled.scale);
                for (index, part) in filled.parts.into_iter().enumerate() {
                    flow.parts.push(if index > 0 {
                        part
                    } else {
                        let look = match is_number(card) {
                            true => PartLook::Number,
                            false => PartLook::Card,
                        };
                        Part {
                            area: place,
                            lift,
                            look,
                            ..part
                        }
                    });
                }
            }
            rest = rest.below(height + BETWEEN);
        }
        flow
    }

    fn body(&self, draft: &Draft, area: Area, sizes: Letters) -> Flow {
        if draft.cards.is_empty() {
            let below = self.stack(&draft.pieces, area, sizes, true);
            return match self.beside(&draft.pieces, area, sizes) {
                Some(beside) if beside.fits && (!below.fits || beside.scale > below.scale) => {
                    beside
                }
                _ => below,
            };
        }
        let ways: &[usize] = match draft.cards.len() {
            4 => &[4, 2],
            5 | 6 => &[3],
            7.. => &[4],
            count => &[[1, 1, 2, 3][count]],
        };
        let mut flows = ways
            .iter()
            .map(|&count| self.cards(draft, area, sizes, count));
        let first = flows.next().unwrap_or_default();
        if first.fits {
            return first;
        }
        flows.find(|flow| flow.fits).unwrap_or(first)
    }

    /// The largest letters that leave room for everything. Says as well whether they had to be too small.
    fn fitted(&self, draft: &Draft, area: Area) -> (Flow, bool) {
        let mut sizes = SIZES.to_vec();
        if let ([piece], []) = (&draft.pieces[..], &draft.cards[..])
            && let [Block::Paragraph(spans)] = &piece.blocks[..]
            && plain(spans).chars().count() <= SENTENCE
        {
            sizes.splice(0..0, LARGE);
        }
        let flows = sizes.iter().map(|&sizes| self.body(draft, area, sizes));
        let flows: Vec<Flow> = flows.filter(|flow| flow.fits).collect();
        // Smaller letters are worth it when they make a drawing legible, but not for a little more.
        let best = flows.iter().map(|flow| flow.scale).fold(0.0, f32::max);
        let enough = LEGIBLE.min(best * 0.95);
        if let Some(flow) = flows.into_iter().find(|flow| flow.scale >= enough) {
            return (flow, false);
        }
        let mut flows = TOO_SMALL
            .iter()
            .map(|&sizes| self.body(draft, area, sizes))
            .peekable();
        while let Some(flow) = flows.next() {
            if flow.fits || flows.peek().is_none() {
                return (flow, true);
            }
        }
        (Flow::default(), true)
    }

    /// How high a title gets, whose letters are bold.
    fn titled(&self, title: &Piece, width: f32, size: f32) -> f32 {
        match &title.blocks[..] {
            [Block::Paragraph(spans)] => self.text(spans, width, size, true),
            _ => 0.0,
        }
    }

    /// The narrowest place in which a title has as many lines, so that none of them has a single word.
    fn balanced(&self, title: &Piece, area: Area, size: f32) -> Area {
        let height = |width: f32| self.titled(title, width, size);
        let (mut low, mut high) = (area.width * 0.4, area.width);
        while high - low > 2.0 {
            let middle = (low + high) / 2.0;
            if height(middle) > height(area.width) + 0.5 {
                low = middle;
            } else {
                high = middle;
            }
        }
        // Letters may be a little wider on another computer.
        let width = (high * 1.03).min(area.width);
        Area { width, ..area }
    }

    /// The largest letters for a title. Says as well whether it is too long.
    fn title(&self, title: &Piece, area: Area, sizes: &[f32], balance: bool) -> (Part, bool) {
        let height = |size: f32| self.titled(title, area.width * 0.98, size);
        // Two lines at the largest size would shout.
        let fits = |size: &&f32| {
            let most = if self.plan.own && **size > 30.0 && area.height < 100.0 {
                **size * LEADING * 1.5
            } else {
                area.height + 0.5
            };
            height(**size) <= most
        };
        let found = sizes.iter().find(fits).copied();
        let smallest = sizes.last().copied().unwrap_or_default() * 0.8;
        let size = found.unwrap_or(smallest);
        let several = height(size) > size * LEADING * 1.5;
        // The titles of other slides all start in the same place.
        let area = match several && balance {
            true => self.balanced(title, area, size),
            false => area,
        };
        (
            self.part(title, area, size, PartLook::Text),
            found.is_none(),
        )
    }

    fn slide(&self, draft: &Draft, number: usize) -> Slide {
        // A heading of the first level with much below it is a slide like the others.
        let few = draft.cards.is_empty()
            && draft.pieces.iter().all(|piece| {
                piece.sort == Sort::Text
                    && piece.blocks.len() <= 4
                    && piece
                        .blocks
                        .iter()
                        .all(|block| matches!(block, Block::Paragraph(_)))
            });
        let kind = match draft.level {
            1 if few && number == 1 && draft.title.is_some() => SlideKind::Cover,
            1 if few && draft.title.is_some() => SlideKind::Chapter,
            _ => SlideKind::Content,
        };
        let content = kind == SlideKind::Content;
        let scene = match kind {
            SlideKind::Cover => Scene::Cover,
            SlideKind::Chapter => Scene::Chapter,
            SlideKind::Content if draft.is_text() => Scene::Content,
            SlideKind::Content => Scene::Open,
        };
        let room = &self.plan.rooms[&scene];
        let body = room.body;
        let title = draft.title.as_ref();
        let titled = title.map(|title| {
            let ruler = Ruler {
                wider: room.wider,
                ..*self
            };
            ruler.title(title, room.title, &room.titles, !content && self.plan.own)
        });
        let (title, long) = titled.map_or((None, false), |(part, long)| (Some(part), long));
        let (flow, small) = if content {
            self.fitted(draft, body)
        } else {
            let same = |size: f32| letters(size, size, size);
            let sizes = room.texts.iter();
            let flows = sizes.map(|&size| self.stack(&draft.pieces, body, same(size), false));
            let mut flows: Vec<Flow> = flows.collect();
            let at = flows.iter().position(|flow| flow.fits);
            let last = flows.len() - 1;
            (std::mem::take(&mut flows[at.unwrap_or(last)]), at.is_none())
        };
        let mut remarks = draft.remarks.clone();
        let mut remark = |when: bool, told: String| {
            if when {
                remarks.push(told);
            }
        };
        remark(draft.title.is_none(), "chưa có tiêu đề".into());
        remark(long, "tiêu đề dài quá hai dòng, hãy rút gọn".into());
        remark(
            content && flow.parts.is_empty(),
            "chỉ có tiêu đề, chưa có nội dung".into(),
        );
        remark(
            small,
            "quá nhiều nội dung nên chữ phải thu quá nhỏ, hãy rút gọn hoặc tách thành hai slide"
                .into(),
        );
        let count = draft.words();
        remark(
            !small && count > MOST_WORDS,
            format!(
                "có {count} từ, người nghe không kịp đọc, hãy giữ ý chính dưới 80 từ và chuyển phần còn lại xuống ghi chú của người nói (dòng bắt đầu bằng >)"
            ),
        );
        remark(
            !small && flow.scale < LEGIBLE,
            "chữ trong hình quá nhỏ để đọc từ xa, hãy để hình riêng một slide, bớt chữ hoặc tách hình"
                .into(),
        );
        remark(
            draft.cards.len() > MOST_CARDS,
            format!(
                "có {} cột, nhiều nhất nên là {MOST_CARDS}, hãy tách thành hai slide",
                draft.cards.len()
            ),
        );
        let notes = draft.notes.iter().map(|piece| {
            let lines = self.lines[piece.lines.clone()].iter();
            let lines = lines.map(|line| {
                let line = line.trim_start();
                let line = line.strip_prefix('>').unwrap_or(line);
                line.strip_prefix(' ').unwrap_or(line)
            });
            Note {
                text: lines.collect::<Vec<_>>().join("\n"),
                start: piece.lines.start,
            }
        });
        Slide {
            kind,
            scene,
            title,
            parts: flow.parts,
            notes: notes.collect(),
            remarks,
            said: draft
                .notes
                .iter()
                .flat_map(|piece| piece.blocks.clone())
                .collect(),
            cited: draft.cited.clone(),
        }
    }
}

/// Letters of a heading inside of a slide. A card starts with one of the third level.
pub(crate) fn heading(level: usize, text: &str, size: f32) -> f32 {
    match level {
        ..=3 if is_number(text) => size * NUMBER,
        ..=3 => size * HEADING,
        _ => size,
    }
}

/// The words of some paragraphs.
pub(crate) fn words(blocks: &[Block]) -> String {
    let words = blocks.iter().map(|block| match block {
        Block::Paragraph(spans) | Block::Heading(_, spans) => plain(spans).replace('\n', " "),
        _ => String::new(),
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const FLOW: &str =
        "```flowchart\nB1: Quét thẻ\nB2: Nhận sách\nBắt đầu -> B1 -> B2 -> Kết thúc\n```";

    fn whole(text: &str) -> Deck {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "Một\nHai\nBa\n").unwrap();
        Deck::of(
            text,
            &Files::open(folder.path()).unwrap(),
            &Look::default(),
            None,
        )
    }

    fn deck(text: &str) -> Vec<Slide> {
        whole(text).slides
    }

    fn looks(slide: &Slide) -> Vec<PartLook> {
        slide.parts.iter().map(|part| part.look).collect()
    }

    #[test]
    fn headings_start_the_cover_chapters_and_slides() {
        let slides = deck(
            "# Báo cáo\n\nCho Ban giám đốc\n\n## Nội dung\n\n[TOC]\n\n# Hiện trạng\n\n## Chờ lâu\n\n- Một ý\n\n# Đề xuất\n\n## Tự mượn\n\nBạn đọc tự quét.\n",
        );
        let kinds: Vec<SlideKind> = slides.iter().map(|slide| slide.kind).collect();
        use SlideKind::{Chapter, Content, Cover};
        assert_eq!(kinds, [Cover, Content, Chapter, Content, Chapter, Content]);
        assert_eq!(slides[0].parts[0].text, "Cho Ban giám đốc");
        assert_eq!(slides[1].parts[0].text, "1. Hiện trạng\n2. Đề xuất");
        assert_eq!(slides[1].parts[0].start, None);
        assert_eq!(slides[3].title.as_ref().unwrap().text, "## Chờ lâu");
        assert!(slides.iter().all(|slide| slide.remarks.is_empty()));
    }

    #[test]
    fn a_heading_without_words_still_starts_a_slide() {
        let slides = deck(
            "# Báo cáo\n\n## Nội dung\n\n[TOC]\n\n##\n\nChưa có tên\n\n## Hai\n\n###\n\nMột\n\n### B\n\nHai\n",
        );
        assert_eq!(slides.len(), 4);
        assert_eq!(slides[1].parts[0].text, "1. Hai");
        assert!(slides[2].title.is_none());
        assert_eq!(slides[2].parts[0].text, "Chưa có tên");
        assert_eq!(slides[2].remarks, ["chưa có tiêu đề"]);
        assert_eq!(looks(&slides[3]), [PartLook::Card, PartLook::Card]);
    }

    #[test]
    fn contents_without_chapters_are_the_other_slides() {
        let slides = deck("# Báo cáo\n\n## Nội dung\n\n[TOC]\n\n## Một\n\nA\n\n## Hai\n\nB\n");
        assert_eq!(slides[1].parts[0].text, "1. Một\n2. Hai");
    }

    #[test]
    fn a_first_heading_with_much_below_it_is_no_cover() {
        let slides = deck(&format!("# Quy trình\n\n{FLOW}\n"));
        assert_eq!(slides[0].kind, SlideKind::Content);
        assert_eq!(looks(&slides[0]), [PartLook::Drawing]);
    }

    #[test]
    fn parts_know_their_lines_in_the_document() {
        let text = "# A\n\n## B\n\nMở đầu [[a.txt:2]]\n\n- Một\n- Hai\n\n| X | Y |\n|---|---|\n| 1 | 2 |\n\n> Lời dẫn [[a.txt:3]]\n> dòng hai\n";
        let slides = deck(text);
        let slide = &slides[1];
        assert_eq!(looks(slide), [PartLook::Text, PartLook::Table]);
        assert_eq!(slide.parts[0].start, Some(4));
        assert_eq!(slide.parts[1].start, Some(9));
        // Sources stay in the text that is shown, and are listed for the notes.
        assert!(slide.parts[0].text.ends_with("[[a.txt:2]]\n\n- Một\n- Hai"));
        assert_eq!(slide.cited, ["a.txt, dòng 2", "a.txt, dòng 3"]);
        assert_eq!(slide.notes[0].text, "Lời dẫn [[a.txt:3]]\ndòng hai");
        assert_eq!(slide.notes[0].start, 13);
        assert_eq!(words(&slide.said), "Lời dẫn dòng hai");
    }

    #[test]
    fn everything_stays_inside_of_the_slide() {
        let list: String = (1..=9)
            .map(|n| format!("- Ý thứ {n} dài vừa phải\n"))
            .collect();
        let table: String = (1..=14)
            .map(|n| format!("| {n} | Nội dung {n} |\n"))
            .collect();
        let cards: String = (1..=6).map(|n| format!("### Nhóm {n}\n{list}\n")).collect();
        let text = format!(
            "## A\n\n{list}\n## B\n\n| STT | Việc |\n|---|---|\n{table}\n## C\n\nMở đầu.\n\n{cards}\n## D\n\n{list}\n{FLOW}\n\n*Hình 1. Quy trình*\n\n## E\n\n{}\n",
            "Rất dài. ".repeat(900)
        );
        for slide in deck(&text) {
            let mut lowest = 0.0_f32;
            for part in &slide.parts {
                let Area {
                    left,
                    top,
                    width,
                    height,
                } = part.area;
                assert!(left >= 0.0 && top >= 0.0 && width > 0.0 && height >= 0.0);
                assert!(left + width <= WIDTH + 0.5, "{:?}", part.area);
                lowest = lowest.max(top + height);
            }
            let title = &slide.title.as_ref().unwrap().text[..];
            assert!(
                title == "## E" || lowest <= BODY.top + BODY.height + 1.0,
                "{title}: {lowest}"
            );
            let mut remarks = slide.remarks.iter();
            let much = remarks.any(|told| told.contains("quá nhiều nội dung"));
            assert_eq!(much, ["## C", "## E"].contains(&title), "{title}");
        }
    }

    #[test]
    fn cards_stand_next_to_each_other_and_show_numbers_large() {
        let slides = deck(
            "## Hiện trạng\n\n### 180\nlượt mượn\n\n### 11 phút\nchờ ở quầy, có hôm hơn nửa giờ vì đông\n\n## Việc\n\n### 1. Ký hợp đồng\nTrong tháng 1\n\n### 2. Đào tạo\nHai buổi\n",
        );
        let [numbers, steps] = &slides[..] else {
            panic!()
        };
        assert_eq!(looks(numbers), [PartLook::Number; 2]);
        assert_eq!(looks(steps), [PartLook::Card; 2]);
        let [left, right] = &numbers.parts[..] else {
            panic!()
        };
        assert_eq!(
            (left.area.top, left.area.height),
            (right.area.top, right.area.height)
        );
        assert!(left.area.left + left.area.width < right.area.left);
        assert_eq!((left.size, left.lift), (right.size, right.lift));
        assert!(left.lift > 0.0);
    }

    #[test]
    fn numbers_to_remember_are_short_and_do_not_count_cards() {
        for text in [
            "85%",
            "13 use case",
            "~2 giờ",
            "3,5 tỷ",
            "12.000",
            "< 3 giây",
        ] {
            assert!(is_number(text), "{text}");
        }
        for text in [
            "1. Ký hợp đồng",
            "2) Đào tạo",
            "Bạn đọc",
            "3 nhóm người dùng chính",
        ] {
            assert!(!is_number(text), "{text}");
        }
    }

    #[test]
    fn words_stand_beside_a_wide_choice_of_drawings_when_that_keeps_them_large() {
        let tall = "```states\nBắt đầu -> Mới: Tạo\nMới -> Đang làm: Nhận\nĐang làm -> Chờ duyệt: Gửi\nChờ duyệt -> Xong: Duyệt\nXong -> Kết thúc\n```";
        let slides = deck(&format!(
            "## A\n\n- Một\n- Hai\n- Ba\n\n{tall}\n\n*Hình 1. Vòng đời*\n"
        ));
        let [words, drawing] = &slides[0].parts[..] else {
            panic!()
        };
        assert_eq!(
            (words.look, drawing.look),
            (PartLook::Text, PartLook::Drawing)
        );
        assert!(words.area.left + words.area.width <= drawing.area.left);
        assert!(drawing.text.ends_with("*Hình 1. Vòng đời*"));
        assert!(
            drawing.drawing.top + drawing.drawing.height <= drawing.area.top + drawing.area.height
        );
    }

    #[test]
    fn short_lists_spread_and_long_ones_get_smaller() {
        let list = |count: usize| "- Một ý vừa phải\n".repeat(count);
        let slides = deck(&format!("## A\n\n{}\n## B\n\n{}", list(3), list(14)));
        let [few, many] = &slides[..] else { panic!() };
        assert_eq!(few.parts[0].size, 24.0);
        assert!(few.parts[0].loose > 1.5);
        assert!(many.parts[0].size < 24.0);
        assert!(many.parts[0].loose < few.parts[0].loose);
    }

    #[test]
    fn the_agent_hears_what_is_hard_to_follow() {
        let crowded = "Câu này chỉ để cho đủ chữ trên một slide mà thôi. ".repeat(12);
        let told = whole(&format!(
            "## Trống\n\n## Nhiều chữ\n\n{crowded}\n\n## Hình trong danh sách\n\n- ![Màn hình](a.png)\n\nKhông có tiêu đề nào ở trên\n"
        ))
        .remarks();
        assert_eq!(
            told[0],
            "Slide 1 \"Trống\": chỉ có tiêu đề, chưa có nội dung."
        );
        assert!(
            told[1].starts_with("Slide 2 \"Nhiều chữ\": có 144 từ"),
            "{told:?}"
        );
        assert!(told[2].contains("nằm trong danh sách"), "{told:?}");
        assert_eq!(told.len(), 3);
        let alone = whole("Chỉ có một đoạn văn\n").remarks();
        assert_eq!(alone, ["Slide 1: chưa có tiêu đề."]);
    }

    #[test]
    fn what_cannot_be_drawn_stays_text() {
        let slides = deck("## A\n\n```states\nkhông phải sơ đồ\n```\n\n![Màn hình](thiếu.png)\n");
        let blocks = &slides[0].parts[0].blocks;
        assert!(matches!(&blocks[0], Block::Code(text) if text.contains("không phải")));
        assert_eq!(words(&blocks[1..]), "[Thiếu ảnh thiếu.png]");
        assert!(slides[0].parts[0].area.height > 40.0);
    }

    #[test]
    fn titles_get_smaller_before_they_get_long() {
        let title = "Mọi lượt mượn trả đều phải qua quầy nên bạn đọc phải chờ rất lâu vào giờ cao điểm trong tuần";
        let slides = deck(&format!("## {title}\n\nA\n\n## {}\n\nB\n", title.repeat(3)));
        assert!(slides[0].title.as_ref().unwrap().size < 32.0);
        assert!(slides[0].remarks.is_empty());
        assert!(slides[1].remarks[0].contains("tiêu đề dài quá hai dòng"));
    }

    #[test]
    fn white_letters_can_be_read_on_every_colour() {
        assert_eq!(hex(readable(USUAL)), "#1f3a5f");
        let light = readable(channels("#ffe08a").unwrap());
        assert!(light.iter().all(|channel| *channel < 160), "{light:?}");
        for wrong in ["", "#fff", "1f3a5f", "#1f3a5g", "#1f3a5fé"] {
            assert_eq!(channels(wrong), None, "{wrong}");
        }
    }
}
