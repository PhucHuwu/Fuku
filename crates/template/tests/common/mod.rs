//! Helpers shared by the tests of Word and Excel templates.
#![allow(dead_code)]

use std::io::{Cursor, Read, Write};

use fuku_template::{CheckResult, Data, Item, Labels, Success, check_labels, read_outline};

pub fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// Hand-written correct labels of a sample.
pub fn labels(sample: &str) -> Labels {
    let name = sample.rsplit_once('.').unwrap().0;
    serde_json::from_slice(&fixture(&format!("{name}.labels.json"))).unwrap()
}

pub fn check(sample: &str, labels: &Labels) -> CheckResult {
    check_labels(&fixture(sample), labels).unwrap()
}

/// Builds the template of a sample with its correct labels.
pub fn build(sample: &str) -> Success {
    let result = check(sample, &labels(sample));
    let errors = messages(&result);
    result.success.unwrap_or_else(|| panic!("{errors}"))
}

/// All errors, one per line.
pub fn messages(result: &CheckResult) -> String {
    result
        .errors()
        .map(|issue| issue.message.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Removes fields that no label uses any more.
pub fn drop_unused_fields(labels: &mut Labels) {
    let used: Vec<String> = labels
        .blocks
        .iter()
        .map(|block| block.text.clone())
        .chain(
            labels
                .contents
                .iter()
                .map(|content| format!("{{{{{}}}}}", content.field)),
        )
        .collect();
    labels.fields.retain(|field| {
        let tag = format!("{{{{{}}}}}", field.name);
        field.everywhere.is_some() || used.iter().any(|text| text.contains(&tag))
    });
}

pub fn data(json: serde_json::Value) -> Data {
    serde_json::from_value(json).unwrap()
}

/// All text of a file, one line per paragraph or table row.
pub fn lines_of(file: &[u8]) -> Vec<String> {
    let mut lines = Vec::new();
    for item in read_outline(file)
        .unwrap()
        .parts
        .iter()
        .flat_map(|part| &part.items)
    {
        match item {
            Item::Table(table) => lines.extend(
                table
                    .rows
                    .iter()
                    .filter(|row| !row.is_blank())
                    .map(Item::plain),
            ),
            _ if item.is_blank() => {}
            _ => lines.push(item.plain()),
        }
    }
    lines
}

pub fn part_names(file: &[u8]) -> Vec<String> {
    let archive = zip::ZipArchive::new(Cursor::new(file)).unwrap();
    archive
        .file_names()
        .map(|name| name.unwrap().to_string())
        .collect()
}

pub fn part(file: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// Changes the XML of one part, to make files that Office programs would write but the generated samples lack.
pub fn edit_part(file: &[u8], name: &str, change: impl Fn(String) -> String) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for other in part_names(file) {
        let mut archive = zip::ZipArchive::new(Cursor::new(file)).unwrap();
        let mut data = Vec::new();
        let mut entry = archive.by_name(&other).unwrap();
        entry.read_to_end(&mut data).unwrap();
        if other == name {
            let old = String::from_utf8(data).unwrap();
            let new = change(old.clone());
            assert_ne!(old, new, "nothing changed in {name}");
            data = new.into_bytes();
        }
        let options = zip::write::SimpleFileOptions::default();
        out.start_file(other, options).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

pub fn add_part(file: &[u8], name: &str, content: &str) -> Vec<u8> {
    let mut out = zip::ZipWriter::new_append(Cursor::new(file.to_vec())).unwrap();
    let options = zip::write::SimpleFileOptions::default();
    out.start_file(name, options).unwrap();
    out.write_all(content.as_bytes()).unwrap();
    out.finish().unwrap().into_inner()
}

/// Text and attributes of every part, for finding what is not visible in the document.
pub fn hidden_text(file: &[u8]) -> String {
    let tags = regex::Regex::new("<[^>]*>").unwrap();
    let values = regex::Regex::new(r#"="([^"]*)""#).unwrap();
    let mut out = String::new();
    for name in part_names(file) {
        if !name.ends_with(".xml") && !name.ends_with(".rels") {
            continue;
        }
        let xml = part(file, &name);
        out.push_str(&tags.replace_all(&xml, ""));
        for value in values.captures_iter(&xml) {
            out.push('\n');
            out.push_str(&value[1]);
        }
        out.push('\n');
    }
    out
}
