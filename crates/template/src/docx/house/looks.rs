//! How the texts and the tables of the sample look.

use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

use regex::Regex;

use super::{roles::is_blank, start::Heading};
use crate::{
    docx::{
        ink::{Sheet, on},
        order::unset,
        read::DocxFile,
        text::main_run,
    },
    model::{Fixed, Item, ListKind, Paragraph, Table, paragraphs},
    ooxml::dom::{Dom, Node},
};

/// One long paragraph says no more about a document than several short ones. In characters.
const HEAVIEST: usize = 300;

/// Paragraphs that look alike all over a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Heading(u8),
    Text,
    /// With its level, from 0.
    Bullet(u8),
    Number(u8),
    /// Of a picture or a table.
    Caption,
    Picture,
    /// The name of a table, in a row above those of its columns.
    Title,
    /// The names of the columns.
    Head,
    Cell,
}

/// The formatting of a paragraph and of its text, ready to be copied.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub paragraph: Option<Node>,
    pub run: Option<Node>,
}

pub struct TableLook {
    /// The properties of the table, of the cell with its name, of one with the name of a column and of one below.
    pub table: Node,
    pub title: Option<Node>,
    pub head: Option<Node>,
    pub cell: Option<Node>,
    /// Whether the names of the columns are bold.
    pub bold: bool,
    /// What the style of the table says about its first row.
    pub first: Option<Node>,
}

#[derive(Default)]
pub struct Looks {
    all: HashMap<Kind, Look>,
    pub table: Option<TableLook>,
    /// Typed in place of bullets, for every level.
    pub signs: Vec<Option<String>>,
}

/// How often every look of a kind occurs.
#[derive(Default)]
struct Tally(BTreeMap<Kind, BTreeMap<String, (usize, Look)>>);

impl Tally {
    fn add(&mut self, dom: &mut Dom, kind: Kind, paragraph: Node, weight: usize) {
        let look = look(dom, kind, paragraph);
        let key = [look.paragraph, look.run].map(|node| node.map(|node| dom.serialize(node)));
        let looks = self.0.entry(kind).or_default();
        looks.entry(format!("{key:?}")).or_insert((0, look)).0 += weight;
    }

    fn best(self) -> HashMap<Kind, Look> {
        let best = |looks: BTreeMap<String, (usize, Look)>| {
            let most = looks.into_values().max_by_key(|(weight, _)| *weight);
            most.map_or(Look::default(), |(_, look)| look)
        };
        self.0
            .into_iter()
            .map(|(kind, looks)| (kind, best(looks)))
            .collect()
    }
}

/// Copies the formatting that every paragraph of this kind has, without what belongs to a single place.
fn look(dom: &mut Dom, kind: Kind, paragraph: Node) -> Look {
    let run = main_run(dom, paragraph).and_then(|run| dom.child(run, "rPr"));
    let run = run.map(|format| {
        let copy = dom.copy(format);
        clean_run(dom, kind, copy);
        copy
    });
    let paragraph = dom.child(paragraph, "pPr").map(|format| {
        let copy = dom.copy(format);
        let mut single = vec![
            "keepNext",
            "keepLines",
            "pageBreakBefore",
            "framePr",
            "divId",
            "cnfStyle",
            "sectPr",
            "pPrChange",
        ];
        if !matches!(kind, Kind::Heading(_) | Kind::Bullet(_) | Kind::Number(_)) {
            single.extend(["numPr", "outlineLvl", "tabs"]);
        }
        unset(dom, copy, &single);
        if let Some(mark) = dom.child(copy, "rPr") {
            clean_run(dom, kind, mark);
        }
        copy
    });
    Look { paragraph, run }
}

fn clean_run(dom: &mut Dom, kind: Kind, format: Node) {
    const SINGLE: [&str; 14] = [
        "rStyle",
        "noProof",
        "vanish",
        "webHidden",
        "highlight",
        "effect",
        "bdr",
        "shd",
        "vertAlign",
        "em",
        "lang",
        "specVanish",
        "ins",
        "del",
    ];
    unset(dom, format, &SINGLE);
    if !matches!(
        kind,
        Kind::Heading(_) | Kind::Caption | Kind::Title | Kind::Head
    ) {
        // Emphasis belongs to the words of the sample.
        const EMPHASIS: [&str; 9] = [
            "b",
            "bCs",
            "i",
            "iCs",
            "u",
            "strike",
            "dstrike",
            "caps",
            "smallCaps",
        ];
        unset(dom, format, &EMPHASIS);
    }
}

/// A sign that people type in place of a bullet, and how deep it stands.
fn typed_bullet(text: &str) -> Option<(u8, String)> {
    let mut chars = text.trim_start().chars();
    let sign = chars.next()?;
    let level = match sign {
        '-' | '–' | '—' | '•' | '*' | '➢' | '▪' | '●' | '\u{f0b7}' | '\u{f0a7}' => 0,
        '+' | 'o' | '○' => 1,
        _ => return None,
    };
    chars
        .next()
        .is_some_and(char::is_whitespace)
        .then(|| (level, sign.to_string()))
}

fn is_typed_number(text: &str) -> bool {
    static NUMBER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*(?:\d{1,2}|[a-z])[.)]\s+\S").unwrap());
    NUMBER.is_match(text)
}

/// Such as "Hình 3. ...".
pub fn is_caption(text: &str) -> bool {
    static CAPTION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^\s*(?:hình|bảng|biểu đồ|sơ đồ|figure|table|chart)\s*\d+(?:[.-]\d+)*\s*[.:–-]?",
        )
        .unwrap()
    });
    CAPTION.is_match(text) && text.chars().count() < 200
}

impl Looks {
    pub fn get(&self, kind: Kind) -> Option<Look> {
        self.all.get(&kind).copied()
    }

    /// Reads the content of the sample. Its tables can also be those before the content.
    pub fn read(file: &mut DocxFile, sheet: &Sheet, begin: usize, headings: &[Heading]) -> Self {
        let items = file.outline.parts[0].items.clone();
        let mut tally = Tally::default();
        let mut signs: Vec<Option<String>> = vec![None; 2];
        for (index, item) in items.iter().enumerate().skip(begin) {
            let Item::Paragraph(line) = item else {
                continue;
            };
            let node = file.nodes[&line.id];
            let heading = headings.iter().find(|heading| heading.index == index);
            let mut weight = line.text.chars().count().clamp(1, HEAVIEST) * 1000;
            let kind = if let Some(heading) = heading {
                // Some headings are longer than others, but every one counts the same.
                weight = 1;
                Kind::Heading(heading.level)
            } else if line.fixed == Some(Fixed::Image) {
                Kind::Picture
            } else if line.fixed.is_some() || line.is_blank() {
                continue;
            } else if is_caption(&line.text) || line.look.to_lowercase().starts_with("caption") {
                Kind::Caption
            } else if let Some(list) = &line.list {
                let level = list.level as u8;
                match list.kind {
                    ListKind::Bullet => Kind::Bullet(level),
                    ListKind::Number => Kind::Number(level),
                }
            } else if let Some((level, sign)) = typed_bullet(&line.text) {
                signs[level as usize].get_or_insert(sign);
                Kind::Bullet(level)
            } else if is_typed_number(&line.text) {
                continue;
            } else {
                Kind::Text
            };
            if matches!(kind, Kind::Text | Kind::Bullet(_) | Kind::Number(_))
                && is_guidance(&file.package.dom, sheet, node, line)
            {
                weight = weight.div_ceil(1000);
            }
            tally.add(&mut file.package.dom, kind, node, weight);
        }
        let table = tables(file, sheet, &items[begin..], &mut tally)
            .or_else(|| tables(file, sheet, &items[..begin], &mut tally));
        Self {
            all: tally.best(),
            table,
            signs: if signs.iter().any(Option::is_some) {
                signs
            } else {
                Vec::new()
            },
        }
    }
}

/// Advice for whoever fills in a form is not what the text will look like.
fn is_guidance(dom: &Dom, sheet: &Sheet, node: Node, line: &Paragraph) -> bool {
    let places = sheet.run(dom, node, main_run(dom, node));
    is_blank(&line.plain()) || on(dom, &places, "i") || line.bold
}

/// The look of most tables with names of columns.
fn tables(
    file: &mut DocxFile,
    sheet: &Sheet,
    items: &[Item],
    tally: &mut Tally,
) -> Option<TableLook> {
    let dom = &file.package.dom;
    // Each with the number of the row that names the columns.
    type Group<'t> = (usize, Vec<(&'t Table, usize)>);
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for item in items {
        let Item::Table(table) = item else { continue };
        let node = file.nodes[&table.id];
        let at = usize::from(has_title(file, table));
        let (Some(Item::Row(first)), Some(Item::Row(second))) =
            (table.rows.get(at), table.rows.get(at + 1))
        else {
            continue;
        };
        let names = |row: &crate::model::Row| -> Vec<bool> {
            let cells = row.cells.iter().filter(|cell| !cell.is_blank());
            let is = |cell: &crate::model::Cell| {
                let shaded = fill(dom, file.nodes[&cell.id]).is_some();
                let mut lines = paragraphs(&cell.items).into_iter();
                shaded || lines.any(|line| line.bold)
            };
            cells.map(is).collect()
        };
        let head = names(first);
        let styled = at == 0 && has_head_style(dom, sheet, node);
        let is_head = head.len() > 1 && (head.iter().all(|is| *is) || styled);
        let below = names(second);
        if !is_head || (below.len() > 1 && below.iter().all(|is| *is)) {
            continue;
        }
        if !is_ruled(dom, sheet, node) {
            continue;
        }
        let shade = |row: &crate::model::Row| {
            let cell = row.cells.first()?;
            fill(dom, file.nodes[&cell.id])
        };
        // Covers have coloured areas that go on below such a row.
        if shade(first).is_some() && shade(first) == shade(second) {
            continue;
        }
        let shade = shade(first);
        let style = dom.value(node, &["tblPr", "tblStyle"]);
        let key = format!("{style:?} {shade:?}");
        let group = groups.entry(key).or_default();
        group.0 += table.rows.len().min(10);
        group.1.push((table, at));
    }
    let titled = |tables: &[(&Table, usize)]| {
        let found = tables.iter().find(|(_, at)| *at > 0);
        found.map(|(table, _)| (*table).clone())
    };
    let any = groups.values().find_map(|(_, tables)| titled(tables));
    let (_, (_, group)) = groups.into_iter().max_by_key(|(_, (rows, _))| *rows)?;
    let title = titled(&group).or(any);
    let group: Vec<(Table, usize)> = group
        .into_iter()
        .map(|(table, at)| (table.clone(), at))
        .collect();
    let cells = |table: &Table, rows: std::ops::Range<usize>| -> Vec<Paragraph> {
        let rows = table.rows.iter().skip(rows.start).take(rows.len());
        let lines = rows.flat_map(|row| paragraphs(std::slice::from_ref(row)));
        lines.filter(|line| !line.is_blank()).cloned().collect()
    };
    let mut bold = 0isize;
    for (table, at) in &group {
        let styled = {
            let node = file.nodes[&table.id];
            *at == 0
                && has_head_style(&file.package.dom, sheet, node)
                && head_style(&file.package.dom, sheet, node)
                    .is_some_and(|part| file.package.dom.path(part, &["rPr", "b"]).is_some())
        };
        for line in cells(table, *at..at + 1) {
            bold += if line.bold || styled { 1 } else { -1 };
            let node = file.nodes[&line.id];
            tally.add(&mut file.package.dom, Kind::Head, node, 1);
        }
        for line in cells(table, at + 1..table.rows.len()) {
            let node = file.nodes[&line.id];
            let weight = if line.bold { 1 } else { 1000 };
            tally.add(&mut file.package.dom, Kind::Cell, node, weight);
        }
    }
    if let Some(table) = &title {
        for line in cells(table, 0..1) {
            let node = file.nodes[&line.id];
            tally.add(&mut file.package.dom, Kind::Title, node, 1);
        }
    }
    let (table, at) = group.first()?;
    let cell = |table: &Table, row: usize| {
        let Some(Item::Row(row)) = table.rows.get(row) else {
            return None;
        };
        // The first column may hold labels.
        let cell = row.cells.last()?;
        file.package.dom.child(file.nodes[&cell.id], "tcPr")
    };
    let title = title.and_then(|table| cell(&table, 0));
    let (head, body) = (cell(table, *at), cell(table, at + 1));
    let node = file.nodes[&table.id];
    let first = has_head_style(&file.package.dom, sheet, node)
        .then(|| head_style(&file.package.dom, sheet, node))
        .flatten();
    let dom = &mut file.package.dom;
    let table = dom.child(node, "tblPr")?;
    let table = dom.copy(table);
    unset(
        dom,
        table,
        &[
            "tblpPr",
            "tblOverlap",
            "tblW",
            "tblInd",
            "tblLayout",
            "tblCaption",
            "tblDescription",
            "tblPrChange",
        ],
    );
    const PLACE: [&str; 6] = [
        "cnfStyle",
        "tcW",
        "gridSpan",
        "hMerge",
        "vMerge",
        "tcFitText",
    ];
    let mut copied = |cell: Option<Node>| {
        cell.map(|cell| {
            let copy = dom.copy(cell);
            unset(dom, copy, &PLACE);
            copy
        })
    };
    Some(TableLook {
        table,
        title: copied(title),
        head: copied(head),
        cell: copied(body),
        bold: bold > 0,
        first,
    })
}

/// Whether the first row is a single cell over all columns, such as "Request body".
fn has_title(file: &DocxFile, table: &Table) -> bool {
    let Some(Item::Row(row)) = table.rows.first() else {
        return false;
    };
    let [cell] = &row.cells[..] else {
        return false;
    };
    let span = file
        .package
        .dom
        .value(file.nodes[&cell.id], &["tcPr", "gridSpan"]);
    !cell.is_blank() && span.is_some_and(|span| span.parse().is_ok_and(|count: u32| count > 1))
}

/// Whether something is seen of the table itself. Others only put texts side by side.
fn is_ruled(dom: &Dom, sheet: &Sheet, table: Node) -> bool {
    let drawn = |borders: Node| {
        let sides = dom.children(borders).into_iter();
        let mut kinds = sides.filter_map(|side| dom.attr(side, "val"));
        kinds.any(|kind| !matches!(kind, "nil" | "none"))
    };
    let style = dom.value(table, &["tblPr", "tblStyle"]);
    let mut places = std::iter::once(table).chain(sheet.chain(dom, style));
    let lines = places.find_map(|place| dom.path(place, &["tblPr", "tblBorders"]));
    lines.is_some_and(drawn)
        || dom.find(table, &["tcBorders"]).into_iter().any(drawn)
        || dom
            .find(table, &["tc"])
            .into_iter()
            .any(|cell| fill(dom, cell).is_some())
}

/// The colour behind a cell, if it has one.
pub fn fill(dom: &Dom, cell: Node) -> Option<String> {
    let shade = dom.path(cell, &["tcPr", "shd"])?;
    let color = dom.attr(shade, "fill")?.to_ascii_uppercase();
    (color != "AUTO" && color != "FFFFFF").then_some(color)
}

/// What the style of a table says about its first row.
pub fn head_style(dom: &Dom, sheet: &Sheet, table: Node) -> Option<Node> {
    let style = dom.value(table, &["tblPr", "tblStyle"]);
    sheet.chain(dom, style).into_iter().find_map(|style| {
        let mut parts = dom.children_named(style, "tblStylePr").into_iter();
        parts.find(|&part| dom.attr(part, "type") == Some("firstRow"))
    })
}

/// Whether that applies to this table.
pub fn has_head_style(dom: &Dom, sheet: &Sheet, table: Node) -> bool {
    let wanted = dom.path(table, &["tblPr", "tblLook"]).is_some_and(|look| {
        let bits = dom.attr(look, "val").unwrap_or_default();
        let bits = u32::from_str_radix(bits, 16).unwrap_or(0);
        dom.attr(look, "firstRow")
            .map_or(bits & 0x20 != 0, |on| on == "1")
    });
    wanted && head_style(dom, sheet, table).is_some()
}
