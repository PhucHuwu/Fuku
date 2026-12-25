//! The lists of a file, and new ones.

use std::fmt::Write as _;

use super::start::{Form, Typed};
use crate::{
    docx::styles::definition,
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

const SPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
/// Word knows nine levels.
pub const LEVELS: usize = 9;

pub struct Numbers {
    root: Node,
}

impl Numbers {
    /// The lists of a file, which gets the part for them if it has none.
    pub fn open(package: &mut Package, main: &str) -> Result<Self> {
        let part = package.related(main, "numbering").unwrap_or_else(|| {
            let folder = main.rsplit_once('/').map_or("", |(folder, _)| folder);
            let empty = format!(r#"<w:numbering xmlns:w="{SPACE}"/>"#);
            let name = format!("{folder}/numbering.xml");
            let part = package.add_part(&name, TYPE, empty.into_bytes());
            package.relate(main, "numbering", &part);
            part
        });
        let root = package.root(&part)?;
        Ok(Self { root })
    }

    fn free(&self, dom: &Dom, name: &str, id: &str) -> u32 {
        let used = dom.children_named(self.root, name).into_iter();
        let used = used.filter_map(|node| dom.attr(node, id)?.parse::<u32>().ok());
        used.max().map_or(1, |id| id + 1)
    }

    /// Adds a definition with levels. Returns its id.
    pub fn define(&self, dom: &mut Dom, definition: Node) -> String {
        let id = self.free(dom, "abstractNum", "abstractNumId").to_string();
        dom.set_attr(definition, "w:abstractNumId", id.as_str());
        // Definitions stand before the lists that use them.
        match dom.child(self.root, "num") {
            Some(list) => dom.insert_before(definition, list),
            None => dom.append(self.root, definition),
        }
        id
    }

    /// Adds a list with these levels. One with a start counts from there, whatever stands before it.
    pub fn list(&self, dom: &mut Dom, definition: &str, start: Option<&str>) -> String {
        let id = self.free(dom, "num", "numId").to_string();
        let list = dom.create(self.root, "num");
        dom.set_attr(list, "w:numId", id.as_str());
        let link = dom.create(list, "abstractNumId");
        dom.set_attr(link, "w:val", definition);
        dom.append(list, link);
        for level in 0..start.map_or(0, |_| LEVELS) {
            let place = dom.create(list, "lvlOverride");
            dom.set_attr(place, "w:ilvl", level.to_string());
            let restart = dom.create(list, "startOverride");
            dom.set_attr(restart, "w:val", start.unwrap_or("1"));
            dom.append(place, restart);
            dom.append(list, place);
        }
        match dom.children_named(self.root, "num").last() {
            Some(&last) => dom.insert_after(list, last),
            // Word expects nothing between the definitions and the lists.
            None => match dom.children_named(self.root, "abstractNum").last() {
                Some(&last) => dom.insert_after(list, last),
                None => dom.append(self.root, list),
            },
        }
        id
    }

    /// Whether a level of a list shows numbers.
    pub fn counts(&self, dom: &Dom, list: &str, level: usize) -> bool {
        let level = self.level(dom, list, level);
        level.is_some_and(|(format, text)| {
            !text.is_empty() && !matches!(&format[..], "none" | "bullet")
        })
    }

    /// Makes a list go on counting at this level the way it does above.
    pub fn extend(&self, dom: &mut Dom, list: &str, level: usize) {
        if level >= LEVELS || level == 0 || self.counts(dom, list, level) {
            return;
        }
        let above = self.level(dom, list, level - 1);
        let (format, above) = above.unwrap_or_default();
        let text = deeper(&above, level + 1);
        let Some(definition) = self
            .find(dom, list)
            .and_then(|list| definition(dom, self.root, list))
        else {
            return;
        };
        let depth = |dom: &Dom, node: Node| dom.attr(node, "ilvl")?.parse::<usize>().ok();
        for old in dom.children_named(definition, "lvl") {
            if depth(dom, old) == Some(level) {
                dom.detach(old);
            }
        }
        let Ok(new) = dom.parse(&one(level, "decimal", "", &text, format != "decimal")) else {
            return;
        };
        let levels = dom.children_named(definition, "lvl");
        match levels
            .into_iter()
            .rfind(|&other| depth(dom, other) < Some(level))
        {
            Some(before) => dom.insert_after(new, before),
            None => dom.append(definition, new),
        }
    }

    fn find(&self, dom: &Dom, list: &str) -> Option<Node> {
        let mut lists = dom.children_named(self.root, "num").into_iter();
        lists.find(|&node| dom.attr(node, "numId") == Some(list))
    }

    /// The id of the definition that a list uses.
    pub fn definition(&self, dom: &Dom, list: &str) -> Option<String> {
        let list = self.find(dom, list)?;
        dom.value(list, &["abstractNumId"]).map(Into::into)
    }

    /// Where a list begins to count again, if it does not go on.
    pub fn restart(&self, dom: &Dom, list: &str, level: usize) -> Option<u32> {
        let changes = dom.children_named(self.find(dom, list)?, "lvlOverride");
        let level = level.to_string();
        let mut changes = changes.into_iter();
        let change = changes.find(|&change| dom.attr(change, "ilvl") == Some(&level))?;
        dom.value(change, &["startOverride"])?.parse().ok()
    }

    /// How a level of a list writes its numbers: the format and the text.
    pub fn level(&self, dom: &Dom, list: &str, level: usize) -> Option<(String, String)> {
        let found = self.place(dom, list, level)?;
        let value = |name: &str| dom.value(found, &[name]).unwrap_or_default().to_string();
        Some((value("numFmt"), value("lvlText")))
    }

    /// What the file says about a level of a list.
    pub fn place(&self, dom: &Dom, list: &str, level: usize) -> Option<Node> {
        let list = self.find(dom, list)?;
        let level = level.to_string();
        let is = |node: &Node| dom.attr(*node, "ilvl") == Some(&level);
        let changed = dom.children_named(list, "lvlOverride").into_iter().find(is);
        let changed = changed.and_then(|place| dom.child(place, "lvl"));
        changed.or_else(|| {
            let levels = dom.children_named(definition(dom, self.root, list)?, "lvl");
            levels.into_iter().find(is)
        })
    }
}

/// Headings that count the way the typed ones of the sample do. Levels without a sample go on like the one above.
pub fn headings(typed: &[Option<Typed>], styles: &[String]) -> String {
    let mut xml =
        format!(r#"<w:abstractNum xmlns:w="{SPACE}"><w:multiLevelType w:val="multilevel"/>"#);
    // How the level above is written.
    let mut above = String::new();
    for level in 1..=LEVELS {
        let own = typed.get(level - 1).and_then(Option::as_ref);
        let (format, text) = match own {
            Some(typed) => {
                let shown = match typed.form {
                    Form::Decimal(shown) => shown.min(level),
                    _ => 1,
                };
                let format = match typed.form {
                    _ if typed.roman => "upperRoman",
                    Form::Letter => "upperLetter",
                    _ => "decimal",
                };
                let numbers = numbers(level, shown);
                (format, format!("{}{numbers}{}", typed.before, typed.after))
            }
            // The sample does not count these.
            None if above.is_empty() => ("none", String::new()),
            None => ("decimal", deeper(&above, level)),
        };
        let style = match styles.get(level - 1) {
            Some(style) if format != "none" => format!(r#"<w:pStyle w:val="{style}"/>"#),
            _ => String::new(),
        };
        // Outer numbers may be roman, but "II.1" is written "2.1".
        let legal = text.matches('%').count() > 1;
        xml.push_str(&one(level - 1, format, &style, &text, legal));
        above = text;
    }
    xml.push_str("</w:abstractNum>");
    xml
}

fn one(level: usize, format: &str, style: &str, text: &str, legal: bool) -> String {
    let legal = if legal { "<w:isLgl/>" } else { "" };
    let text = text.replace('&', "&amp;").replace('"', "&quot;");
    format!(
        r#"<w:lvl xmlns:w="{SPACE}" w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{format}"/>{style}{legal}<w:suff w:val="space"/><w:lvlText w:val="{}"/><w:lvlJc w:val="left"/></w:lvl>"#,
        text.replace('<', "&lt;")
    )
}

/// How a level is written below one such as "%1.%2." or "Chương %1:". Levels count from 1 here.
fn deeper(above: &str, level: usize) -> String {
    let shown = above.matches('%').count();
    // Only points and brackets go on. The word for a chapter does not.
    let end = match above.rsplit('%').next().and_then(|last| last.get(1..)) {
        Some(end @ ("." | ")")) if above.starts_with('%') => end,
        _ => "",
    };
    format!("{}{end}", numbers(level, shown + 1))
}

/// Such as "%2.%3" for the third level with two numbers.
fn numbers(level: usize, shown: usize) -> String {
    let first = level + 1 - shown.min(level);
    let numbers: Vec<String> = (first..=level).map(|level| format!("%{level}")).collect();
    numbers.join(".")
}

/// Bullets with the signs that people typed in the sample. The paragraphs keep their own indents.
pub fn signs(signs: &[Option<String>]) -> String {
    let mut xml =
        format!(r#"<w:abstractNum xmlns:w="{SPACE}"><w:multiLevelType w:val="hybridMultilevel"/>"#);
    let mut last = "-";
    for level in 0..LEVELS {
        last = signs.get(level).and_then(Option::as_deref).unwrap_or(last);
        let _ = write!(
            xml,
            r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:suff w:val="space"/><w:lvlText w:val="{last}"/><w:lvlJc w:val="left"/></w:lvl>"#
        );
    }
    xml.push_str("</w:abstractNum>");
    xml
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docx::house::start::typed;

    fn texts(samples: &[&str]) -> Vec<String> {
        let samples: Vec<Option<Typed>> = samples.iter().map(|text| typed(text)).collect();
        let mut dom = Dom::default();
        let root = dom.parse(&headings(&samples, &[])).unwrap();
        let levels = dom.find(root, &["lvlText"]).into_iter();
        let texts = levels.map(|text| dom.attr(text, "val").unwrap().to_string());
        texts.take(4).collect()
    }

    #[test]
    fn headings_count_like_those_of_the_sample() {
        assert_eq!(
            texts(&["1. A", "1.1. B"]),
            ["%1.", "%1.%2.", "%1.%2.%3.", "%1.%2.%3.%4."]
        );
        assert_eq!(
            texts(&["1. A", "2.1 B"]),
            ["%1.", "%1.%2", "%1.%2.%3", "%1.%2.%3.%4"]
        );
        assert_eq!(
            texts(&["II. A", "1. B"]),
            ["%1.", "%2.", "%2.%3.", "%2.%3.%4."]
        );
        assert_eq!(
            texts(&["Chương 1: A", "1.1 B"])[..2],
            ["Chương %1:", "%1.%2"]
        );
        assert_eq!(
            texts(&["Chương 1: A"])[..3],
            ["Chương %1:", "%1.%2", "%1.%2.%3"]
        );
        assert_eq!(texts(&["A", "1. B"])[..3], ["", "%2.", "%2.%3."]);
    }
}
