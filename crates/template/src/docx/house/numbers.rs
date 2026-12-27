//! The lists of a file, and new ones.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    rc::Rc,
};

use super::start::{Form, Typed};
use crate::{
    docx::styles::{definition, is_on},
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    view::page::Part,
};

const SPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
/// Word knows nine levels.
pub const LEVELS: usize = 9;

pub struct Numbers {
    root: Node,
}

impl Numbers {
    /// The lists of a file, if it has any.
    pub fn existing(package: &mut Package, main: &str) -> Result<Option<Self>> {
        match package.related(main, "numbering") {
            Some(_) => Self::open(package, main).map(Some),
            None => Ok(None),
        }
    }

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

/// How a level of a list writes its numbers.
struct Level {
    start: u32,
    format: String,
    text: String,
    /// All numbers in it are written in digits.
    legal: bool,
    /// It begins again after this level or one above it, counted from 1. After none if this is 0.
    again: usize,
}

struct List {
    definition: String,
    levels: [Option<Level>; LEVELS],
    /// Levels that begin again with this list, whatever stands before it.
    fresh: [bool; LEVELS],
}

impl List {
    fn read(dom: &Dom, numbers: &Numbers, list: &str) -> Option<Self> {
        let list = numbers.find(dom, list)?;
        let changes = dom.children_named(list, "lvlOverride");
        let places = dom.children_named(definition(dom, numbers.root, list)?, "lvl");
        let at = |nodes: &[Node], level: usize| {
            let level = level.to_string();
            let mut nodes = nodes.iter().copied();
            nodes.find(|&node| dom.attr(node, "ilvl") == Some(&level))
        };
        let fresh: [Option<u32>; LEVELS] = std::array::from_fn(|level| {
            let start = dom.value(at(&changes, level)?, &["startOverride"]);
            start?.parse().ok()
        });
        let levels = std::array::from_fn(|level| {
            let changed = at(&changes, level).and_then(|change| dom.child(change, "lvl"));
            let place = changed.or_else(|| at(&places, level))?;
            let value = |name: &str| dom.value(place, &[name]);
            let start = value("start").and_then(|start| start.parse().ok());
            let legal = dom.child(place, "isLgl");
            Some(Level {
                start: fresh[level].or(start).unwrap_or(1),
                format: value("numFmt").unwrap_or("decimal").into(),
                text: value("lvlText").unwrap_or_default().into(),
                legal: legal.is_some_and(|legal| dom.attr(legal, "val").is_none_or(is_on)),
                again: value("lvlRestart")
                    .and_then(|again| again.parse().ok())
                    .unwrap_or(level),
            })
        });
        Some(Self {
            definition: dom.value(list, &["abstractNumId"])?.into(),
            levels,
            fresh: fresh.map(|start| start.is_some()),
        })
    }

    fn start(&self, level: usize) -> u32 {
        self.levels[level].as_ref().map_or(1, |level| level.start)
    }
}

/// Counts through the lists of a text as Word does.
#[derive(Default)]
pub struct Counts {
    lists: HashMap<String, Option<Rc<List>>>,
    /// How far each definition has counted. Lists with the same one go on from each other.
    counts: HashMap<String, [Option<u32>; LEVELS]>,
    begun: HashSet<String>,
}

impl Counts {
    /// The number or the sign of the next paragraph in a list.
    pub fn next(
        &mut self,
        dom: &Dom,
        numbers: &Numbers,
        list: &str,
        level: usize,
    ) -> Option<String> {
        let known = self.lists.entry(list.into());
        let known = known.or_insert_with(|| List::read(dom, numbers, list).map(Rc::new));
        let known = known.clone()?;
        let level = level.min(LEVELS - 1);
        let own = known.levels[level].as_ref()?;
        let counts = self.counts.entry(known.definition.clone());
        let counts = counts.or_insert([None; LEVELS]);
        if self.begun.insert(list.into()) && known.fresh[level] {
            counts[level..].fill(None);
        }
        for (outer, count) in counts.iter_mut().enumerate().take(level) {
            count.get_or_insert_with(|| known.start(outer));
        }
        counts[level] = Some(counts[level].map_or(own.start, |count| count + 1));
        for (deeper, count) in counts.iter_mut().enumerate().skip(level + 1) {
            let again = known.levels[deeper].as_ref();
            if again.is_none_or(|deeper| level < deeper.again) {
                *count = None;
            }
        }
        if own.format == "bullet" {
            return Some(own.text.chars().map(sign).collect());
        }
        let mut text = own.text.clone();
        for (outer, count) in counts.iter().enumerate().take(level + 1) {
            let format = known.levels[outer].as_ref().map(|level| &level.format[..]);
            let format = format.filter(|_| !own.legal).unwrap_or("decimal");
            let number = numeral(count.unwrap_or(1), format);
            text = text.replace(&format!("%{}", outer + 1), &number);
        }
        Some(text)
    }

    /// How a level of a list that has counted already is written.
    pub fn parts(&self, list: &str, level: usize) -> Vec<Part> {
        let known = self.lists.get(list).and_then(Option::as_ref);
        let Some((known, own)) =
            known.and_then(|known| Some((known, known.levels[level].as_ref()?)))
        else {
            return Vec::new();
        };
        if own.format == "bullet" {
            return vec![Part::Sign(own.text.chars().map(sign).collect())];
        }
        let mut parts = Vec::new();
        let mut rest = &own.text[..];
        while let Some(at) = rest.find('%') {
            let number = rest[at + 1..]
                .chars()
                .next()
                .and_then(|char| char.to_digit(10));
            let Some(outer) = number
                .filter(|number| *number > 0)
                .map(|number| number as usize - 1)
            else {
                break;
            };
            if at > 0 {
                parts.push(Part::Sign(rest[..at].into()));
            }
            rest = &rest[at + 2..];
            let format = known.levels[outer]
                .as_ref()
                .map(|level| level.format.clone());
            let format = format.filter(|_| !own.legal || own.format == "none");
            let format = format.unwrap_or_else(|| "decimal".into());
            if format != "none" {
                parts.push(Part::Number(outer, format));
            }
        }
        if !rest.is_empty() {
            parts.push(Part::Sign(rest.into()));
        }
        parts
    }
}

/// Signs of the fonts Symbol and Wingdings, which lists use as bullets.
pub fn sign(char: char) -> char {
    match char {
        '\u{f0b7}' | '\u{f06c}' => '•',
        '\u{f0a7}' | '\u{f06e}' => '▪',
        '\u{f0fc}' => '✓',
        '\u{f0fb}' => '✗',
        '\u{f0d8}' => '➢',
        '\u{f076}' => '❖',
        '\u{f071}' => '❑',
        '\u{f075}' | '\u{f077}' => '◆',
        '\u{f0e0}' | '\u{f0e8}' => '→',
        '\u{f0f0}' => '⇨',
        '\u{f0fe}' => '☒',
        '\u{f0a8}' | '\u{f06f}' => '☐',
        '\u{f02d}' => '–',
        'o' => '○',
        '\u{f000}'..='\u{f0ff}' => '•',
        _ => char,
    }
}

/// A number in one of the ways that Word knows, such as `lowerRoman`.
pub fn numeral(number: u32, kind: &str) -> String {
    const ROMAN: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let roman = || {
        let mut left = number;
        let mut text = String::new();
        for (value, sign) in ROMAN {
            while left >= value {
                text.push_str(sign);
                left -= value;
            }
        }
        text
    };
    let letter = || {
        let char = char::from_u32('a' as u32 + number.saturating_sub(1) % 26).unwrap_or('a');
        char.to_string()
            .repeat((number.saturating_sub(1) / 26 + 1) as usize)
    };
    match kind {
        "upperRoman" => roman().to_uppercase(),
        "lowerRoman" => roman(),
        "upperLetter" => letter().to_uppercase(),
        "lowerLetter" => letter(),
        "decimalZero" => format!("{number:02}"),
        "none" => String::new(),
        _ => number.to_string(),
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
    fn writes_numbers_like_word() {
        let all = [
            (4, "upperRoman"),
            (14, "lowerRoman"),
            (28, "lowerLetter"),
            (3, "upperLetter"),
        ];
        let all = all.map(|(number, kind)| numeral(number, kind));
        assert_eq!(all, ["IV", "xiv", "bb", "C"]);
        assert_eq!(numeral(7, "decimalZero"), "07");
    }

    /// The numbers of paragraphs in these lists and levels.
    fn counted(levels: &str, lists: &str, order: &[(&str, usize)]) -> Vec<String> {
        let mut dom = Dom::default();
        let xml = format!(
            r#"<w:numbering xmlns:w="{SPACE}"><w:abstractNum w:abstractNumId="7">{levels}</w:abstractNum>{lists}</w:numbering>"#
        );
        let root = dom.parse(&xml).unwrap();
        let (numbers, mut counts) = (Numbers { root }, Counts::default());
        let order = order.iter();
        let texts = order.map(|&(list, level)| counts.next(&dom, &numbers, list, level).unwrap());
        texts.collect()
    }

    #[test]
    fn lists_count_on_until_they_begin_again() {
        let level = |level: usize, format: &str, text: &str, more: &str| {
            format!(
                r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{format}"/>{more}<w:lvlText w:val="{text}"/></w:lvl>"#
            )
        };
        let list = |id: &str, more: &str| {
            format!(r#"<w:num w:numId="{id}"><w:abstractNumId w:val="7"/>{more}</w:num>"#)
        };
        let levels = [
            level(0, "upperRoman", "%1.", ""),
            level(1, "decimal", "%1.%2", "<w:isLgl/>"),
            level(2, "lowerLetter", "%3)", r#"<w:lvlRestart w:val="0"/>"#),
        ]
        .concat();
        let fresh = r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="4"/></w:lvlOverride>"#;
        let lists = [list("1", ""), list("2", ""), list("3", fresh)].concat();
        let order = [
            ("1", 0),
            ("1", 1),
            ("1", 2),
            ("1", 1),
            ("1", 2),
            // Another list with the same definition goes on.
            ("2", 0),
            ("2", 1),
            // This one says where it begins.
            ("3", 0),
            ("3", 0),
        ];
        assert_eq!(
            counted(&levels, &lists, &order),
            ["I.", "1.1", "a)", "1.2", "b)", "II.", "2.1", "IV.", "V."]
        );
        // Levels that were left out count as begun.
        assert_eq!(counted(&levels, &lists, &[("1", 1)]), ["1.1"]);
        let zero =
            level(0, "decimal", "%1", "").replace(r#"start w:val="1""#, r#"start w:val="0""#);
        let order = [("1", 0), ("1", 0)];
        assert_eq!(counted(&zero, &list("1", ""), &order), ["0", "1"]);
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
