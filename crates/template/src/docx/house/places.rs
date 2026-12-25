//! Finds the texts of a cover, of headers and of footers that change with every document, and fills them.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{
    Facts,
    roles::{
        Role, Says, Unit, core, is_blank, is_company, is_ornament, is_project, is_title, units,
        written,
    },
};
use crate::{
    docx::{
        ink::Sheet,
        order::unset,
        read::DocxFile,
        text::{main_run, read_text, replace_range},
    },
    model::{Cell, Item, Paragraph, Row, Table, clean, loose},
    ooxml::dom::{Dom, Node},
};

/// Shorter names could be a part of any word. In characters.
const SHORTEST_NAME: usize = 8;
/// The same for a part of a name.
const SHORTEST_PART: usize = 5;
/// Letters of names on a cover are larger than this, in points.
const LARGE: f32 = 13.0;

/// What the user said about a text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    /// It is the same in every document.
    Keep,
    Role(Role),
    /// Their own words.
    Text(String),
}

/// One thing that a line says.
#[derive(Clone, Debug)]
pub struct Place {
    /// Made of the paragraph and of where it stands in there.
    pub id: String,
    pub range: Range<usize>,
    pub says: Option<Says>,
    /// Words of the user that stand here.
    own: Option<String>,
}

impl Place {
    pub fn role(&self) -> Option<Role> {
        match self.says {
            Some(Says::This(role)) => Some(role),
            _ => None,
        }
    }
}

pub struct Line {
    /// Of the paragraph.
    pub id: String,
    pub text: String,
    pub places: Vec<Place>,
    /// Whether it stands on the first page, where the names are.
    cover: bool,
    /// Of its letters, in points.
    size: f32,
}

impl Line {
    fn part(&self, place: &Place) -> String {
        clean(&self.text[place.range.clone()])
    }
}

/// A place after everything is filled in.
#[derive(Clone, Debug)]
pub struct Mark {
    pub place: String,
    pub range: Range<usize>,
    pub role: Option<Role>,
    /// Whether the document does not say what belongs here.
    pub missing: bool,
}

struct Reader<'f> {
    file: &'f DocxFile,
    sheet: &'f Sheet,
    lines: Vec<Line>,
}

/// Reads all texts before the content, with those of headers and footers. `skipped` are tables with another use.
pub fn read(file: &DocxFile, sheet: &Sheet, begin: usize, skipped: &HashSet<String>) -> Vec<Line> {
    let mut reader = Reader {
        file,
        sheet,
        lines: Vec::new(),
    };
    let dom = &file.package.dom;
    let body = &file.outline.parts[0].items;
    let ends = |item: &Item| {
        let node = file.nodes[item.id()];
        dom.has(node, &["sectPr"]) || has_page_break(dom, node)
    };
    let first = body[..begin]
        .iter()
        .position(ends)
        .map_or(begin, |end| end + 1);
    let dropped: HashSet<Node> = body[begin..]
        .iter()
        .map(|item| file.nodes[item.id()])
        .collect();
    reader.items(&body[..first], true, skipped);
    reader.items(&body[first..begin], false, skipped);
    for part in &file.outline.parts[1..] {
        let Some(node) = part.items.first().map(|item| file.nodes[item.id()]) else {
            continue;
        };
        let mut around = std::iter::successors(Some(node), |&node| dom.parent(node));
        let is_note = part.id.starts_with(['n', 'e']);
        if is_note || around.any(|node| dropped.contains(&node)) {
            continue;
        }
        // Boxes with text stand on covers.
        let boxed = part.id.starts_with('x') && dom.closest(node, "body").is_some();
        reader.items(&part.items, boxed, skipped);
    }
    let mut lines = reader.lines;
    guess(&mut lines);
    lines.iter_mut().for_each(join);
    lines
}

/// Joins texts between dashes when nobody knows what they say.
fn join(line: &mut Line) {
    let mut joined: Vec<Place> = Vec::new();
    for place in line.places.drain(..) {
        let near = |last: &&mut Place| {
            let between = &line.text[last.range.end..place.range.start];
            last.says.is_none()
                && place.says.is_none()
                && !between.contains(['\t', '\n', '\u{a0}'])
                && !between.contains("  ")
        };
        match joined.last_mut().filter(near) {
            Some(last) => last.range.end = place.range.end,
            None => joined.push(place),
        }
    }
    line.places = joined;
}

pub fn has_page_break(dom: &Dom, node: Node) -> bool {
    let breaks = dom.find(node, &["br"]);
    breaks
        .into_iter()
        .any(|line| dom.attr(line, "type") == Some("page"))
}

impl Reader<'_> {
    fn items(&mut self, items: &[Item], cover: bool, skipped: &HashSet<String>) {
        for item in items {
            match item {
                Item::Paragraph(line) => {
                    let mut found = units(&[&line.text], None);
                    self.line(line, found.remove(0), cover);
                }
                Item::Table(table) if skipped.contains(&table.id) => {}
                Item::Table(table) => self.table(table, cover, skipped),
                Item::Row(_) => {}
            }
        }
    }

    fn line(&mut self, line: &Paragraph, units: Vec<Unit>, cover: bool) {
        if units.is_empty()
            || line
                .fixed
                .is_some_and(|fixed| fixed == crate::model::Fixed::Contents)
        {
            return;
        }
        let around = line.id.starts_with(['h', 'f']);
        let units = units
            .into_iter()
            .filter(|unit| !(around && is_page_number(&unit.text)));
        let dom = &self.file.package.dom;
        let node = self.file.nodes[&line.id];
        let run = main_run(dom, node);
        let size = self.sheet.size(dom, &self.sheet.run(dom, node, run));
        let place = |unit: Unit| {
            let id = format!("{}@{}", line.id, unit.place.start);
            let (says, range) = match unit.found {
                Some((says, range)) => (Some(says), range),
                None => (None, unit.place),
            };
            Place {
                id,
                range,
                says,
                own: None,
            }
        };
        self.lines.push(Line {
            id: line.id.clone(),
            text: line.text.clone(),
            places: units.map(place).collect(),
            cover,
            size,
        });
    }

    fn table(&mut self, table: &Table, cover: bool, skipped: &HashSet<String>) {
        let rows: Vec<&Row> = table
            .rows
            .iter()
            .filter_map(|row| match row {
                Item::Row(row) => Some(row),
                _ => None,
            })
            .collect();
        let label = |cell: &Cell| Role::of(&cell.plain());
        let head: Vec<&Cell> = rows
            .first()
            .map_or(Vec::new(), |row| row.cells.iter().collect());
        let across = head.iter().filter(|cell| label(cell).is_some()).count();
        let down = rows
            .iter()
            .filter(|row| row.cells.first().is_some_and(|cell| label(cell).is_some()))
            .count();
        // Names of people below what they did, or behind it.
        let columns = across > 1 && across > down && rows.len() > 1 && {
            let below = rows[1].cells.iter().filter(|cell| label(cell).is_some());
            below.count() < across
        };
        let named = head.iter().position(|cell| is_name_head(&cell.plain()));
        for (index, row) in rows.iter().enumerate() {
            let person = row
                .cells
                .first()
                .and_then(label)
                .filter(|role| role.is_person());
            for (at, cell) in row.cells.iter().enumerate() {
                let above = head.get(at).copied().filter(|_| index > 0);
                let own = label(cell).is_some() && !(columns && index > 0);
                let label = if columns {
                    above.and_then(label)
                } else if person.is_some() && named.is_some() && index > 0 {
                    person.filter(|_| named == Some(at))
                } else {
                    let before = at.checked_sub(1).map(|before| &row.cells[before]);
                    before.and_then(label)
                };
                let day = above.and_then(|cell| Role::of(&cell.plain())) == Some(Role::Date);
                let says = match person {
                    Some(person) if !columns && day => Some(if person.signs_later() {
                        Says::Later
                    } else {
                        Says::This(Role::Date)
                    }),
                    _ => None,
                };
                self.cell(cell, own, label, says, cover, skipped);
            }
        }
    }

    /// `own` is for cells that only name what stands beside them, `says` for those of a known column.
    fn cell(
        &mut self,
        cell: &Cell,
        own: bool,
        label: Option<Role>,
        says: Option<Says>,
        cover: bool,
        skipped: &HashSet<String>,
    ) {
        let lines: Vec<&Paragraph> = cell.items.iter().filter_map(Item::paragraph).collect();
        let texts: Vec<&str> = lines.iter().map(|line| &line.text[..]).collect();
        let whole = |text: &str, says: Option<Says>| {
            let start = text.len() - text.trim_start().len();
            let place = start..start + text.trim().len();
            let unit = Unit {
                text: clean(text),
                found: says.map(|says| (says, place.clone())),
                place,
            };
            let empty = unit.text.is_empty() && says.is_none();
            (!empty).then_some(unit).into_iter().collect::<Vec<_>>()
        };
        let found: Vec<Vec<Unit>> = if own {
            texts.iter().map(|text| whole(text, None)).collect()
        } else if says.is_some() {
            let filled = |(index, text): (usize, &&str)| whole(text, says.filter(|_| index == 0));
            texts.iter().enumerate().map(filled).collect()
        } else {
            units(&texts, label)
        };
        for (line, units) in lines.into_iter().zip(found) {
            self.line(line, units, cover);
        }
        let inside: Vec<Item> = cell
            .items
            .iter()
            .filter(|item| matches!(item, Item::Table(_)))
            .cloned()
            .collect();
        self.items(&inside, cover, skipped);
    }
}

fn is_page_number(text: &str) -> bool {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:trang|page)?\s*\d{1,4}(?:\s*(?:/|of|trên)\s*\d{1,4})?$").unwrap()
    });
    NUMBER.is_match(text)
}

/// What two codes have in common when only their numbers differ: "GP-YC-xxx.docx" and "GP-YC-12.docx".
fn shape(code: &str) -> Option<String> {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\d]+").unwrap());
    let code = code.to_lowercase();
    let is_number = |word: &str| {
        word.chars().all(|char| char.is_ascii_digit()) || word.chars().all(|char| char == 'x')
    };
    let words: Vec<&str> = WORDS
        .find_iter(&code)
        .map(|word| {
            if is_number(word.as_str()) {
                "#"
            } else {
                word.as_str()
            }
        })
        .collect();
    let numbers = words.iter().filter(|word| **word == "#").count();
    let is = numbers > 0 && words.len() > numbers && !code.contains(' ');
    is.then(|| words.join("-"))
}

fn is_name_head(text: &str) -> bool {
    matches!(
        &loose(text)[..],
        "họ tên" | "họ và tên" | "tên" | "name" | "full name" | "người thực hiện"
    )
}

/// Names stand on a cover without a label. The largest letters tell what they are.
fn guess(lines: &mut [Line]) {
    let known = |lines: &[Line], role: Role| {
        let mut places = lines.iter().flat_map(|line| &line.places);
        places.any(|place| place.role() == Some(role))
    };
    /// The largest free text of the cover that fits, as line and place.
    fn largest(lines: &[Line], fits: impl Fn(&Line, &str) -> bool) -> Option<(usize, usize)> {
        let mut best: Option<((usize, usize), (f32, usize))> = None;
        for (index, line) in lines.iter().enumerate().filter(|(_, line)| line.cover) {
            for (at, place) in line.places.iter().enumerate() {
                let text = line.part(place);
                if place.says.is_some() || is_ornament(&text) || !fits(line, &text) {
                    continue;
                }
                let weight = (line.size, text.chars().count());
                if best.is_none_or(|(_, other)| weight > other) {
                    best = Some(((index, at), weight));
                }
            }
        }
        best.map(|(place, _)| place)
    }
    if !known(lines, Role::Title) {
        // Nothing else of a cover is as large, whatever its words are.
        let unnamed = |line: &Line, text: &str| {
            line.size > LARGE && !is_company(text) && !is_project(text) && !is_blank(text)
        };
        let named = largest(lines, |_, text| is_title(text));
        if let Some((line, place)) = named.or_else(|| largest(lines, unnamed)) {
            lines[line].places[place].says = Some(Says::This(Role::Title));
        }
    }
    let title = lines.iter().position(|line| {
        let mut places = line.places.iter();
        line.cover && places.any(|place| place.role() == Some(Role::Title))
    });
    if !known(lines, Role::Project) {
        let named = largest(lines, |_, text| is_project(text) && !text.ends_with('.'));
        // Below the title, in letters that are nearly as large.
        let near = |lines: &[Line]| {
            let title = title?;
            let least = lines[title].size * 0.7;
            let mut around: Vec<usize> = (0..lines.len()).filter(|&index| index != title).collect();
            around.retain(|&index| lines[index].cover && lines[index].size >= least);
            around.retain(|&index| {
                let text = clean(&lines[index].text);
                lines[index].places.iter().all(|place| place.says.is_none())
                    && lines[index].size > LARGE
                    && !is_company(&text)
                    && !is_ornament(&text)
                    && !is_blank(&text)
            });
            let index = around
                .into_iter()
                .min_by_key(|&index| index.abs_diff(title))?;
            Some((index, 0))
        };
        if let Some((line, place)) = named.or_else(|| near(lines)) {
            lines[line].places[place].says = Some(Says::This(Role::Project));
        }
    }
    spread(lines);
}

/// Names that are found once are found everywhere, such as the project in the header.
fn spread(lines: &mut [Line]) {
    const NAMES: [Role; 5] = [
        Role::Title,
        Role::Project,
        Role::Customer,
        Role::Code,
        Role::ProjectCode,
    ];
    let mut names: Vec<(Role, String, String)> = Vec::new();
    let mut shapes: Vec<(Role, String)> = Vec::new();
    for line in lines.iter() {
        for place in &line.places {
            let text = line.part(place);
            if let Some(role @ (Role::Code | Role::ProjectCode)) = place.role() {
                shapes.extend(shape(&text).map(|shape| (role, shape)));
            }
            if let Some(role) = place.role().filter(|role| NAMES.contains(role))
                && text.chars().count() > 3
                && !is_blank(&text)
            {
                names.push((role, core(&text), text.to_lowercase()));
            }
        }
    }
    for line in lines.iter_mut() {
        for index in 0..line.places.len() {
            let place = &line.places[index];
            if place.says.is_some() {
                continue;
            }
            let text = line.part(place);
            let same = names.iter().find(|(_, name, _)| *name == core(&text));
            // Headers often have the short name of a project.
            let part = || {
                let long = text.chars().count() >= SHORTEST_PART;
                let words = |name: &str| format!(" {} ", loose(name));
                let part = words(&text);
                names.iter().find(|(role, _, name)| {
                    let has_parts = matches!(role, Role::Project | Role::Customer);
                    long && has_parts && words(name).contains(&part)
                })
            };
            if let Some((role, ..)) = same.or_else(part) {
                line.places[index].says = Some(Says::This(*role));
                continue;
            }
            // The number in a header is often still that of another document.
            let code = shape(&text).and_then(|own| {
                let like = shapes.iter().find(|(_, shape)| *shape == own);
                like.map(|(role, _)| *role)
            });
            if let Some(role) = code {
                line.places[index].says = Some(Says::This(role));
                continue;
            }
            let inside = names.iter().find_map(|(role, _, name)| {
                let long = name.chars().count() >= SHORTEST_NAME;
                let at = long
                    .then(|| within(&line.text, &place.range, name))
                    .flatten()?;
                Some((*role, at))
            });
            if let Some((role, range)) = inside {
                line.places[index].says = Some(Says::This(role));
                line.places[index].range = range;
            }
        }
    }
}

/// Where a name in small letters stands in a part of a text, whatever its letters are there.
fn within(text: &str, part: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let starts = text[part.clone()].char_indices();
    starts
        .map(|(start, _)| part.start + start)
        .find_map(|start| {
            let mut rest = name.chars();
            let mut end = start;
            for char in text[start..part.end].chars() {
                let mut lower = char.to_lowercase();
                if !lower.all(|char| rest.next() == Some(char)) {
                    return None;
                }
                end += char.len_utf8();
                if rest.as_str().is_empty() {
                    return Some(start..end);
                }
            }
            None
        })
}

/// Leaves everything out that is not made to be replaced: names in brackets, and days with dots for the numbers.
pub fn keep_blanks(lines: &mut Vec<Line>) {
    for line in lines.iter_mut() {
        let text = &line.text;
        line.places.retain(|place| {
            let text = &text[place.range.clone()];
            let day = place.role() == Some(Role::Date)
                && !text.contains(|char: char| char.is_ascii_digit());
            place.says.is_some() && (day || is_blank(&clean(text)))
        });
    }
    lines.retain(|line| !line.places.is_empty());
}

/// Lets the user have the last word.
pub fn choose(lines: &mut [Line], choices: &BTreeMap<String, Choice>) {
    for place in lines.iter_mut().flat_map(|line| &mut line.places) {
        match choices.get(&place.id) {
            Some(Choice::Keep) => place.says = None,
            Some(Choice::Role(role)) => place.says = Some(Says::This(*role)),
            Some(Choice::Text(text)) => {
                place.says = None;
                place.own = Some(text.clone());
            }
            None => {}
        }
    }
}

/// Writes the facts of a document into the file. Returns where everything stands now, for every paragraph.
pub fn fill(file: &mut DocxFile, lines: &[Line], facts: &Facts) -> HashMap<String, Vec<Mark>> {
    let mut all = HashMap::new();
    for line in lines {
        let node = file.nodes[&line.id];
        let dom = &mut file.package.dom;
        let mut marks = Vec::new();
        let mut changes = Vec::new();
        let mut moved = 0isize;
        for place in &line.places {
            let old = &line.text[place.range.clone()];
            let value = place.role().and_then(|role| facts.value(role));
            let new = match (&place.own, place.says) {
                (Some(own), _) => Some(own.clone()),
                (None, Some(says)) => written(says, old, value, facts.today),
                (None, None) => None,
            };
            let start = place.range.start.strict_add_signed(moved);
            let mut length = old.len();
            if let Some(new) = new {
                // A value right behind its label needs a space.
                let glued = old.is_empty() && line.text[..place.range.start].ends_with(':');
                let new = if glued { format!(" {new}") } else { new };
                moved += new.len() as isize - old.len() as isize;
                length = new.len();
                changes.push((place.range.clone(), new));
            }
            marks.push(Mark {
                place: place.id.clone(),
                range: start..start + length,
                role: place.role(),
                missing: value.is_none() && place.role().is_some_and(|role| role != Role::Date),
            });
        }
        for (range, new) in changes.into_iter().rev() {
            if is_blank(&clean(&line.text[range.clone()])) {
                forget_guidance(dom, node, &range);
            }
            replace_range(dom, node, range.start, range.end, &new);
        }
        all.insert(line.id.clone(), marks);
    }
    all
}

/// Places that wait for a text are marked with colours. The text itself is not.
fn forget_guidance(dom: &mut Dom, paragraph: Node, range: &Range<usize>) {
    if range.is_empty() {
        return;
    }
    let all = read_text(dom, paragraph).len();
    for run in dom.find(paragraph, &["r"]) {
        let Some(format) = dom.child(run, "rPr") else {
            continue;
        };
        unset(dom, format, &["highlight"]);
        let color = dom.value(format, &["color"]).unwrap_or_default();
        let guides = matches!(
            &color.to_ascii_uppercase()[..],
            "0000FF" | "FF0000" | "0070C0" | "00B0F0" | "C00000"
        );
        if guides && dom.child(format, "i").is_some() && range.len() == all {
            unset(dom, format, &["color", "i", "iCs"]);
        }
    }
}
