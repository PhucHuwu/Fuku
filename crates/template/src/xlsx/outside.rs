//! Text outside of cells: headers, footers, text boxes and titles of charts.

use super::{
    text::{Section, header_sections, read_text, replace_range},
    workbook::Sheet,
};
use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

pub struct Outside {
    /// Unique within the sheet, e.g. "header1".
    pub name: String,
    pub look: &'static str,
    pub text: String,
    place: Place,
}

enum Place {
    Header(Node, Section),
    Paragraph(Node),
}

/// Excel does not open files with longer headers.
const LONGEST_HEADER: usize = 255;

/// All texts of a sheet, always in the same order.
pub fn texts(package: &mut Package, sheet: &Sheet) -> Result<Vec<Outside>> {
    let mut out: Vec<Outside> = Vec::new();
    let mut add = |kind: &str, look, text: String, place| {
        if text.trim().is_empty() {
            return;
        }
        let same = |other: &&Outside| {
            other
                .name
                .trim_end_matches(|char: char| char.is_ascii_digit())
                == kind
        };
        let number = out.iter().filter(same).count() + 1;
        out.push(Outside {
            name: format!("{kind}{number}"),
            look,
            text,
            place,
        });
    };
    let dom = &package.dom;
    let headers = dom.child(sheet.root, "headerFooter");
    for element in headers.map_or(Vec::new(), |headers| dom.children(headers)) {
        let (kind, look) = if dom.name(element).ends_with("Footer") {
            ("footer", "chân trang")
        } else {
            ("header", "đầu trang")
        };
        for section in header_sections(&dom.text(element)) {
            add(
                kind,
                look,
                section.text.clone(),
                Place::Header(element, section),
            );
        }
    }
    for (drawing, root) in package.related_roots(&sheet.part, "drawing")? {
        let mut roots = vec![(root, "khung chữ")];
        for kind in ["chart", "chartEx"] {
            let charts = package.related_roots(&drawing, kind)?;
            roots.extend(
                charts
                    .into_iter()
                    .map(|(_, root)| (root, "chữ trong biểu đồ")),
            );
        }
        for (root, look) in roots {
            let dom = &package.dom;
            for paragraph in dom.find(root, &["p"]) {
                let text = read_text(dom, paragraph);
                add("shape", look, text, Place::Paragraph(paragraph));
            }
        }
    }
    Ok(out)
}

/// Attributes that people can read, such as messages about wrong values.
pub fn attributes(package: &mut Package, sheet: &Sheet) -> Result<Vec<(Node, &'static str)>> {
    const SPEAKING: [(&str, &[&str]); 4] = [
        (
            "dataValidation",
            &["promptTitle", "prompt", "errorTitle", "error"],
        ),
        ("hyperlink", &["tooltip"]),
        ("cfRule", &["text"]),
        ("cNvPr", &["name"]),
    ];
    let mut roots = vec![sheet.root];
    let drawings = package.related_roots(&sheet.part, "drawing")?;
    roots.extend(drawings.into_iter().map(|(_, root)| root));
    let dom = &package.dom;
    let mut out = Vec::new();
    for root in roots {
        for (element, names) in SPEAKING {
            for node in dom.find(root, &[element]) {
                let names = names.iter().filter(|name| dom.attr(node, name).is_some());
                out.extend(names.map(|&name| (node, name)));
            }
        }
    }
    Ok(out)
}

/// Formulas of a sheet, in cells and in its settings.
pub fn formulas(dom: &Dom, sheet: Node) -> Vec<Node> {
    let mut found = dom.find(sheet, &["f", "formula", "formula1", "formula2"]);
    // Newer settings have one element inside another.
    found.retain(|&formula| dom.children(formula).is_empty());
    found
}

impl Outside {
    /// Replaces a part of the text. To replace several parts, go from the last one of the sheet to the first.
    pub fn replace(&self, dom: &mut Dom, start: usize, end: usize, text: &str) {
        match &self.place {
            Place::Paragraph(paragraph) => replace_range(dom, *paragraph, start, end, text),
            Place::Header(element, section) => {
                let old = dom.text(*element);
                let mut text = text.to_string();
                let mut new = section.replace(&old, start, end, &text);
                while new.chars().count() > LONGEST_HEADER && text.pop().is_some() {
                    new = section.replace(&old, start, end, &text);
                }
                dom.set_text(*element, &new);
            }
        }
    }
}
