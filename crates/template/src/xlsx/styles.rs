//! Looks of cells.

use std::{collections::HashMap, sync::Arc};

use super::number::Format;
use crate::{
    fonts,
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

pub struct Styles {
    /// The list of looks in the file. Cells refer to it by index.
    root: Option<Node>,
    looks: Vec<Look>,
    /// Size of the letters that widths of columns are counted in.
    pub normal_size: f64,
    /// Copies of looks that wrap long text.
    wrapping: HashMap<usize, usize>,
}

#[derive(Clone, Debug)]
pub struct Look {
    pub format: Arc<Format>,
    pub bold: bool,
    /// Size of the letters.
    pub size: f64,
    /// Colour of the background, if any.
    pub fill: Option<String>,
    pub wraps: bool,
    /// Name of a font from before Unicode.
    old_font: Option<String>,
}

const NORMAL_SIZE: f64 = 11.0;

impl Default for Look {
    fn default() -> Self {
        Self {
            format: Arc::new(Format::General),
            bold: false,
            size: NORMAL_SIZE,
            fill: None,
            wraps: false,
            old_font: None,
        }
    }
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            root: None,
            looks: Vec::new(),
            normal_size: NORMAL_SIZE,
            wrapping: HashMap::new(),
        }
    }
}

impl Styles {
    pub fn load(package: &mut Package, main: &str, date1904: bool) -> Result<Self> {
        let Some(part) = package.related(main, "styles") else {
            return Ok(Self::default());
        };
        let sheet = package.root(&part)?;
        let dom = &package.dom;
        let list = |name: &str| {
            let items = dom.child(sheet, name).map(|list| dom.children(list));
            items.unwrap_or_default()
        };
        let formats: HashMap<u32, Arc<Format>> = list("numFmts")
            .into_iter()
            .filter_map(|format| {
                let id = number(dom, format, "numFmtId")?;
                let code = dom.attr(format, "formatCode")?;
                Some((id, Arc::new(Format::new(code, date1904))))
            })
            .collect();
        let letters: Vec<Look> = list("fonts")
            .into_iter()
            .map(|font| Look {
                bold: is_on(dom, dom.child(font, "b")),
                size: dom
                    .value(font, &["sz"])
                    .and_then(|size| size.parse().ok())
                    .unwrap_or(NORMAL_SIZE),
                old_font: old_font(dom, font),
                ..Look::default()
            })
            .collect();
        let fills: Vec<Option<String>> = list("fills")
            .into_iter()
            .map(|fill| background(dom, fill))
            .collect();
        let look = |look: Node| {
            let id = |name| number(dom, look, name).unwrap_or_default();
            let format = id("numFmtId");
            let letters = letters.get(id("fontId") as usize).cloned();
            Look {
                format: formats
                    .get(&format)
                    .cloned()
                    .unwrap_or_else(|| Arc::new(Format::builtin(format, date1904))),
                fill: fills.get(id("fillId") as usize).cloned().flatten(),
                wraps: dom
                    .child(look, "alignment")
                    .and_then(|alignment| dom.attr(alignment, "wrapText"))
                    .is_some_and(|wrap| wrap == "1" || wrap == "true"),
                ..letters.unwrap_or_default()
            }
        };
        Ok(Self {
            root: dom.child(sheet, "cellXfs"),
            looks: list("cellXfs").into_iter().map(look).collect(),
            normal_size: letters.first().map_or(NORMAL_SIZE, |look| look.size),
            wrapping: HashMap::new(),
        })
    }

    /// The look of a cell.
    pub fn of(&self, dom: &Dom, cell: Node) -> Look {
        let look = self.looks.get(index(dom, cell));
        look.cloned().unwrap_or_default()
    }

    /// Name of a font from before Unicode, which shows Vietnamese text wrongly on most computers.
    pub fn old_font(&self, dom: &Dom, cell: Node) -> Option<String> {
        let font = self.looks.get(index(dom, cell))?.old_font.clone();
        let part = |run: Node| old_font(dom, dom.child(run, "rPr")?);
        font.or_else(|| dom.find(cell, &["r"]).into_iter().find_map(part))
    }

    /// Makes a cell show line breaks and long text.
    pub fn wrap(&mut self, dom: &mut Dom, cell: Node) {
        let old = index(dom, cell);
        let (Some(root), Some(look)) = (self.root, self.looks.get(old).cloned()) else {
            return;
        };
        if look.wraps {
            return;
        }
        let new = match self.wrapping.get(&old) {
            Some(&new) => new,
            None => {
                let element = dom.copy(dom.children(root)[old]);
                let alignment = dom.child(element, "alignment").unwrap_or_else(|| {
                    let alignment = dom.create(element, "alignment");
                    dom.prepend(element, alignment);
                    alignment
                });
                dom.set_attr(alignment, "wrapText", "1");
                dom.set_attr(element, "applyAlignment", "1");
                dom.append(root, element);
                self.looks.push(Look {
                    wraps: true,
                    ..look
                });
                let new = self.looks.len() - 1;
                dom.set_attr(root, "count", self.looks.len().to_string());
                self.wrapping.insert(old, new);
                new
            }
        };
        dom.set_attr(cell, "s", new.to_string());
    }
}

fn old_font(dom: &Dom, font: Node) -> Option<String> {
    let name = dom
        .value(font, &["name"])
        .or_else(|| dom.value(font, &["rFont"]))?;
    fonts::is_old(name).then(|| name.into())
}

fn index(dom: &Dom, cell: Node) -> usize {
    number(dom, cell, "s").unwrap_or_default() as usize
}

fn number(dom: &Dom, element: Node, name: &str) -> Option<u32> {
    dom.attr(element, name)?.parse().ok()
}

/// `<b/>` and `<b val="1"/>` switch something on, `<b val="0"/>` does not.
pub fn is_on(dom: &Dom, element: Option<Node>) -> bool {
    let off = |element| matches!(dom.attr(element, "val"), Some("0" | "false"));
    element.is_some_and(|element| !off(element))
}

fn background(dom: &Dom, fill: Node) -> Option<String> {
    if let Some(gradient) = dom.child(fill, "gradientFill") {
        return colour(dom, dom.path(gradient, &["stop", "color"])?);
    }
    let pattern = dom.child(fill, "patternFill")?;
    if dom.attr(pattern, "patternType").unwrap_or("none") == "none" {
        return None;
    }
    colour(dom, dom.child(pattern, "fgColor")?)
}

fn colour(dom: &Dom, colour: Node) -> Option<String> {
    let base = if let Some(rgb) = dom.attr(colour, "rgb") {
        // The first two digits are the opacity.
        rgb[rgb.len().saturating_sub(6)..].to_uppercase()
    } else if let Some(theme) = dom.attr(colour, "theme") {
        format!("theme{theme}")
    } else {
        // 64 and 65 stand for the default colours.
        let index = dom.attr(colour, "indexed").filter(|&index| index != "64")?;
        format!("màu{index}")
    };
    if base == "FFFFFF" {
        return None;
    }
    let tint: f64 = dom
        .attr(colour, "tint")
        .and_then(|tint| tint.parse().ok())
        .unwrap_or_default();
    Some(if tint == 0.0 {
        base
    } else {
        format!("{base}{tint:+.2}")
    })
}
