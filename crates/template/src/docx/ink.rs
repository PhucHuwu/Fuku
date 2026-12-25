//! The formatting that reaches a text: its own, that of its styles, and the defaults of the file.

use std::collections::HashMap;

use super::styles::is_on;
use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// Styles may be based on each other in circles in broken files.
const DEEPEST: usize = 32;

/// All styles of a file, ready to be looked up.
#[derive(Default)]
pub struct Sheet {
    /// The part itself.
    pub root: Option<Node>,
    styles: HashMap<String, Node>,
    /// The paragraph style of everything without one.
    pub usual: Option<String>,
    run_defaults: Option<Node>,
    paragraph_defaults: Option<Node>,
    /// Of headings and of text, for files that name fonts by their purpose.
    fonts: [Option<String>; 2],
    /// Those of the theme, by their names.
    colors: HashMap<String, String>,
}

impl Sheet {
    pub fn load(package: &mut Package, main: &str) -> Result<Self> {
        let mut sheet = Self::default();
        if let Some(theme) = package.related(main, "theme") {
            let root = package.root(&theme)?;
            let dom = &package.dom;
            sheet.fonts = ["majorFont", "minorFont"].map(|kind| {
                let font = dom.find(root, &[kind]).first().copied()?;
                let name = dom.attr(dom.child(font, "latin")?, "typeface")?;
                (!name.is_empty()).then(|| name.to_string())
            });
            let colors = dom.find(root, &["clrScheme"]).first().copied();
            for color in colors.map_or(Vec::new(), |colors| dom.children(colors)) {
                let own = dom.children(color).first().copied();
                let value = own.and_then(|own| dom.attr(own, "lastClr").or(dom.attr(own, "val")));
                if let Some(value) = value {
                    sheet
                        .colors
                        .insert(dom.name(color).into(), format!("#{value}"));
                }
            }
        }
        let Some(part) = package.related(main, "styles") else {
            return Ok(sheet);
        };
        let root = package.root(&part)?;
        let dom = &package.dom;
        for style in dom.children_named(root, "style") {
            let id = dom.attr(style, "styleId").unwrap_or_default();
            let paragraph = dom.attr(style, "type") == Some("paragraph");
            if paragraph && dom.attr(style, "default").is_some_and(is_on) {
                sheet.usual = Some(id.into());
            }
            sheet.styles.insert(id.into(), style);
        }
        sheet.run_defaults = dom.path(root, &["docDefaults", "rPrDefault", "rPr"]);
        sheet.paragraph_defaults = dom.path(root, &["docDefaults", "pPrDefault", "pPr"]);
        sheet.root = Some(root);
        Ok(sheet)
    }

    pub fn style(&self, id: &str) -> Option<Node> {
        self.styles.get(id).copied()
    }

    /// The id of a style by the name that Word gives it in every language, such as "heading 1".
    pub fn named(&self, dom: &Dom, kind: &str, name: &str) -> Option<String> {
        let is = |style: Node| {
            dom.attr(style, "type") == Some(kind)
                && dom
                    .value(style, &["name"])
                    .is_some_and(|own| own.eq_ignore_ascii_case(name))
        };
        let mut found = self.styles.iter().filter(|(_, style)| is(**style));
        found.next().map(|(id, _)| id.clone())
    }

    pub fn add(&mut self, id: &str, style: Node) {
        self.styles.insert(id.into(), style);
    }

    /// An id that no style has.
    pub fn free_id(&self, wanted: &str) -> String {
        let numbered = (1..).map(|number| format!("{wanted}{number}"));
        std::iter::once(wanted.to_string())
            .chain(numbered)
            .find(|id| !self.styles.contains_key(id))
            .expect("there are more numbers than styles")
    }

    /// A style and those it is based on.
    pub fn chain(&self, dom: &Dom, id: Option<&str>) -> Vec<Node> {
        let first = id.and_then(|id| self.style(id));
        let next = |&style: &Node| self.style(dom.value(style, &["basedOn"])?);
        std::iter::successors(first, next).take(DEEPEST).collect()
    }

    /// A colour of the theme, as the web writes it.
    pub fn color(&self, name: &str) -> Option<String> {
        let name = match name {
            "tx1" => "dk1",
            "tx2" => "dk2",
            "bg1" => "lt1",
            "bg2" => "lt2",
            _ => name,
        };
        self.colors.get(name).cloned()
    }

    /// The styles of a paragraph, the strongest first.
    pub fn styles_of(&self, dom: &Dom, paragraph: Node) -> Vec<Node> {
        let own = dom.value(paragraph, &["pPr", "pStyle"]);
        let own = own.filter(|id| self.styles.contains_key(*id));
        self.chain(dom, own.or(self.usual.as_deref()))
    }

    /// Where the formatting of a run can stand, the strongest first.
    pub fn run(&self, dom: &Dom, paragraph: Node, run: Option<Node>) -> Vec<Node> {
        let own = run.and_then(|run| dom.child(run, "rPr"));
        self.letters(dom, own, &self.styles_of(dom, paragraph))
    }

    /// The same for text with this formatting in a paragraph that has these styles.
    pub fn letters(&self, dom: &Dom, own: Option<Node>, paragraph: &[Node]) -> Vec<Node> {
        let named = own.and_then(|own| dom.value(own, &["rStyle"]));
        let styles = self.chain(dom, named).into_iter();
        let styles = styles.chain(paragraph.iter().copied());
        let styles = styles.filter_map(|style| dom.child(style, "rPr"));
        own.into_iter()
            .chain(styles)
            .chain(self.run_defaults)
            .collect()
    }

    /// Where the formatting of a paragraph can stand, the strongest first.
    pub fn paragraph(&self, dom: &Dom, paragraph: Node) -> Vec<Node> {
        let own = dom.child(paragraph, "pPr");
        self.lines(dom, own, &self.styles_of(dom, paragraph))
    }

    /// The same for a paragraph with this formatting and these styles.
    pub fn lines(&self, dom: &Dom, own: Option<Node>, styles: &[Node]) -> Vec<Node> {
        let styles = styles.iter().filter_map(|&style| dom.child(style, "pPr"));
        own.into_iter()
            .chain(styles)
            .chain(self.paragraph_defaults)
            .collect()
    }

    pub fn font(&self, dom: &Dom, places: &[Node]) -> Option<String> {
        let found = places.iter().find_map(|&place| {
            let fonts = dom.child(place, "rFonts")?;
            let theme = dom.attr(fonts, "asciiTheme").map(|theme| {
                let index = usize::from(!theme.starts_with("major"));
                self.fonts[index].clone()
            });
            theme.unwrap_or_else(|| dom.attr(fonts, "ascii").map(Into::into))
        });
        found.filter(|font| !font.is_empty())
    }

    /// Of a run, in points.
    pub fn size(&self, dom: &Dom, places: &[Node]) -> f32 {
        let size = first(dom, places, "sz", "val").and_then(|size| size.parse::<f32>().ok());
        // What Word takes when a file says nothing.
        size.map_or(10.0, |size| size / 2.0)
    }
}

/// The strongest value of an attribute.
pub fn first<'d>(dom: &'d Dom, places: &[Node], name: &str, attribute: &str) -> Option<&'d str> {
    places
        .iter()
        .find_map(|&place| dom.attr(dom.child(place, name)?, attribute))
}

/// Whether something is switched on, such as bold.
pub fn on(dom: &Dom, places: &[Node], name: &str) -> bool {
    let mut switches = places.iter().filter_map(|&place| dom.child(place, name));
    switches
        .next()
        .is_some_and(|switch| dom.attr(switch, "val").is_none_or(is_on))
}
