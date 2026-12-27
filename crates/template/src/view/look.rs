//! What cells look like: their own formats, and what conditions and the looks of tables add to them.

use std::{collections::HashMap, sync::Arc};

use serde::Serialize;

use super::{
    color::Color,
    page::Text,
    shape::{Theme, is_on},
};
use crate::{
    ooxml::dom::{Dom, Node},
    xlsx::number::Format,
};

/// Of a sheet of 11 points, in points.
const INDENT: f32 = 6.75;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    /// Whether a number stands in the cell. One that is too long must not be cut off, because it would be another one.
    pub number: bool,
    pub font: Option<String>,
    pub size: f32,
    pub color: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// As the web writes backgrounds.
    pub fill: Option<String>,
    /// Top, right, bottom and left, as the web writes them.
    pub lines: [Option<String>; 4],
    /// `left`, `center`, `right`, `justify` or `fill`.
    pub align: &'static str,
    /// `top`, `middle` or `bottom`.
    pub stands: &'static str,
    pub wraps: bool,
    pub indent: f32,
    /// Against the clock, in degrees. 255 is for letters that stand on top of each other.
    pub turn: i32,
}

/// What something else says about the look of a cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub color: Option<String>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub fill: Option<String>,
    pub lines: [Option<String>; 4],
    /// Whether the format of the cell itself counts more.
    pub weak: bool,
}

/// What stands in a cell decides on its place when nothing else is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Text,
    Number,
    /// Also for errors.
    Bool,
}

struct Form {
    format: Arc<Format>,
    look: Look,
    /// Whether the letters have no colour of their own.
    usual_color: bool,
}

pub struct Looks<'v> {
    dom: &'v Dom,
    theme: &'v Theme,
    /// Colours by their number, if the file has its own.
    numbered: Vec<Option<Color>>,
    forms: Vec<Form>,
    /// Those of the file, for its conditions. Others are added to them.
    changes: Vec<Change>,
    /// Looks of tables that the file has itself, by their names.
    tables: HashMap<String, Vec<(String, usize)>>,
    /// Those that cells have, and their numbers.
    pub used: Vec<Look>,
    known: HashMap<(usize, Kind, Vec<usize>), usize>,
    colored: HashMap<String, usize>,
}

/// Of files that do not have their own.
const NUMBERED: [&str; 56] = [
    "000000", "FFFFFF", "FF0000", "00FF00", "0000FF", "FFFF00", "FF00FF", "00FFFF", "800000",
    "008000", "000080", "808000", "800080", "008080", "C0C0C0", "808080", "9999FF", "993366",
    "FFFFCC", "CCFFFF", "660066", "FF8080", "0066CC", "CCCCFF", "000080", "FF00FF", "FFFF00",
    "00FFFF", "800080", "800000", "008080", "0000FF", "00CCFF", "CCFFFF", "CCFFCC", "FFFF99",
    "99CCFF", "FF99CC", "CC99FF", "FFCC99", "3366FF", "33CCCC", "99CC00", "FFCC00", "FF9900",
    "FF6600", "666699", "969696", "003366", "339966", "003300", "333300", "993300", "993366",
    "333399", "333333",
];

fn number(dom: &Dom, node: Node, name: &str) -> Option<usize> {
    dom.attr(node, name)?.parse().ok()
}

/// `<b/>` and `<b val="1"/>` switch something on, `<b val="0"/>` does not.
fn switch(dom: &Dom, font: Node, name: &str) -> Option<bool> {
    let node = dom.child(font, name)?;
    Some(dom.attr(node, "val").is_none_or(|value| is_on(Some(value))))
}

impl<'v> Looks<'v> {
    /// From the root of the list of formats.
    pub fn new(dom: &'v Dom, theme: &'v Theme, root: Option<Node>, date1904: bool) -> Self {
        let list = |name: &str| {
            let list = root.and_then(|root| dom.child(root, name));
            list.map_or(Vec::new(), |list| dom.children(list))
        };
        let own = root.and_then(|root| dom.path(root, &["colors", "indexedColors"]));
        let own = own.map_or(Vec::new(), |list| dom.children(list));
        let own = own
            .into_iter()
            .map(|color| Color::read(dom.attr(color, "rgb")?));
        let mut looks = Self {
            dom,
            theme,
            numbered: own.collect(),
            forms: Vec::new(),
            changes: Vec::new(),
            tables: HashMap::new(),
            used: Vec::new(),
            known: HashMap::new(),
            colored: HashMap::new(),
        };
        let formats: HashMap<usize, Arc<Format>> = list("numFmts")
            .into_iter()
            .filter_map(|format| {
                let code = dom.attr(format, "formatCode")?;
                let id = number(dom, format, "numFmtId")?;
                Some((id, Arc::new(Format::new(code, date1904))))
            })
            .collect();
        let (fonts, fills, borders) = (list("fonts"), list("fills"), list("borders"));
        for form in list("cellXfs") {
            let id = |name: &str| number(dom, form, name).unwrap_or_default();
            let format = formats.get(&id("numFmtId")).cloned();
            let format = format
                .unwrap_or_else(|| Arc::new(Format::builtin(id("numFmtId") as u32, date1904)));
            let font = fonts.get(id("fontId")).copied();
            let letters = font.map_or(Change::default(), |font| looks.letters(font));
            let own = |name: &str| dom.value(font?, &[name]);
            let place = dom.child(form, "alignment");
            let value = |name: &str| dom.attr(place?, name);
            let look = Look {
                number: false,
                font: own("name").map(Into::into),
                size: own("sz").and_then(|size| size.parse().ok()).unwrap_or(11.0),
                color: letters.color.clone(),
                bold: letters.bold == Some(true),
                italic: letters.italic == Some(true),
                underline: letters.underline == Some(true),
                strike: letters.strike == Some(true),
                fill: fills
                    .get(id("fillId"))
                    .and_then(|&fill| looks.fill(fill, false)),
                lines: borders
                    .get(id("borderId"))
                    .map_or(Default::default(), |&border| looks.lines(border)),
                align: match value("horizontal") {
                    Some("left") => "left",
                    Some("center" | "centerContinuous") => "center",
                    Some("right") => "right",
                    Some("justify" | "distributed") => "justify",
                    Some("fill") => "fill",
                    _ => "",
                },
                stands: match value("vertical") {
                    Some("top" | "justify" | "distributed") => "top",
                    Some("center") => "middle",
                    _ => "bottom",
                },
                wraps: is_on(value("wrapText"))
                    || matches!(value("horizontal"), Some("justify" | "distributed"))
                    || matches!(value("vertical"), Some("justify" | "distributed")),
                indent: value("indent")
                    .and_then(|indent| indent.parse::<f32>().ok())
                    .unwrap_or(0.0)
                    * INDENT,
                turn: match value("textRotation").and_then(|turn| turn.parse().ok()) {
                    Some(turn @ 91..=180) => 90 - turn,
                    turn => turn.unwrap_or(0),
                },
            };
            looks.forms.push(Form {
                format,
                usual_color: look.color.is_none(),
                look,
            });
        }
        if looks.forms.is_empty() {
            looks.forms.push(Form {
                format: Arc::new(Format::General),
                look: Look {
                    size: 11.0,
                    stands: "bottom",
                    ..Look::default()
                },
                usual_color: true,
            });
        }
        let changes = list("dxfs").into_iter().map(|change| looks.change(change));
        looks.changes = changes.collect();
        for table in list("tableStyles") {
            let parts = dom.children(table).into_iter();
            let parts = parts.filter_map(|part| {
                Some((
                    dom.attr(part, "type")?.to_string(),
                    number(dom, part, "dxfId")?,
                ))
            });
            if let Some(name) = dom.attr(table, "name") {
                looks.tables.insert(name.into(), parts.collect());
            }
        }
        looks
    }

    /// The colour in an element. Nothing for the usual ones.
    pub fn color(&self, node: Node) -> Option<Color> {
        let dom = self.dom;
        let color = if let Some(rgb) = dom.attr(node, "rgb") {
            Color::read(rgb)
        } else if let Some(theme) = number(dom, node, "theme") {
            self.theme.palette.numbered(theme)
        } else {
            let index = number(dom, node, "indexed")?;
            let own = self.numbered.get(index).copied().flatten();
            // The first eight are there twice.
            let place = if index < 8 { index } else { index - 8 };
            own.or_else(|| Color::read(NUMBERED.get(place)?))
        }?;
        let tint = dom.attr(node, "tint").and_then(|tint| tint.parse().ok());
        Some(tint.map_or(color, |tint| color.tinted(tint)))
    }

    /// Of text in a cell that has several looks.
    pub fn text(&self, run: Node) -> Text {
        let dom = self.dom;
        let format = dom.child(run, "rPr");
        let letters = format.map_or(Change::default(), |format| self.letters(format));
        let own = |name: &str| dom.value(format?, &[name]);
        Text {
            text: String::new(),
            size: own("sz").and_then(|size| size.parse().ok()).unwrap_or(0.0),
            font: own("rFont").map(Into::into),
            color: letters.color,
            bold: letters.bold == Some(true),
            italic: letters.italic == Some(true),
            underline: letters.underline == Some(true),
            strike: letters.strike == Some(true),
            raise: match own("vertAlign") {
                Some("superscript") => Some("super"),
                Some("subscript") => Some("sub"),
                _ => None,
            },
            ..Text::default()
        }
    }

    fn letters(&self, font: Node) -> Change {
        let dom = self.dom;
        let line = dom.child(font, "u");
        let color = dom.child(font, "color");
        let color = color.and_then(|color| self.color(color));
        Change {
            // Black is the usual colour, which others can change.
            color: color
                .filter(|color| *color != Color::BLACK)
                .map(|color| color.to_string()),
            bold: switch(dom, font, "b"),
            italic: switch(dom, font, "i"),
            strike: switch(dom, font, "strike"),
            underline: line.map(|line| dom.attr(line, "val") != Some("none")),
            ..Change::default()
        }
    }

    /// `swapped` is for conditions, which have the colour of a plain fill in the other place.
    fn fill(&self, fill: Node, swapped: bool) -> Option<String> {
        let dom = self.dom;
        if let Some(shades) = dom.child(fill, "gradientFill") {
            let stops = dom.children_named(shades, "stop").into_iter();
            let stops: Vec<String> = stops
                .filter_map(|stop| {
                    let at = dom.attr(stop, "position")?.parse::<f32>().ok()?;
                    let color = self.color(dom.child(stop, "color")?)?;
                    Some(format!("{color} {:.0}%", at * 100.0))
                })
                .collect();
            let angle = dom
                .attr(shades, "degree")
                .and_then(|angle| angle.parse::<f32>().ok());
            let angle = angle.unwrap_or(0.0) + 90.0;
            let stops = stops.join(", ");
            return (!stops.is_empty()).then(|| format!("linear-gradient({angle:.0}deg, {stops})"));
        }
        let pattern = dom.child(fill, "patternFill")?;
        let side = |name: &str| self.color(dom.child(pattern, name)?);
        let share = match dom.attr(pattern, "patternType") {
            None | Some("solid") if swapped => {
                return side("bgColor")
                    .or(side("fgColor"))
                    .map(|color| color.to_string());
            }
            None | Some("none") => return None,
            Some("solid") => 1.0,
            Some("darkGray") => 0.75,
            Some("mediumGray") => 0.5,
            Some("gray0625") => 0.0625,
            Some("gray125") => 0.125,
            Some(kind) if kind.starts_with("dark") => 0.5,
            _ => 0.25,
        };
        let front = side("fgColor").unwrap_or(Color::BLACK);
        let back = side("bgColor").unwrap_or(Color::WHITE);
        Some(back.mixed(front, share).to_string())
    }

    /// Top, right, bottom and left.
    fn lines(&self, border: Node) -> [Option<String>; 4] {
        let dom = self.dom;
        ["top", "right", "bottom", "left"].map(|side| {
            let line = dom.child(border, side)?;
            let (thick, kind) = match dom.attr(line, "style")? {
                "none" => return None,
                "hair" => (1, "dotted"),
                "dotted" => (1, "dotted"),
                "dashed" | "dashDot" | "dashDotDot" => (1, "dashed"),
                "medium" => (2, "solid"),
                "thick" => (3, "solid"),
                "double" => (3, "double"),
                kind if kind.starts_with("medium") || kind == "slantDashDot" => (2, "dashed"),
                _ => (1, "solid"),
            };
            let color = dom.child(line, "color").and_then(|color| self.color(color));
            let color = color.unwrap_or(Color::BLACK);
            Some(format!("{thick}px {kind} {color}"))
        })
    }

    fn change(&self, change: Node) -> Change {
        let dom = self.dom;
        let letters = dom.child(change, "font").map(|font| self.letters(font));
        let border = dom.child(change, "border").map(|border| self.lines(border));
        Change {
            fill: dom
                .child(change, "fill")
                .and_then(|fill| self.fill(fill, true)),
            lines: border.unwrap_or_default(),
            ..letters.unwrap_or_default()
        }
    }

    /// The format for numbers of a cell, and the size of its letters.
    pub fn format(&self, form: usize) -> (Arc<Format>, f32) {
        let form = self.forms.get(form).unwrap_or(&self.forms[0]);
        (form.format.clone(), form.look.size)
    }

    /// A change that only paints cells.
    pub fn painted(&mut self, fill: String) -> usize {
        if let Some(&known) = self.colored.get(&fill) {
            return known;
        }
        self.changes.push(Change {
            fill: Some(fill.clone()),
            ..Change::default()
        });
        self.colored.insert(fill, self.changes.len() - 1);
        self.changes.len() - 1
    }

    /// The number of the look of a cell. Of several changes, the first ones count more.
    pub fn of(&mut self, form: usize, kind: Kind, changes: Vec<usize>) -> usize {
        let form = if form < self.forms.len() { form } else { 0 };
        let key = (form, kind, changes);
        if let Some(&known) = self.known.get(&key) {
            return known;
        }
        let Form {
            look, usual_color, ..
        } = &self.forms[form];
        let mut own = Look {
            number: kind == Kind::Number,
            ..look.clone()
        };
        for &change in key.2.iter().rev() {
            let Some(change) = self.changes.get(change) else {
                continue;
            };
            let stronger = !change.weak;
            if change.color.is_some() && (stronger || *usual_color) {
                own.color.clone_from(&change.color);
            }
            if change.fill.is_some() && (stronger || look.fill.is_none()) {
                own.fill.clone_from(&change.fill);
            }
            for side in 0..4 {
                if change.lines[side].is_some() && (stronger || look.lines[side].is_none()) {
                    own.lines[side].clone_from(&change.lines[side]);
                }
            }
            own.bold = change.bold.unwrap_or(own.bold);
            own.italic = change.italic.unwrap_or(own.italic);
            own.underline = change.underline.unwrap_or(own.underline);
            own.strike = change.strike.unwrap_or(own.strike);
        }
        if own.align.is_empty() {
            own.align = match kind {
                Kind::Text => "left",
                Kind::Number => "right",
                Kind::Bool => "center",
            };
        }
        let same = self.used.iter().position(|used| *used == own);
        let place = same.unwrap_or_else(|| {
            self.used.push(own);
            self.used.len() - 1
        });
        self.known.insert(key, place);
        place
    }

    /// What a table says about its cells: about its head, its last row, its first and last column, its odd and even
    /// rows, and about all of them.
    pub fn table(&mut self, name: &str) -> [Option<usize>; 7] {
        const PARTS: [&str; 7] = [
            "headerRow",
            "totalRow",
            "firstColumn",
            "lastColumn",
            "firstRowStripe",
            "secondRowStripe",
            "wholeTable",
        ];
        if let Some(own) = self.tables.get(name).cloned() {
            return PARTS.map(|part| {
                let (_, change) = own.iter().find(|(name, _)| name == part)?;
                let change = self.changes.get(*change)?.clone();
                self.changes.push(Change {
                    weak: true,
                    ..change
                });
                Some(self.changes.len() - 1)
            });
        }
        let Some(looks) = self.built_in(name) else {
            return [None; 7];
        };
        looks.map(|look| {
            self.changes.push(Change {
                weak: true,
                ..look?
            });
            Some(self.changes.len() - 1)
        })
    }

    /// The looks that every Excel knows by their names, such as `TableStyleMedium2`.
    fn built_in(&self, name: &str) -> Option<[Option<Change>; 7]> {
        let name = name.strip_prefix("TableStyle")?;
        let digits = name.find(|char: char| char.is_ascii_digit())?;
        let (family, number) = (&name[..digits], name[digits..].parse::<usize>().ok()?);
        // Of seven, the first one is grey, and the others have the colours of the theme.
        let hue = (number - 1) % 7;
        let palette = &self.theme.palette;
        let main = if hue == 0 {
            Color::BLACK
        } else {
            palette
                .named(&format!("accent{hue}"))
                .unwrap_or(Color::BLACK)
        };
        let light = |tint: f32| {
            if hue == 0 {
                Color::WHITE
                    .mixed(Color::BLACK, (1.0 - tint) * 0.75)
                    .to_string()
            } else {
                main.tinted(tint).to_string()
            }
        };
        let line = |thick: u32, color: String| Some(format!("{thick}px solid {color}"));
        let bold = || Change {
            bold: Some(true),
            ..Change::default()
        };
        let head = Change {
            fill: Some(main.to_string()),
            color: Some(Color::WHITE.to_string()),
            ..bold()
        };
        let band = |tint: f32| Change {
            fill: Some(light(tint)),
            ..Change::default()
        };
        let edge = || line(1, main.to_string());
        let sides = [None, None, None, None];
        Some(match (family, (number - 1) / 7) {
            ("Light", 0) => {
                let ends = |side: usize| {
                    let mut lines = sides.clone();
                    lines[side] = edge();
                    lines
                };
                let head = Change {
                    lines: [edge(), None, edge(), None],
                    ..bold()
                };
                let last = Change {
                    lines: ends(0),
                    ..bold()
                };
                [
                    Some(head),
                    Some(last),
                    Some(bold()),
                    Some(bold()),
                    Some(band(0.8)),
                    None,
                    None,
                ]
            }
            ("Light", 1) => {
                let row = Change {
                    lines: [edge(), None, None, None],
                    ..Change::default()
                };
                let whole = Change {
                    lines: [None, edge(), edge(), edge()],
                    ..Change::default()
                };
                let last = Change {
                    lines: [edge(), None, edge(), None],
                    ..bold()
                };
                let bolder = Some(bold());
                [
                    Some(head),
                    Some(last),
                    bolder.clone(),
                    bolder,
                    Some(row),
                    None,
                    Some(whole),
                ]
            }
            ("Light", _) => {
                let whole = Change {
                    lines: [edge(), edge(), edge(), edge()],
                    ..Change::default()
                };
                let head = Change {
                    lines: [edge(), edge(), line(2, main.to_string()), edge()],
                    ..bold()
                };
                let bolder = Some(bold());
                [
                    Some(head),
                    bolder.clone(),
                    bolder.clone(),
                    bolder,
                    Some(band(0.8)),
                    None,
                    Some(whole),
                ]
            }
            ("Medium", 0) => {
                let thin = || line(1, light(0.4));
                let whole = Change {
                    lines: [thin(), None, thin(), None],
                    ..Change::default()
                };
                let bolder = Some(bold());
                [
                    Some(head),
                    bolder.clone(),
                    bolder.clone(),
                    bolder,
                    Some(band(0.8)),
                    None,
                    Some(whole),
                ]
            }
            ("Medium", 1) | ("Dark", _) => {
                let white = || line(1, Color::WHITE.to_string());
                let whole = Change {
                    lines: [white(), white(), white(), white()],
                    ..band(0.8)
                };
                let side = Some(head.clone());
                [
                    Some(head),
                    side.clone(),
                    side.clone(),
                    side,
                    Some(band(0.6)),
                    None,
                    Some(whole),
                ]
            }
            ("Medium", 2) => {
                let grey = Change {
                    fill: Some("#D9D9D9".into()),
                    ..Change::default()
                };
                let whole = Change {
                    lines: [edge(), None, edge(), None],
                    ..Change::default()
                };
                let side = Some(head.clone());
                [
                    Some(head),
                    Some(bold()),
                    side.clone(),
                    side,
                    Some(grey),
                    None,
                    Some(whole),
                ]
            }
            _ => {
                let thin = || line(1, light(0.4));
                let whole = Change {
                    lines: [thin(), thin(), thin(), thin()],
                    ..band(0.8)
                };
                let bolder = Some(bold());
                [
                    bolder.clone(),
                    bolder.clone(),
                    bolder.clone(),
                    bolder,
                    Some(band(0.6)),
                    None,
                    Some(whole),
                ]
            }
        })
    }
}
