//! Paragraph styles and list definitions.

use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;

use crate::{
    model::{ListKind, Result},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

#[derive(Clone, Debug, Default)]
pub struct Style {
    pub name: String,
    pub heading: Option<u8>,
    pub list: Option<String>,
    pub level: usize,
    pub bold: bool,
}

/// Paragraph styles with inheritance resolved.
#[derive(Default)]
pub struct Styles {
    styles: HashMap<String, Style>,
    default: Style,
}

impl Styles {
    fn read(dom: &Dom, root: Node) -> Self {
        let mut elements = HashMap::new();
        let mut default = "Normal";
        for style in dom.children_named(root, "style") {
            if dom.attr(style, "type") == Some("paragraph") {
                let id = dom.attr(style, "styleId").unwrap_or_default();
                elements.insert(id, style);
                if dom.attr(style, "default").is_some_and(is_on) {
                    default = id;
                }
            }
        }
        let styles: HashMap<String, Style> = elements
            .keys()
            .map(|&id| (id.to_string(), resolve(dom, &elements, id, 0)))
            .collect();
        let default = styles.get(default).cloned().unwrap_or_else(normal);
        Self { styles, default }
    }

    pub fn get(&self, id: Option<&str>) -> &Style {
        id.and_then(|id| self.styles.get(id))
            .unwrap_or(&self.default)
    }
}

fn normal() -> Style {
    Style {
        name: "Normal".into(),
        ..Style::default()
    }
}

fn resolve(dom: &Dom, elements: &HashMap<&str, Node>, id: &str, depth: usize) -> Style {
    static HEADING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:heading|tiêu đề|đề mục)\s*(\d)$").unwrap());
    // Broken files can have styles based on each other.
    let Some(&style) = elements.get(id).filter(|_| depth < 32) else {
        return normal();
    };
    let parent = match dom.value(style, &["basedOn"]) {
        Some(parent) => resolve(dom, elements, parent, depth + 1),
        None => Style::default(),
    };
    let name = dom.value(style, &["name"]).unwrap_or(id);
    let heading = match (
        dom.value(style, &["pPr", "outlineLvl"]),
        HEADING.captures(name),
    ) {
        (Some(outline), _) => heading_level(outline),
        (None, Some(named)) => named[1].parse().ok(),
        (None, None) => parent.heading,
    };
    Style {
        name: name.into(),
        heading,
        list: dom
            .value(style, &["pPr", "numPr", "numId"])
            .map(Into::into)
            .or(parent.list),
        level: dom
            .value(style, &["pPr", "numPr", "ilvl"])
            .and_then(|level| level.parse().ok())
            .unwrap_or(parent.level),
        bold: dom
            .path(style, &["rPr", "b"])
            .map_or(parent.bold, |bold| dom.attr(bold, "val").is_none_or(is_on)),
    }
}

/// Outline levels in the file start at 0; 9 means body text.
pub fn heading_level(outline: &str) -> Option<u8> {
    outline
        .parse()
        .ok()
        .filter(|&level: &u8| level <= 8)
        .map(|level| level + 1)
}

pub fn is_on(value: &str) -> bool {
    !["0", "false", "off", "none"].contains(&value.to_ascii_lowercase().as_str())
}

/// Tells bulleted lists from numbered ones.
#[derive(Default)]
pub struct Numbering {
    /// List id → level → format.
    lists: HashMap<String, HashMap<usize, String>>,
}

impl Numbering {
    fn read(dom: &Dom, root: Node) -> Self {
        let levels = |node: Node| -> HashMap<usize, String> {
            let read = |level: Node| {
                let index = dom
                    .attr(level, "ilvl")
                    .and_then(|index| index.parse().ok())
                    .unwrap_or(0);
                (
                    index,
                    dom.value(level, &["numFmt"])
                        .unwrap_or("decimal")
                        .to_string(),
                )
            };
            dom.find(node, &["lvl"]).into_iter().map(read).collect()
        };
        let list = |num: Node| {
            let mut formats = definition(dom, root, num).map(levels).unwrap_or_default();
            for level in dom.children_named(num, "lvlOverride") {
                formats.extend(levels(level));
            }
            (
                dom.attr(num, "numId").unwrap_or_default().to_string(),
                formats,
            )
        };
        Self {
            lists: dom
                .children_named(root, "num")
                .into_iter()
                .map(list)
                .collect(),
        }
    }

    pub fn kind(&self, list: &str, level: usize) -> Option<ListKind> {
        match self.lists.get(list)?.get(&level)?.as_str() {
            "none" => None,
            "bullet" => Some(ListKind::Bullet),
            _ => Some(ListKind::Number),
        }
    }
}

/// The levels a list is based on, possibly defined by a list style.
pub fn definition(dom: &Dom, root: Node, num: Node) -> Option<Node> {
    let definitions = dom.children_named(root, "abstractNum");
    let id = dom.value(num, &["abstractNumId"])?;
    let own = definitions
        .iter()
        .copied()
        .find(|&node| dom.attr(node, "abstractNumId") == Some(id))?;
    let linked = dom.value(own, &["numStyleLink"]).and_then(|style| {
        definitions
            .into_iter()
            .find(|&node| dom.value(node, &["styleLink"]) == Some(style))
    });
    Some(linked.unwrap_or(own))
}

pub fn load(package: &mut Package, main: &str) -> Result<(Styles, Numbering)> {
    let mut styles = Styles {
        default: normal(),
        ..Styles::default()
    };
    if let Some(part) = package.related(main, "styles") {
        let root = package.root(&part)?;
        styles = Styles::read(&package.dom, root);
    }
    let mut numbering = Numbering::default();
    if let Some(part) = package.related(main, "numbering") {
        let root = package.root(&part)?;
        numbering = Numbering::read(&package.dom, root);
    }
    Ok((styles, numbering))
}
