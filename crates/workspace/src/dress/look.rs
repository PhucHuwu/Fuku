//! Turns the look of a Word file into one for LaTeX.
//!
//! An invented text goes through the sample just like a document would. What it looks like afterwards is measured here
//! and written with the commands of `sample.sty`.

use std::{
    collections::BTreeSet,
    fmt::{Display, Write as _},
};

use fuku_latex::{Sample, escape};
use fuku_template::{
    house::{Front, Naming, Shape},
    view::page::{Block, Counted, Grid, GridCell, Line, Page, Part, Piece, Text},
};

use super::tex::{Heights, Writer, bp, counter, hex, rule, words_of};

/// The headings of LaTeX, from the top.
pub(super) const LEVELS: [&str; 5] = [
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];
/// The lines of the invented text, see `probe.md`.
const TITLE: &str = "Xtitle";
const HEADS: [&str; 5] = ["Xheada", "Xheadb", "Xheadc", "Xheadd", "Xheade"];
const NEXT_HEAD: &str = "Xheadf";
const TEXT: &str = "Xtextb";
const LAST_TEXT: &str = "Xtextg";
const LATER_PAGE: &str = "Xtexti";
const BULLETS: [[&str; 2]; 3] = [
    ["Xbulleta", "Xbulletb"],
    ["Xbulletc", "Xbulletd"],
    ["Xbullete", "Xbulletf"],
];
const NUMBERS: [[&str; 2]; 3] = [
    ["Xnumbera", "Xnumberb"],
    ["Xnumberc", "Xnumberd"],
    ["Xnumbere", "Xnumberf"],
];
const CAPTION: &str = "Xcaption";
/// Stand for the number and the words of a heading.
const NUMBER: &str = "\u{1}number";
const WORDS: &str = "\u{1}words";
/// Where links to it lead.
const ANCHOR: &str = "\u{1}anchor";
/// Lines of text that a page must have room for below a heading, by its level.
const ROOM: [usize; 5] = [7, 6, 5, 4, 4];
/// How far lists in tables stand further in.
const IN_CELL: f32 = 11.0;

/// What a document says about itself, for the pages before its text.
#[derive(Default)]
pub(super) struct Name<'a> {
    pub title: Option<&'a str>,
    pub author: Option<&'a str>,
    /// Whether the title has to stand above the text, because the sample has no other place for it.
    pub shown: bool,
}

/// The look, and the fonts that this computer does not have.
pub(super) struct Made {
    pub sample: Sample,
    pub missing: BTreeSet<String>,
}

/// `probe` is the invented text in the sample, and `own` is the sample as it is.
pub(super) fn look(probe: &Front, own: &Front, shape: &Shape, name: &Name) -> Option<Made> {
    let probe = Probe::of(&probe.pages, &probe.pictures)?;
    let mut maker = Maker {
        writer: Writer::new(probe.pictures),
        text: probe.line(TEXT)?,
        heights: Heights {
            above: 0.0,
            below: 0.0,
        },
        between: 0.0,
        probe,
        own: &own.pages,
        shape,
        look: String::new(),
    };
    maker.writer.raw.extend([
        (NUMBER.to_string(), "\\samplenumber{}".to_string()),
        (WORDS.to_string(), "#1".to_string()),
        (ANCHOR.to_string(), "\\sampleanchor{}".to_string()),
    ]);
    maker.text()?;
    maker.colors();
    maker.headings()?;
    maker.lists();
    maker.tables();
    maker.captions();
    let front = maker.front(name)?;
    let Writer {
        commands,
        files,
        missing,
        ..
    } = maker.writer;
    let (fonts, pictures) = files
        .into_iter()
        .partition(|file| file.name.starts_with("sample-font"));
    Some(Made {
        sample: Sample {
            look: format!("{commands}{}", maker.look),
            front,
            pictures,
            fonts,
        },
        missing,
    })
}

/// The invented text in the sample.
struct Probe<'a> {
    pages: &'a [Page],
    pictures: &'a std::collections::BTreeMap<String, Vec<u8>>,
    /// Page and block where the text begins. What stands before it belongs to the sample.
    begin: (usize, usize),
}

fn lines(blocks: &[Block]) -> impl Iterator<Item = (usize, &Line)> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| match block {
            Block::Line(line) => Some((index, &**line)),
            Block::Table(_) => None,
        })
}

impl<'a> Probe<'a> {
    fn of(
        pages: &'a [Page],
        pictures: &'a std::collections::BTreeMap<String, Vec<u8>>,
    ) -> Option<Self> {
        let mut probe = Self {
            pages,
            pictures,
            begin: (0, 0),
        };
        let (page, index, _) = probe.find(TITLE).or_else(|| probe.find(HEADS[0]))?;
        probe.begin = (page, index);
        Some(probe)
    }

    fn find(&self, words: &str) -> Option<(usize, usize, &'a Line)> {
        self.pages.iter().enumerate().find_map(|(page, blocks)| {
            let mut lines = lines(&blocks.body).filter(|(_, line)| line.listed.is_none());
            let (index, line) = lines.find(|(_, line)| line.words().trim() == words)?;
            Some((page, index, line))
        })
    }

    fn line(&self, words: &str) -> Option<&'a Line> {
        self.find(words).map(|(.., line)| line)
    }

    fn page(&self, words: &str) -> Option<usize> {
        self.find(words).map(|(page, ..)| page)
    }

    fn caption(&self) -> Option<&'a Line> {
        let all = self.pages.iter().flat_map(|page| lines(&page.body));
        let mut all = all.map(|(_, line)| line);
        all.find(|line| line.words().ends_with(CAPTION))
    }

    fn table(&self) -> Option<&'a Grid> {
        let pages = self.pages[self.begin.0..].iter();
        let blocks = pages.flat_map(|page| &page.body);
        let mut grids = blocks.filter_map(|block| match block {
            Block::Table(grid) => Some(grid),
            Block::Line(_) => None,
        });
        grids.find(|grid| {
            let cells = grid.rows.iter().flat_map(|row| &row.cells);
            let mut lines = cells.flat_map(|cell| lines(&cell.blocks));
            lines.any(|(_, line)| line.words() == "Xname")
        })
    }
}

struct Maker<'a> {
    writer: Writer<'a>,
    probe: Probe<'a>,
    own: &'a [Page],
    shape: &'a Shape,
    /// A paragraph of the text.
    text: &'a Line,
    heights: Heights,
    /// The space between two of them.
    between: f32,
    look: String,
}

/// The letters of a line.
fn letters(line: &Line) -> Text {
    let texts = line.pieces.iter().filter_map(|piece| match piece {
        Piece::Text(text) if !text.text.trim().is_empty() => Some(text.clone()),
        _ => None,
    });
    texts.into_iter().next().unwrap_or_else(|| Text {
        size: line.size,
        font: line.font.clone(),
        ..Text::default()
    })
}

fn how(align: &str) -> char {
    match align {
        "center" => 'c',
        "right" => 'r',
        "justify" => 'j',
        _ => 'l',
    }
}

fn room(page: &Page) -> f32 {
    page.width - page.margins[1] - page.margins[3]
}

impl<'a> Maker<'a> {
    /// `\name{first}{second}...`
    fn command(&mut self, name: &str, parts: &[&dyn Display]) {
        let _ = write!(self.look, "\\{name}");
        for part in parts {
            let _ = write!(self.look, "{{{part}}}");
        }
        self.look.push('\n');
    }

    fn text(&mut self) -> Option<()> {
        let line = self.text;
        let ink = letters(line);
        self.heights = self.writer.heights(line);
        self.between = line.gap(line);
        if let Some(source) = self.writer.family(ink.font.as_deref()).source {
            let _ = writeln!(self.look, "\\samplemain{source}");
        }
        let kind = if line.align == "justify" { 'j' } else { 'l' };
        self.command(
            "sampletext",
            &[
                &bp(ink.size),
                &bp(self.heights.above),
                &bp(self.heights.below),
                &bp(self.between),
                &bp(line.first),
                &bp(line.left),
                &bp(line.right),
                &kind,
            ],
        );
        Some(())
    }

    // Colours

    /// Boxes, links and charts of a document take the tone of the sample.
    fn colors(&mut self) {
        let head = self
            .probe
            .line(HEADS[0])
            .and_then(|line| letters(line).color);
        let table = self.probe.table().and_then(|grid| grid.rows.get(1));
        let fill = table.and_then(|row| row.cells.first()?.fill.clone());
        let tone = head
            .as_deref()
            .and_then(tone)
            .or(fill.as_deref().and_then(tone));
        let (accent, soft) = match tone {
            Some(tone) => (at(tone, 0.24), at(tone, 0.94)),
            None => ("374151".into(), "F0F1F3".into()),
        };
        let dark = head.filter(|head| tone_of(head).is_some_and(|(_, light)| light < 0.55));
        let accent = dark.map_or(accent, |dark| hex(&dark).to_string());
        let _ = writeln!(self.look, "\\definecolor{{accent}}{{HTML}}{{{accent}}}");
        let _ = writeln!(self.look, "\\definecolor{{soft}}{{HTML}}{{{soft}}}");
    }

    // Headings

    fn headings(&mut self) -> Option<()> {
        let first = self.probe.line(HEADS[0])?;
        let top = first.counted.as_ref().map_or(0, |counted| counted.level);
        let used = self.shape.depth.clamp(1, LEVELS.len());
        let chapters = self.probe.page(NEXT_HEAD) != self.probe.page(LAST_TEXT);
        for (index, name) in LEVELS.into_iter().enumerate() {
            let measured = self.probe.line(HEADS[index])?;
            let line = if index < used || self.shape.depth == 0 {
                measured.clone()
            } else {
                self.unseen(index, used, measured)?
            };
            let numbering = line
                .counted
                .as_ref()
                .and_then(|counted| numbering(counted, top));
            let gap = |space: f32| bp(space);
            let (before, after) = (self.text.gap(&line), line.gap(self.text));
            let counted = u8::from(numbering.is_some());
            let lines = ROOM[index] + (line.size / self.text.size) as usize;
            self.command(
                "sampletitle",
                &[
                    &(index + 1),
                    &name,
                    &counted,
                    &gap(before),
                    &gap(after),
                    &lines,
                ],
            );
            if index == 0 && chapters {
                self.look
                    .push_str("\\renewcommand\\sectionbreak{\\clearpage}\n");
            }
            if let Some([before, number, after]) = &numbering {
                self.command("samplenumbering", &[&name, number, before, after]);
            }
            let (with, without) = self.titles(&line);
            self.command("sampletitleink", &[&(index + 1), &with, &without]);
        }
        Some(())
    }

    /// A heading with its number, and the same without one.
    fn titles(&mut self, line: &Line) -> (String, String) {
        let words = Text {
            text: WORDS.into(),
            ..letters(line)
        };
        // Nothing may change its letters.
        let anchor = Text {
            text: ANCHOR.into(),
            caps: false,
            small_caps: false,
            underline: false,
            strike: false,
            ..words.clone()
        };
        let mut line = line.clone();
        (line.before, line.after) = (0.0, 0.0);
        line.pieces = vec![Piece::Text(anchor), Piece::Text(words)];
        let room = self.room();
        if let Some(label) = &mut line.label {
            label.text = NUMBER.into();
        }
        let with = self.writer.line(&line, room);
        if line.label.take().is_some() && line.first < 0.0 {
            line.left += line.first;
            line.first = 0.0;
        }
        line.counted = None;
        (
            format!("%\n{with}"),
            format!("%\n{}", self.writer.line(&line, room)),
        )
    }

    /// A level that the sample does not have looks like the last one that it has, and not like Word's own.
    fn unseen(&self, index: usize, used: usize, measured: &Line) -> Option<Line> {
        let last = self.probe.line(HEADS[used - 1])?;
        let mut line = last.clone();
        let mut ink = letters(last);
        let text = letters(self.text);
        ink.size = ink.size.min(text.size);
        ink.caps = false;
        ink.bold = true;
        ink.italic = index > used;
        line.size = ink.size;
        line.pieces = vec![Piece::Text(ink.clone())];
        // Those below are small headings inside of the text.
        let mut counted = measured.counted.clone().filter(|_| index < 3);
        if let (Some(counted), Some(last)) = (&mut counted, &last.counted) {
            counted.end = last.end;
        }
        line.label = counted.as_ref().map(|_| ink);
        if line.label.is_none() && line.first < 0.0 {
            line.left += line.first;
            line.first = 0.0;
        }
        line.counted = counted;
        Some(line)
    }

    fn room(&self) -> f32 {
        room(&self.probe.pages[self.probe.begin.0])
    }

    // Lists

    fn lists(&mut self) {
        for (kind, markers) in [("itemize", BULLETS), ("enumerate", NUMBERS)] {
            let mut left = 0.0;
            for (index, [one, other]) in markers.into_iter().enumerate() {
                let (Some(one), Some(other)) = (self.probe.line(one), self.probe.line(other))
                else {
                    continue;
                };
                // The line above is a paragraph or the last item of the list around it.
                let above = match index {
                    0 => self.text,
                    _ => self.probe.line(markers[index - 1][1]).unwrap_or(self.text),
                };
                let around = if index == 0 { self.between } else { 0.0 };
                let top = above.gap(one) - around;
                let end = one.gap(above) - around;
                self.list(kind, index, one, left, [top, one.gap(other), end]);
                if index == 2 {
                    // LaTeX has one level more.
                    let step = (one.left - left).max(12.0);
                    let _ = writeln!(self.look, "\\setlist[{kind},4]{{leftmargin={}}}", bp(step));
                }
                left = one.left;
            }
        }
    }

    /// `spaces` are those above the list, between its items and below it.
    fn list(&mut self, kind: &str, index: usize, line: &Line, left: f32, spaces: [f32; 3]) {
        let level = index + 1;
        let label = line.label.clone().unwrap_or_default();
        let ink = self.writer.ink(&label);
        let counted = line.counted.clone().unwrap_or_default();
        let sign = match kind {
            "itemize" => words_of(&label.text),
            _ => item_number(&counted.parts, index),
        };
        // Behind the sign there is either a space or a place where all lines begin.
        let (width, indent, behind) = match counted.end {
            "space" => (0.0, line.first, "\\ "),
            "nothing" => (0.0, line.first, ""),
            _ if line.first < 0.0 => (-line.first, 0.0, "\\ "),
            _ => {
                let from = line.left + line.first;
                let stops = line.stops.iter().map(|stop| stop.0);
                let to = stops
                    .filter(|stop| *stop > from + 4.0)
                    .fold(f32::MAX, f32::min);
                let to = if to == f32::MAX { from + 18.0 } else { to };
                (to - from, line.first + to - from, "\\ ")
            }
        };
        let [top, between, end] = spaces;
        let heights = self.writer.heights(line);
        let words = letters(line);
        let mut before = String::new();
        if (heights.whole() - self.heights.whole()).abs() > 0.3
            || words.size != letters(self.text).size
        {
            before = self.writer.spaced(&words, heights.whole());
        }
        let mut after = String::from("\\samplefull");
        if (end - top).abs() > 0.3 {
            let _ = write!(after, "\\vskip{}\\relax", bp(end - top));
        }
        let _ = writeln!(
            self.look,
            "\\setlist[{kind},{level}]{{label={{{{{ink}{{}}{sign}{behind}}}}},leftmargin={},labelwidth={},labelsep=0pt,itemindent={},align=left,topsep={},itemsep={},parsep=0pt,partopsep=0pt,before={{{before}}},after={{{after}}}}}",
            bp(line.left - left),
            bp(width),
            bp(indent),
            bp(top),
            bp(between),
        );
        if kind == "enumerate" {
            let _ = writeln!(self.look, "\\setlist[{kind},{level}]{{ref={{{sign}}}}}");
        }
    }

    // Tables

    fn tables(&mut self) {
        let Some(grid) = self.probe.table() else {
            return;
        };
        let cell =
            |row: usize, column: usize| grid.rows.get(row).and_then(|row| row.cells.get(column));
        let (Some(name), Some(head)) = (cell(0, 0), cell(1, 0)) else {
            return;
        };
        let (Some(first), Some(body), Some(last)) =
            (cell(2, 0), cell(2, 1), cell(grid.rows.len() - 1, 1))
        else {
            return;
        };
        let room = self.room();
        let whole: f32 = grid.widths.iter().sum();
        let wider = if whole > room * 0.8 {
            whole - room
        } else {
            0.0
        };
        let left = match grid.align {
            "center" => -wider / 2.0,
            _ => grid.indent,
        };
        let line = in_cell(body);
        let heights = self.in_cell(&line);
        let whole = self.writer.heights(&line).whole();
        let ink = self.writer.spaced(&letters(&line), whole);
        self.command(
            "sampletable",
            &[
                &bp(wider),
                &bp(left),
                &ink,
                &bp(heights.above),
                &bp(heights.below),
                &bp(f32::midpoint(body.padding[0], body.padding[1])),
            ],
        );
        let bold = letters(&in_cell(first)).bold && !letters(&line).bold;
        self.command(
            "samplefirstcolumn",
            &[&if bold { "\\bfseries" } else { "" }],
        );
        let above = self.text.spaces[1].max(2.0);
        let below = self.text.spaces[0].max(self.heights.whole() * 0.6) - self.between;
        self.command("sampletableplaces", &[&bp(above), &bp(below.max(0.0))]);
        // Lines of the cells: top, right, bottom, left.
        let lines = [
            &first.lines[1],
            &first.lines[3],
            &body.lines[2],
            &name.lines[0],
            &head.lines[2],
            &last.lines[2],
        ];
        let lines = lines.map(|line| rule(line.as_ref()));
        let color = lines
            .iter()
            .flatten()
            .next()
            .map_or("000000", |line| line.color);
        let [columns, sides, rows, top, below_head, end] = lines
            .each_ref()
            .map(|line| line.as_ref().map_or("", |line| &line.width));
        self.command(
            "sampletablelines",
            &[&color, &columns, &sides, &rows, &top, &below_head, &end],
        );
        let place = body.align.chars().next().unwrap_or('t');
        let kind = match place {
            'c' | 'm' => 'm',
            'b' => 'b',
            _ => 'p',
        };
        self.command("sampletablecells", &[&kind]);
        for (command, cell) in [("sampletablehead", head), ("sampletablename", name)] {
            let line = in_cell(cell);
            let heights = self.in_cell(&line);
            let whole = self.writer.heights(&line).whole();
            let mut ink = self.writer.spaced(&letters(&line), whole);
            if !letters(&line).bold {
                ink.push_str("\\let\\textbf\\relax");
            }
            let fill = cell.fill.as_deref().map(hex).unwrap_or_default();
            self.command(
                command,
                &[
                    &how(line.align),
                    &ink,
                    &bp(heights.above),
                    &bp(heights.below),
                    &fill,
                ],
            );
        }
        let named = match (self.shape.titled, &self.shape.tables) {
            (true, _) => "row",
            (_, Some(Naming { above: false, .. })) => "below",
            _ => "above",
        };
        self.command("sampletablenamed", &[&named]);
        let bullet = self
            .probe
            .line(BULLETS[0][0])
            .and_then(|line| line.label.clone());
        let bullet = bullet.map_or("\\textbullet".into(), |label| words_of(&label.text));
        let number = self
            .probe
            .line(NUMBERS[0][0])
            .and_then(|line| line.counted.clone());
        let number = number.map_or("\\arabic*.".into(), |counted| {
            item_number(&counted.parts, 0)
        });
        self.command("samplecelllists", &[&bp(IN_CELL), &bullet, &number]);
    }

    /// With the spaces that the paragraph has above and below.
    fn in_cell(&mut self, line: &Line) -> Heights {
        let Heights { above, below } = self.writer.heights(line);
        Heights {
            above: above + line.spaces[0],
            below: below + line.spaces[1],
        }
    }

    // Names of tables and pictures

    fn captions(&mut self) {
        let shape = self.shape;
        let known = shape.tables.is_some() || shape.pictures.is_some();
        let line = match self.probe.caption() {
            Some(line) if known => line.clone(),
            // Nobody has looked at a style that the sample does not use.
            _ => {
                let mut line = self.text.clone();
                line.align = "center";
                (line.left, line.right, line.first) = (0.0, 0.0, 0.0);
                line.spaces = [4.0, 6.0];
                line.pieces = vec![Piece::Text(Text {
                    italic: true,
                    ..letters(self.text)
                })];
                line
            }
        };
        let heights = self.writer.heights(&line);
        let ink = self.writer.spaced(&letters(&line), heights.whole());
        self.command(
            "samplecaption",
            &[
                &ink,
                &how(line.align),
                &bp(line.left),
                &bp(line.right),
                &bp(heights.above),
                &bp(heights.below),
                &bp(line.spaces[0].max(4.0)),
                &bp(line.spaces[1].max(3.0)),
            ],
        );
        for (kind, naming, word) in [
            ("table", &shape.tables, "Bảng"),
            ("figure", &shape.pictures, "Hình"),
        ] {
            // Those of the other kind are made in the same way.
            let like = naming
                .as_ref()
                .or(shape.tables.as_ref())
                .or(shape.pictures.as_ref());
            let sign = like.map_or(". ", |naming| &naming.sign);
            let sign = if sign.trim_end() == sign {
                format!("{sign} ")
            } else {
                sign.into()
            };
            let chapter = like
                .and_then(|naming| naming.chapter.clone())
                .unwrap_or_default();
            let word = naming.as_ref().map_or(word, |naming| &naming.word);
            self.command(
                "samplenaming",
                &[&kind, &escape(word), &words_of(&sign), &escape(&chapter)],
            );
        }
    }

    // Pages

    fn page(&mut self, name: &str, page: &Page, things: bool) -> String {
        let things = if things { &page.loose[..] } else { &[] };
        format!(
            "\\samplestyle{{{name}}}{}%\n",
            self.writer.around(page, things)
        )
    }

    fn front(&mut self, name: &Name) -> Option<String> {
        let (begin, first_block) = self.probe.begin;
        let pages = self.probe.pages;
        let mut front = String::new();
        if let Some(title) = name.title {
            let _ = writeln!(front, "\\hypersetup{{pdftitle={{{}}}}}", escape(title));
        }
        if let Some(author) = name.author {
            let _ = writeln!(front, "\\hypersetup{{pdfauthor={{{}}}}}", escape(author));
        }
        self.entries();
        for (index, page) in pages[..begin].iter().enumerate() {
            let own = format!("p{index}");
            front.push_str(&self.page(&own, page, true));
            front.push_str(&placed(&own, page));
            // What lies on one page only is not there when its text needs a second one.
            if !page.loose.is_empty() {
                front.push_str(&self.page("rest", page, false));
                let _ = writeln!(front, "\\samplethispage{{{own}}}\\samplerunning{{rest}}%");
            }
            let stands = match page.stands {
                "center" => "\\samplemiddle",
                "bottom" => "\\samplelow",
                _ => "",
            };
            let blocks = self.blocks(&page.body, room(page));
            let _ = writeln!(front, "{{{stands}\\samplefront{{%\n{blocks}}}}}%");
        }
        let first = &pages[begin];
        let later = &pages[self.probe.page(LATER_PAGE).unwrap_or(begin)];
        let running = self.page("content", later, true);
        let own = self.page("content", first, true);
        front.push_str(&running);
        front.push_str(&placed("content", first));
        if own != running {
            front.push_str(&self.page("first", first, true));
            front.push_str("\\samplethispage{first}%\n");
        }
        if first_block > 0 {
            let blocks = self.blocks(&first.body[..first_block], room(first));
            let _ = writeln!(front, "\\sampleflow{{%\n{blocks}}}%");
        }
        if let (Some(title), true, Some(line)) = (name.title, name.shown, self.probe.line(TITLE)) {
            let words = Text {
                text: title.into(),
                ..letters(line)
            };
            let mut line = line.clone();
            line.pieces = vec![Piece::Text(words)];
            (line.before, line.after) = (0.0, line.spaces[1].max(6.0));
            front.push_str(&self.writer.line(&line, room(first)));
        }
        Some(front)
    }

    /// Everything as it is, but tables of contents are made anew.
    fn blocks(&mut self, blocks: &[Block], room: f32) -> String {
        let mut written = String::new();
        let mut listing: Option<String> = None;
        for block in blocks {
            let listed = match block {
                Block::Line(line) => line.listed.as_ref(),
                Block::Table(_) => None,
            };
            let Some(listed) = listed else {
                listing = None;
                written.push_str(&self.writer.blocks(std::slice::from_ref(block), room));
                continue;
            };
            if listing.as_ref() != Some(&listed.code) {
                listing = Some(listed.code.clone());
                let _ = writeln!(written, "\\sampletoc{{{}}}%", file_of(&listed.code));
            }
        }
        written
    }

    /// The lines of the table of contents, for every level.
    fn entries(&mut self) {
        let all = |pages: &'a [Page]| {
            let lines = pages.iter().flat_map(|page| lines(&page.body));
            lines.map(|(_, line)| line).filter(|line| {
                line.listed
                    .as_ref()
                    .is_some_and(|listed| file_of(&listed.code) == "toc")
            })
        };
        let level = |line: &Line| line.listed.as_ref().map_or(0, |listed| listed.level);
        let mut depth = 0;
        for index in 1..=LEVELS.len() {
            let found = all(self.probe.pages)
                .find(|line| level(line) == index && !line.words().trim().is_empty());
            let Some(line) = found else { continue };
            depth = index;
            // Of the entries of the sample, one with a number says the most about where the words stand.
            let tabs = |line: &Line| line.words().matches('\t').count();
            let shown = || all(self.own).filter(|line| level(line) == index);
            let own = shown().find(|line| tabs(line) > 1);
            let own = own.or_else(|| shown().find(|line| tabs(line) == 1));
            let places = own.unwrap_or(line);
            let room = self.room();
            let heights = self.writer.heights(line);
            let page = places.stops.iter().rfind(|stop| stop.1 == "right");
            let dots = page.is_none_or(|stop| stop.2);
            let right = page.map_or(0.0, |stop| room - stop.0);
            let right = if (0.0..room * 0.3).contains(&right) {
                right
            } else {
                0.0
            };
            // Two places in a line are those of its words and of the page.
            let numbered = own.is_none_or(|own| tabs(own) > 1);
            let from = places.left + places.first;
            let mut stops = places
                .stops
                .iter()
                .filter(|stop| stop.1 == "left" && stop.0 > from);
            let words = stops.next().map(|stop| stop.0);
            let words = words
                .or((places.first < 0.0).then_some(places.left))
                .filter(|_| numbered);
            self.command(
                "sampleentry",
                &[
                    &index,
                    &bp(line.left),
                    &bp(line.first),
                    &bp(words.unwrap_or(0.0)),
                    &bp(right),
                    &bp(heights.above),
                    &bp(heights.below),
                    &bp(line.spaces[0]),
                    &bp(line.spaces[1]),
                ],
            );
            let ink = letters(line);
            let ink = self.writer.ink(&ink) + "{}";
            let words = letters(line);
            let shown = match (words.caps, words.small_caps) {
                (true, _) => format!("{ink}\\MakeUppercase{{#1}}"),
                (_, true) => format!("{ink}\\samplesmall{{{}}}{{#1}}", bp(words.size * 0.8)),
                _ => format!("{ink}#1"),
            };
            let plain = format!("{{{ink}#1}}");
            self.command(
                "sampleentryink",
                &[
                    &index,
                    &u8::from(dots),
                    &plain,
                    &format!("{{{shown}}}"),
                    &plain,
                ],
            );
        }
        if depth > 0 {
            let _ = writeln!(self.look, "\\setcounter{{tocdepth}}{{{depth}}}");
        }
    }
}

/// Which list LaTeX makes for a field such as `TOC \h \z \c "Hình"`.
fn file_of(code: &str) -> &'static str {
    let Some((_, name)) = code.split_once("\\c") else {
        return "toc";
    };
    let name = name.to_lowercase();
    if name.contains("bảng") || name.contains("table") {
        "lot"
    } else {
        "lof"
    }
}

fn placed(name: &str, page: &Page) -> String {
    let [top, right, bottom, left] = page.margins.map(bp);
    let [head, foot] = page.edges.map(bp);
    let (width, height) = (bp(page.width), bp(page.height));
    let count = match &page.count[..] {
        "lowerRoman" => "roman",
        "upperRoman" => "Roman",
        "lowerLetter" => "alph",
        "upperLetter" => "Alph",
        _ => "arabic",
    };
    let starts = page
        .starts
        .map(|start| start.to_string())
        .unwrap_or_default();
    format!(
        "\\samplepage{{{name}}}{{{width}}}{{{height}}}{{{left}}}{{{right}}}{{{top}}}{{{bottom}}}{{{head}}}{{{foot}}}%\n\\samplecount{{{count}}}{{{starts}}}%\n"
    )
}

/// The first line of a cell.
fn in_cell(cell: &GridCell) -> Line {
    let line = lines(&cell.blocks).next();
    line.map(|(_, line)| line.clone()).unwrap_or_default()
}

/// The number of a heading, what stands before it and what behind it. `top` is the level of the chapters.
fn numbering(counted: &Counted, top: usize) -> Option<[String; 3]> {
    let own = counted.parts.iter();
    // What counts something above the chapters is always the same here.
    let mut parts: Vec<&Part> = own.collect();
    let above = |part: &&Part| matches!(part, Part::Number(level, _) if *level < top);
    while let Some(index) = parts.iter().position(above) {
        parts.remove(index);
        if matches!(parts.get(index), Some(Part::Sign(_))) {
            parts.remove(index);
        }
    }
    let number = |part: &&Part| matches!(part, Part::Number(..));
    let first = parts.iter().position(number)?;
    let last = parts.iter().rposition(number)?;
    let write = |parts: &[&Part]| {
        let parts = parts.iter().map(|part| match part {
            Part::Sign(sign) => words_of(sign),
            Part::Number(level, format) => match (level - top, counter(level - top, format)) {
                (0, number) => {
                    let command = number.split('{').next().unwrap_or_default();
                    format!("\\samplechapter{{{command}}}")
                }
                (_, number) => number,
            },
        });
        parts.collect::<String>()
    };
    let before = write(&parts[..first]);
    let word = parts[..first].iter().any(|part| {
        let Part::Sign(sign) = part else { return false };
        sign.chars().any(char::is_alphabetic)
    });
    let before = if word {
        format!("\\samplechapterword{{{before}}}")
    } else {
        before
    };
    Some([
        before,
        write(&parts[first..=last]),
        write(&parts[last + 1..]),
    ])
}

/// The label of an item, such as `\arabic{enumi}.\arabic*.`
fn item_number(parts: &[Part], own: usize) -> String {
    const COUNTERS: [&str; 4] = ["enumi", "enumii", "enumiii", "enumiv"];
    let parts = parts.iter().map(|part| match part {
        Part::Sign(sign) => words_of(sign),
        Part::Number(level, format) => {
            let command = match &format[..] {
                "upperRoman" => "\\Roman",
                "lowerRoman" => "\\roman",
                "upperLetter" => "\\Alph",
                "lowerLetter" => "\\alph",
                _ => "\\arabic",
            };
            if *level == own {
                format!("{command}*")
            } else {
                format!("{command}{{{}}}", COUNTERS[(*level).min(3)])
            }
        }
    });
    let written: String = parts.collect();
    if written.contains('*') {
        written
    } else {
        "\\arabic*.".into()
    }
}

/// Hue with saturation of a colour, and how light it is.
fn tone_of(color: &str) -> Option<((f32, f32), f32)> {
    let color = u32::from_str_radix(hex(color), 16).ok()?;
    let part = |shift: u32| (color >> shift & 0xFF) as f32 / 255.0;
    let (red, green, blue) = (part(16), part(8), part(0));
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    let light = f32::midpoint(most, least);
    let range = most - least;
    if range < 0.02 {
        return Some(((0.0, 0.0), light));
    }
    let hue = if most == red {
        (green - blue) / range + if green < blue { 6.0 } else { 0.0 }
    } else if most == green {
        (blue - red) / range + 2.0
    } else {
        (red - green) / range + 4.0
    };
    let saturation = range / (1.0 - (2.0 * light - 1.0).abs());
    Some(((hue / 6.0, saturation), light))
}

/// Only of real colours.
fn tone(color: &str) -> Option<(f32, f32)> {
    let ((hue, saturation), light) = tone_of(color)?;
    (saturation > 0.12 && (0.03..0.99).contains(&light)).then_some((hue, saturation.min(0.6)))
}

/// That tone, as light as this.
fn at((hue, saturation): (f32, f32), light: f32) -> String {
    let range = (1.0 - (2.0 * light - 1.0).abs()) * saturation;
    let part = |shift: f32| {
        let place = (shift + hue * 12.0) % 12.0;
        let value = light - range / 2.0 * (place - 3.0).min(9.0 - place).clamp(-1.0, 1.0);
        (value * 255.0).round() as u8
    };
    format!("{:02X}{:02X}{:02X}", part(0.0), part(8.0), part(4.0))
}
