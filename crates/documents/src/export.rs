//! Fills the template with what has been written so far.

use std::collections::BTreeMap;

use fuku_template::{Data, FieldType, TemplateError, Value, render};

use crate::{
    content::blocks,
    pack::Pack,
    project::{Entry, Project, Target, Text, ids},
};

const NOT_WRITTEN: &str = "[Chưa viết]";
const NO_SOURCE: &str = "Giả định, cần xác nhận";

/// Creates the Word file.
pub fn export(project: &Project, pack: &Pack) -> Result<Vec<u8>, TemplateError> {
    render(&pack.template, &data(project, pack))
}

pub(crate) fn data(project: &Project, pack: &Pack) -> Data {
    let spec = &pack.spec;
    let mut data = Data::new();
    data.insert(spec.project_name.clone(), project.name.clone().into());
    for field in &spec.info {
        data.insert(field.clone(), info(project, field).into());
    }

    let history = &spec.history;
    let mut first: Data = history
        .copies
        .iter()
        .map(|(column, field)| (column.clone(), info(project, field).into()))
        .collect();
    first.insert(history.note.clone(), "Tạo mới".into());
    data.insert(history.repeat.clone(), Value::List(vec![first]));
    let references = &spec.references;
    let sources = project.all_sources();
    let rows = sources.iter().map(|source| {
        Data::from([
            (references.code.clone(), source.id.as_str().into()),
            (references.name.clone(), source.name.as_str().into()),
        ])
    });
    data.insert(references.repeat.clone(), Value::List(rows.collect()));

    let (mut units, mut open) = (BTreeMap::new(), Vec::new());
    for target in project.targets(pack) {
        let entry = section(project, pack, &target, &mut open);
        if target.planned.is_some() {
            units.insert(target.id, entry);
        } else {
            data.extend(entry);
        }
    }
    let spec_units = &spec.units;
    let groups = project.outline.iter().flat_map(|outline| &outline.groups);
    let groups = groups.map(|group| {
        let items = group.items.iter().filter_map(|item| units.remove(&item.id));
        Data::from([
            (spec_units.group_title.clone(), group.title.as_str().into()),
            (spec_units.repeat.clone(), Value::List(items.collect())),
        ])
    });
    data.insert(spec_units.group.clone(), Value::List(groups.collect()));

    if open.is_empty() {
        open.push(("–".into(), "Không có".into()));
    }
    let points = &spec.open_points;
    let rows = open.into_iter().map(|(section, text): (String, String)| {
        Data::from([
            (points.section.clone(), section.into()),
            (points.text.clone(), text.into()),
        ])
    });
    data.insert(points.repeat.clone(), Value::List(rows.collect()));
    data
}

fn info(project: &Project, field: &str) -> String {
    project.info.get(field).cloned().unwrap_or_default()
}

/// The values of one section. Collects what still has to be confirmed.
fn section(
    project: &Project,
    pack: &Pack,
    target: &Target,
    open: &mut Vec<(String, String)>,
) -> Data {
    let written = project.sections.get(&target.id);
    let name = match &target.planned {
        Some(planned) => planned.id.clone(),
        None => target.title.clone(),
    };
    if let Some(section) = written {
        open.extend(
            section
                .assumptions
                .iter()
                .map(|text| (name.clone(), text.clone())),
        );
    }
    let empty = Entry::new();
    let content = written.map_or(&empty, |section| &section.content);
    let mut data = Data::new();
    for field in &target.shape.fields {
        let text = match content.get(&field.name) {
            Some(text) => text.as_text(),
            None => NOT_WRITTEN,
        };
        data.insert(field.name.clone(), value(pack, &field.name, text));
    }
    for table in &target.shape.tables {
        let mut rows = Vec::new();
        for row in content.get(&table.name).map_or(&[][..], Text::as_rows) {
            let mut cells = Data::new();
            for column in &table.columns {
                let text = row.get(&column.name).map_or("", Text::as_text);
                let text = if table.citations.as_ref() == Some(&column.name) {
                    let sources = ids(text);
                    if sources.is_empty() {
                        open.push(unconfirmed(row, &table.code, &table.columns, &name));
                    }
                    citation(&sources)
                } else {
                    text.into()
                };
                cells.insert(column.name.clone(), value(pack, &column.name, &text));
            }
            rows.push(cells);
        }
        if rows.is_empty() {
            let text = if written.is_some() {
                "–"
            } else {
                NOT_WRITTEN
            };
            let columns = table.columns.iter();
            rows.push(
                columns
                    .map(|column| (column.name.clone(), text.into()))
                    .collect(),
            );
        }
        data.insert(table.name.clone(), Value::List(rows));
    }
    if let Some(planned) = &target.planned {
        let units = &pack.spec.units;
        data.insert(units.code.clone(), planned.id.as_str().into());
        data.insert(units.name.clone(), planned.title.as_str().into());
        let text = match written {
            Some(section) => citation(&section.sources),
            None => NOT_WRITTEN.into(),
        };
        data.insert(units.citations.clone(), text.into());
    }
    data
}

/// A requirement without a source: its id, and the longest cell, which is the requirement itself.
fn unconfirmed(
    row: &Entry,
    code: &Option<String>,
    columns: &[crate::FieldView],
    section: &str,
) -> (String, String) {
    let id = code.as_ref().and_then(|code| row.get(code));
    let texts = columns.iter().filter_map(|column| row.get(&column.name));
    let text = texts
        .map(Text::as_text)
        .max_by_key(|text| text.chars().count());
    (
        id.map_or(section, Text::as_text).into(),
        text.unwrap_or_default().into(),
    )
}

fn value(pack: &Pack, field: &str, text: &str) -> Value {
    let fields = &pack.template.manifest.fields;
    let long =
        |info: &fuku_template::FieldInfo| info.name == field && info.kind == FieldType::Content;
    if fields.iter().any(long) {
        Value::Content(blocks(text))
    } else {
        text.into()
    }
}

/// Such as "TL1 đoạn 3, 4; HD đoạn 1".
pub(crate) fn citation(sources: &[String]) -> String {
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    for id in sources {
        let Some((source, number)) = id.split_once('.') else {
            continue;
        };
        match found.iter_mut().find(|(name, _)| *name == source) {
            Some((_, numbers)) => numbers.push(number),
            None => found.push((source, vec![number])),
        }
    }
    if found.is_empty() {
        return NO_SOURCE.into();
    }
    let texts = found.into_iter().map(|(source, mut numbers)| {
        numbers.sort_by_key(|number| number.parse::<u32>().unwrap_or(u32::MAX));
        format!("{source} đoạn {}", numbers.join(", "))
    });
    texts.collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_are_readable() {
        let sources = ["TL1.12", "HD.1", "TL1.3"].map(String::from);
        assert_eq!(citation(&sources), "TL1 đoạn 3, 12; HD đoạn 1");
        assert_eq!(citation(&[]), NO_SOURCE);
    }
}
