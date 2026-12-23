//! Compares formulas and merged cells of a sample with those of its refilled template.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use regex::Regex;

use super::{
    formula::{MAX_ROW, Token, edit, tokens},
    layout::{Layout, Path, Place, Plan, SheetPlan, same_name},
    read::place_of,
};
use crate::{
    labels::Issue,
    model::{Cell, Item, Outline, Paragraph, Row, loose, shorten},
};

/// More messages of one kind would not help.
const MOST: usize = 5;

/// `dropped` are the items of the sample that were left out, `pairs` the ids of rows with the same text.
pub fn compare(
    before: &Outline,
    after: &Outline,
    dropped: &HashSet<&str>,
    pairs: &[(&str, &str)],
) -> Vec<Issue> {
    let plan = plan(before, after, dropped);
    let (old, new) = (rows(before), rows(after));
    let ends = ends(after);
    let mut issues = Vec::new();
    let mut changed = Vec::new();
    let mut merges = Vec::new();
    for (a, b) in pairs {
        let (Some(a), Some(b)) = (old.get(a), new.get(b)) else {
            continue;
        };
        for (a, b) in a.cells.iter().zip(&b.cells) {
            if (a.columns, a.rows) != (b.columns, b.rows) {
                merges.push(a.id.as_str());
            }
            let (Some(formula), Some(filled)) = (formula(a), formula(b)) else {
                continue;
            };
            let sheet = place_of(&b.id).0;
            let place = Place {
                sheet,
                path: &[],
                row: None,
            };
            let expected = edit(formula, |reference| plan.translate(reference, place));
            if filled.contains("#REF!") && !formula.contains("#REF!") {
                let message = format!(
                    "Công thức ở {} (={}) dùng tới dòng hoặc trang tính đã bị bỏ đi. Hãy giữ lại phần đó, hoặc gán cả ô là một trường.",
                    a.id,
                    shorten(formula, 90)
                );
                issues.push(Issue::error(Some(&a.id), message));
            } else if shown_texts(&expected) != shown_texts(filled) {
                let message = format!(
                    "Công thức ở {} (={}) chứa sẵn chữ khác với bản mẫu của phần lặp, nên dòng nào cũng sẽ hiện chữ của bản mẫu. Hãy gán cả ô của bản mẫu là một trường.",
                    a.id,
                    shorten(formula, 90)
                );
                issues.push(Issue::error(Some(&a.id), message));
            } else if simple(&expected, sheet, &ends) != simple(filled, sheet, &ends) {
                changed.push((&a.id, expected, filled));
            }
        }
    }
    issues.truncate(MOST);
    for (id, expected, filled) in changed.iter().take(MOST) {
        let message = format!(
            "Công thức ở {id} khác với bản mẫu của phần lặp: ={} sẽ thành ={}.",
            shorten(expected, 90),
            shorten(filled, 90)
        );
        issues.push(Issue::warning(Some(id), message));
    }
    if !merges.is_empty() {
        let more = if merges.len() > MOST { "…" } else { "" };
        let message = format!(
            "Cách gộp ô ở {}{more} không giống hệt bản gốc khi điền lại nội dung cũ.",
            merges[..merges.len().min(MOST)].join(", ")
        );
        issues.push(Issue::warning(Some(merges[0]), message));
    }
    issues
}

/// Cells that show the same date or number in another way, because the refilled ones have the format of the example.
/// None if the rows differ in something else.
pub fn reformatted<'o>(a: &'o Item, b: &'o Item) -> Option<Vec<(&'o Paragraph, &'o Paragraph)>> {
    let (Item::Row(a), Item::Row(b)) = (a, b) else {
        return None;
    };
    let mut out = Vec::new();
    let length = a.cells.len().max(b.cells.len());
    for index in 0..length {
        let [a, b] = [a, b].map(|row| row.cells.get(index)?.items.first()?.paragraph());
        let same = |a: &Paragraph, b: &Paragraph| loose(&a.plain()) == loose(&b.plain());
        match (a, b) {
            (Some(a), Some(b)) if same(a, b) => {}
            (Some(a), Some(b)) => {
                let format = b.format.as_ref()?;
                let shown = format.read(&a.text).map(|number| format.show(number));
                if shown.as_ref() != Some(&b.text) {
                    return None;
                }
                out.push((a, b));
            }
            (Some(cell), None) | (None, Some(cell)) if cell.is_blank() => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Where rows and sheets would be if only the dropped ones were missing.
fn plan(before: &Outline, after: &Outline, dropped: &HashSet<&str>) -> Plan {
    let mut plan = Plan::default();
    let mut names = sheets(after).into_iter().filter_map(tab);
    for sheet in sheets(before) {
        let Item::Table(table) = sheet else { continue };
        if dropped.contains(sheet.id()) {
            continue;
        }
        let (Some(source), Some(name)) = (tab(sheet), names.next()) else {
            continue;
        };
        let gone = table.rows.iter().filter(|row| dropped.contains(row.id()));
        let gone = gone.filter_map(|row| place_of(row.id()).1.parse::<u32>().ok());
        plan.sheets.push(SheetPlan {
            source: source.into(),
            name: name.into(),
            path: Path::new(),
            layout: Layout::without(gone.map(|row| (row, row))),
        });
    }
    plan
}

fn sheets(outline: &Outline) -> Vec<&Item> {
    outline.parts.iter().flat_map(|part| &part.items).collect()
}

fn tab(sheet: &Item) -> Option<&str> {
    let Item::Table(table) = sheet else {
        return None;
    };
    Some(&table.rows.first()?.paragraph()?.text)
}

fn rows(outline: &Outline) -> HashMap<&str, &Row> {
    let mut out = HashMap::new();
    for sheet in sheets(outline) {
        let Item::Table(table) = sheet else { continue };
        out.extend(table.rows.iter().filter_map(|row| match row {
            Item::Row(row) => Some((row.id.as_str(), row)),
            _ => None,
        }));
    }
    out
}

fn formula(cell: &Cell) -> Option<&str> {
    let paragraph: &Paragraph = cell.items.first()?.paragraph()?;
    paragraph.formula.as_deref()
}

/// Texts that the cell shows as they are.
fn shown_texts(formula: &str) -> Vec<&str> {
    if !formula.to_uppercase().contains("HYPERLINK(") {
        return Vec::new();
    }
    let texts = tokens(formula).into_iter().filter_map(|token| match token {
        Token::Quoted(text) if !text.starts_with('#') => Some(text),
        _ => None,
    });
    texts.collect()
}

/// Name and last row of every sheet.
fn ends(outline: &Outline) -> Vec<(&str, u32)> {
    let mut out = Vec::new();
    for sheet in sheets(outline) {
        if let (Item::Table(table), Some(name)) = (sheet, tab(sheet)) {
            let last = table.rows.last().map_or("", |row| place_of(row.id()).1);
            out.push((name, last.parse().unwrap_or(0)));
        }
    }
    out
}

/// Formulas that only differ in what is left out here give the same result.
fn simple(formula: &str, sheet: usize, ends: &[(&str, u32)]) -> String {
    let same = edit(formula, |mut reference| {
        let end = match &reference.sheet {
            None => ends.get(sheet),
            Some(name) => ends.iter().find(|(other, _)| same_name(other, name)),
        };
        let to = reference.to.as_mut().and_then(|corner| corner.row.as_mut());
        // Ranges often reach far below the last row, to have room for more.
        if let (Some(to), Some(&(_, end))) = (to, end)
            && to.at >= end
        {
            to.at = MAX_ROW;
        }
        Some(reference)
    });
    // Tables on copied sheets have other names.
    static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w.\\]+\[").unwrap());
    let same = TABLE.replace_all(&same, "[");
    same.chars()
        .filter(|char| *char != '$' && !char.is_whitespace())
        .collect()
}
