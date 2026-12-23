//! Helpers shared by the tests of Word and Excel templates.
#![allow(dead_code)]

use std::io::{Cursor, Read};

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

/// Text of every part without XML tags, for finding what is not visible in the document.
pub fn hidden_text(file: &[u8]) -> String {
    let tags = regex::Regex::new("<[^>]*>").unwrap();
    let names = part_names(file)
        .into_iter()
        .filter(|name| name.ends_with(".xml") || name.ends_with(".rels"));
    names
        .map(|name| tags.replace_all(&part(file, &name), "").into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}
