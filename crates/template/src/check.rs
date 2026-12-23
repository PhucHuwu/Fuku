//! Builds a template from a sample and proves that it works: the sample's own content is extracted,
//! filled back in and compared with the original, and the template is searched for leftovers of the old project.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::LazyLock,
};

use regex::Regex;
use serde::Serialize;
use similar::{Algorithm, DiffOp, capture_diff_slices};
use unicode_normalization::UnicodeNormalization;

use crate::{
    compile::{Compiled, FieldInfo, Range, compile},
    format::{build, read_outline, render},
    labels::{Issue, Labels},
    matching::match_outline,
    model::{Fixed, Item, Kind, Outline, Result, Row, clean, loose, paragraphs, shorten},
    ooxml::package::Package,
    segments::{Segment, is_upper, same_ignoring_case, stands_alone},
    template::{Data, Template, Value},
    xlsx,
};

pub struct CheckResult {
    pub outline: Outline,
    pub issues: Vec<Issue>,
    /// Number of instances found for each repeat.
    pub counts: BTreeMap<String, usize>,
    /// Fixed text that will appear in every new document. People should look it over once.
    pub kept: Vec<Kept>,
    /// Only present when there are no errors.
    pub success: Option<Success>,
}

pub struct Success {
    pub template: Template,
    /// Content extracted from the sample.
    pub data: Data,
    /// The template filled with the sample's own content. Should look like the sample.
    pub refilled: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Kept {
    pub id: String,
    pub text: String,
}

impl CheckResult {
    pub fn errors(&self) -> impl Iterator<Item = &Issue> {
        self.issues.iter().filter(|issue| issue.is_error())
    }

    fn failed(&self) -> bool {
        self.errors().next().is_some()
    }
}

/// Fails only when the sample cannot be used at all. Problems with the labels are in `issues`.
pub fn check_labels(sample: &[u8], labels: &Labels) -> Result<CheckResult> {
    let outline = read_outline(sample)?;
    let mut compiled = compile(&outline, labels);
    let kept = kept_text(&outline, &compiled);
    let mut result = CheckResult {
        outline: outline.clone(),
        issues: std::mem::take(&mut compiled.issues),
        counts: BTreeMap::new(),
        kept,
        success: None,
    };
    if compiled.broken {
        return Ok(result);
    }
    let matched = match_outline(&outline, &compiled);
    result.issues.extend(matched.issues);
    result.counts = compiled
        .repeats
        .iter()
        .map(|repeat| repeat.name.clone())
        .zip(matched.counts)
        .collect();
    if result.failed() {
        return Ok(result);
    }
    let (template, losses) = build(sample, outline.kind, &compiled)?;
    result.issues.extend(losses);
    let refilled = render(&template, &matched.data)?;
    let mut expected = outline.clone();
    replace_formulas(&mut expected, &matched.replaced);
    result
        .issues
        .extend(compare(&expected, &read_outline(&refilled)?, &compiled));
    result
        .issues
        .extend(find_leaks(&template, &compiled, &matched.data)?);
    result.issues.extend(find_links(&template, &result.kept)?);
    result.issues.extend(find_suspects(&result.kept));
    result.issues.extend(find_pictures(&outline, &result.kept));
    result.issues.extend(find_upper_case(&matched.data));
    if !result.failed() {
        result.success = Some(Success {
            template,
            data: matched.data,
            refilled,
        });
    }
    Ok(result)
}

/// Cells whose formula gave way to a value are compared by their text.
fn replace_formulas(outline: &mut Outline, replaced: &HashSet<String>) {
    fn visit(items: &mut [Item], replaced: &HashSet<String>) {
        for item in items {
            match item {
                Item::Paragraph(paragraph) if replaced.contains(&paragraph.id) => {
                    (paragraph.fixed, paragraph.formula) = (None, None);
                }
                Item::Paragraph(_) => {}
                Item::Table(table) => visit(&mut table.rows, replaced),
                Item::Row(row) => {
                    let cells = row.cells.iter_mut();
                    cells.for_each(|cell| visit(&mut cell.items, replaced));
                }
            }
        }
    }
    for part in &mut outline.parts {
        visit(&mut part.items, replaced);
    }
}

/// Fixed text that stays in the template, in document order.
fn kept_text(outline: &Outline, compiled: &Compiled) -> Vec<Kept> {
    let mut kept = Vec::new();
    for part in &outline.parts {
        for paragraph in paragraphs(&part.items) {
            let text = match compiled.segments.get(paragraph.id.as_str()) {
                Some(segments) if paragraph.fixed.is_none() => {
                    let fixed = segments.list.iter().any(|segment| matches!(segment, Segment::Text(text) if text.contains(char::is_alphanumeric)));
                    fixed.then(|| segments.show())
                }
                None if paragraph.fixed == Some(Fixed::Image)
                    && is_kept(&paragraph.id, &part.items, compiled) =>
                {
                    Some(paragraph.plain())
                }
                _ => None,
            };
            kept.extend(text.map(|text| Kept {
                id: paragraph.id.clone(),
                text,
            }));
        }
    }
    kept
}

/// Whether an item at the top level of a part stays in the template.
fn is_kept(id: &str, siblings: &[Item], compiled: &Compiled) -> bool {
    let Some(index) = siblings.iter().position(|item| item.id() == id) else {
        return false;
    };
    let inside = |range: &Range| range.contains(siblings, index);
    !compiled.removed.iter().any(inside)
        && !compiled.contents.iter().any(|(_, range)| inside(range))
        && compiled
            .repeats
            .iter()
            .all(|repeat| !inside(&repeat.region) || inside(&repeat.example))
}

struct Line<'o> {
    item: &'o Item,
    id: String,
    key: String,
    text: String,
    look: String,
    /// For rows: all filled cells are bold (true), or none of them (false).
    bold: Option<bool>,
}

/// Compares the sample with the refilled template, line by line.
fn compare(before: &Outline, after: &Outline, compiled: &Compiled) -> Vec<Issue> {
    let mut dropped: HashSet<&str> = compiled.ignored.clone();
    dropped.extend(compiled.removed.iter().flat_map(Range::items).map(Item::id));
    // Pictures inside free-form content are not carried over.
    let contents = compiled
        .contents
        .iter()
        .flat_map(|(_, range)| range.items());
    dropped.extend(
        contents
            .filter(|item| {
                item.paragraph()
                    .is_some_and(|paragraph| paragraph.fixed.is_some())
            })
            .map(Item::id),
    );

    let expected = to_lines(before, &dropped, |id| {
        compiled.field(compiled.segments.get(id)?.only_field()?)
    });
    let actual = to_lines(after, &HashSet::new(), |_| None);
    let mut reformatted = Vec::new();
    let (missing, extra, pairs) = diff(&expected, &actual, |a, b| {
        let found = xlsx::compare::reformatted(a.item, b.item);
        let same = found.is_some();
        reformatted.extend(found.into_iter().flatten());
        same
    });
    let mut issues = Vec::new();
    if let Some((first, _)) = reformatted.first() {
        const SHOWN: usize = 3;
        let shown = reformatted.iter().take(SHOWN);
        let list: Vec<String> = shown
            .map(|(a, b)| format!("{} \"{}\" thành \"{}\"", a.id, a.text, b.text))
            .collect();
        let more = if reformatted.len() > SHOWN { "…" } else { "" };
        let message = format!(
            "Có {} ô viết ngày hoặc số khác với bản mẫu của phần lặp nên sẽ hiện theo bản mẫu: {}{more}. Không cần sửa nhãn.",
            reformatted.len(),
            list.join(", ")
        );
        issues.push(Issue::warning(Some(&first.id), message));
    }
    for (lines, what) in [(missing, "Thiếu"), (extra, "Thừa")] {
        for line in lines.iter().take(8) {
            let id = if what == "Thiếu" {
                format!(" ({})", line.id)
            } else {
                String::new()
            };
            issues.push(Issue::error(
                Some(&line.id),
                format!(
                    "{what} so với bản gốc khi điền lại nội dung cũ: \"{}\"{id}.",
                    shorten(&line.text, 90)
                ),
            ));
        }
        if lines.len() > 8 {
            issues.push(Issue::error(
                None,
                format!(
                    "{what} so với bản gốc khi điền lại nội dung cũ: {} chỗ khác.",
                    lines.len() - 8
                ),
            ));
        }
    }
    for (a, b) in pairs.iter().filter(|(a, b)| a.look != b.look).take(5) {
        issues.push(Issue::warning(
            Some(&a.id),
            format!(
                "{} \"{}\" đổi kiểu trình bày từ \"{}\" sang \"{}\".",
                a.id,
                shorten(&a.text, 50),
                a.look,
                b.look
            ),
        ));
    }
    // A pattern made of fields only matches any row, including a header row that was put into the region by mistake.
    for (a, _) in pairs
        .iter()
        .filter(|(a, b)| a.bold == Some(true) && b.bold == Some(false))
        .take(5)
    {
        let message = format!(
            "Dòng {} \"{}\" in đậm, khác với bản mẫu của phần lặp chứa nó. Nếu đây là dòng tiêu đề hay dòng nhóm, hãy đưa nó ra ngoài vùng lặp. Nếu chỉ là một lần lặp được tô đậm, hãy dùng remove cho riêng dòng này.",
            a.id,
            shorten(&a.text, 60)
        );
        issues.push(Issue::error(Some(&a.id), message));
    }
    if before.kind == Kind::Xlsx {
        let pairs = pairs.iter().map(|(a, b)| (a.id.as_str(), b.id.as_str()));
        issues.extend(xlsx::compare::compare(
            before,
            after,
            &dropped,
            &pairs.collect::<Vec<_>>(),
        ));
    }
    issues
}

fn to_lines<'o, 'f>(
    outline: &'o Outline,
    dropped: &HashSet<&str>,
    picture: impl Fn(&str) -> Option<&'f FieldInfo>,
) -> Vec<Line<'o>> {
    let mut lines = Vec::new();
    for part in &outline.parts {
        // Text boxes are renumbered when a repeat copies them, so they only share a prefix.
        let place = if part.id.starts_with('x') {
            "x"
        } else {
            &part.id
        };
        let rows = part
            .items
            .iter()
            .filter(|item| !dropped.contains(item.id()))
            .flat_map(|item| match item {
                Item::Table(table) => table.rows.as_slice(),
                other => std::slice::from_ref(other),
            });
        for item in rows.filter(|item| !dropped.contains(item.id()) && !item.is_blank()) {
            let field = item
                .paragraph()
                .filter(|paragraph| paragraph.fixed == Some(Fixed::Image))
                .and_then(|paragraph| picture(&paragraph.id));
            let text = field.map_or_else(
                || item.plain().replace('\n', " ⏎ "),
                |field| format!("[Chèn hình: {}]", field.label),
            );
            lines.push(Line {
                item,
                id: item.id().into(),
                key: format!("{place} {}", loose(&text)),
                text,
                look: item
                    .paragraph()
                    .map_or(String::new(), |paragraph| paragraph.look.clone()),
                bold: if let Item::Row(row) = item {
                    weight(row)
                } else {
                    None
                },
            });
        }
    }
    lines
}

fn weight(row: &Row) -> Option<bool> {
    let filled: Vec<bool> = row
        .cells
        .iter()
        .flat_map(|cell| paragraphs(&cell.items))
        .filter(|paragraph| paragraph.fixed.is_none() && !paragraph.is_blank())
        .map(|paragraph| paragraph.bold)
        .collect();
    let first = *filled.first()?;
    filled.iter().all(|&bold| bold == first).then_some(first)
}

type Diff<'l, 'o> = (
    Vec<&'l Line<'o>>,
    Vec<&'l Line<'o>>,
    Vec<(&'l Line<'o>, &'l Line<'o>)>,
);

/// Lines only in `a`, lines only in `b`, and pairs of equal lines. `same` decides about lines with different texts.
fn diff<'l, 'o>(
    a: &'l [Line<'o>],
    b: &'l [Line<'o>],
    mut same: impl FnMut(&Line<'o>, &Line<'o>) -> bool,
) -> Diff<'l, 'o> {
    let keys = |lines: &'l [Line<'o>]| {
        lines
            .iter()
            .map(|line| line.key.as_str())
            .collect::<Vec<_>>()
    };
    let (mut missing, mut extra, mut pairs) = (Vec::new(), Vec::new(), Vec::new());
    for change in capture_diff_slices(Algorithm::Myers, &keys(a), &keys(b)) {
        let (left, right) = (&a[change.old_range()], &b[change.new_range()]);
        if matches!(change, DiffOp::Equal { .. }) {
            pairs.extend(left.iter().zip(right));
        } else if left.len() == right.len() {
            for (left, right) in left.iter().zip(right) {
                if same(left, right) {
                    pairs.push((left, right));
                } else {
                    missing.push(left);
                    extra.push(right);
                }
            }
        } else {
            missing.extend(left);
            extra.extend(right);
        }
    }
    (missing, extra, pairs)
}

/// Searches every part of the template, including hidden ones, for content of the old project.
fn find_leaks(template: &Template, compiled: &Compiled, data: &Data) -> Result<Vec<Issue>> {
    let package = Package::open(&template.file)?;
    let texts: Vec<(String, String)> = package
        .xml_names()
        .into_iter()
        .map(|name| (searchable(&package.text(&name)), name))
        .collect();
    let find = |value: &str| {
        let needle = squeeze(&clean(value));
        texts
            .iter()
            .find(|(text, _)| {
                text.match_indices(&needle)
                    .any(|(at, _)| stands_alone(text, at, at + needle.len()))
            })
            .map(|(_, name)| name)
    };
    let mut issues = Vec::new();
    for text in compiled
        .fields
        .iter()
        .filter_map(|field| field.everywhere.as_deref())
        .filter(|text| !text.is_empty())
    {
        if let Some(name) = find(text) {
            issues.push(Issue::error(
                None,
                format!(
                    "Template còn sót thông tin của dự án cũ \"{}\" (trong {name}).",
                    shorten(text, 60)
                ),
            ));
        }
    }
    let mut values = BTreeSet::new();
    collect_values(data, compiled, &mut values);
    // Short values such as "Cao" or "Email" are often part of the fixed text for good reasons.
    for value in values
        .into_iter()
        .filter(|value| clean(value).chars().count() >= 20)
    {
        if let Some(name) = find(value) {
            issues.push(Issue::warning(
                None,
                format!(
                    "Template còn sót nội dung cũ \"{}\" (trong {name}).",
                    shorten(value, 60)
                ),
            ));
        }
    }
    Ok(issues)
}

/// Addresses that people do not see because they are behind a text or a picture.
fn find_links(template: &Template, kept: &[Kept]) -> Result<Option<Issue>> {
    static FORMULA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<f[ >][^<]*</f>").unwrap());
    static ADDRESS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)\b(?:https?|ftp|file)://[^\s"&<]+"#).unwrap());
    const SHOWN: usize = 5;
    let package = Package::open(&template.file)?;
    let mut addresses = package.addresses();
    for name in package.xml_names() {
        let text = package.text(&name);
        let formulas = FORMULA.find_iter(&text).map(|found| found.as_str());
        let found = formulas.flat_map(|formula| ADDRESS.find_iter(formula));
        addresses.extend(found.map(|address| address.as_str().to_string()));
    }
    addresses.retain(|address| {
        let address = address.trim_start_matches("mailto:");
        !kept.iter().any(|kept| kept.text.contains(address))
    });
    if addresses.is_empty() {
        return Ok(None);
    }
    let shown = addresses.iter().take(SHOWN);
    let list: Vec<String> = shown
        .map(|address| format!("\"{}\"", shorten(address, 90)))
        .collect();
    let more = match addresses.len().saturating_sub(SHOWN) {
        0 => String::new(),
        more => format!(" và {more} địa chỉ khác"),
    };
    Ok(Some(Issue::warning(
        None,
        format!(
            "Liên kết tới {}{more} vẫn nằm trong template và sẽ có trong mọi tài liệu mới.",
            list.join(", ")
        ),
    )))
}

fn collect_values<'d>(data: &'d Data, compiled: &Compiled, out: &mut BTreeSet<&'d str>) {
    for (name, value) in data {
        match value {
            _ if compiled
                .field(name)
                .is_some_and(|field| field.everywhere.is_some()) => {}
            Value::Text(text) => drop(out.insert(text)),
            Value::Content(blocks) => out.extend(blocks.iter().map(|block| block.text.as_str())),
            Value::List(entries) => entries
                .iter()
                .for_each(|entry| collect_values(entry, compiled, out)),
        }
    }
}

/// Text of a part, and attributes that can hold old content too, such as alternative text of pictures or link targets.
fn searchable(xml: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
    static SPEAKING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\s(?:descr|title|Target|tooltip|name|promptTitle|prompt|errorTitle|error|text|display|location)="([^"]*)""#).unwrap()
    });
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^</(?:\w+:)?(?:p|si|c|row|Relationship)>$").unwrap());
    let text = TAG.replace_all(xml, |tag: &regex::Captures| {
        let values: Vec<&str> = SPEAKING
            .captures_iter(&tag[0])
            .map(|found| found.get(1).map_or("", |value| value.as_str()))
            .collect();
        if values.is_empty() {
            if BREAK.is_match(&tag[0]) {
                "\n".into()
            } else {
                String::new()
            }
        } else {
            format!("\n{}\n", values.join("\n"))
        }
    });
    let text = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    squeeze(&text.nfc().collect::<String>())
}

fn squeeze(text: &str) -> String {
    text.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pictures under a heading, unlike a logo on the cover, usually show the old project.
fn find_pictures(outline: &Outline, kept: &[Kept]) -> Vec<Issue> {
    let mut issues = Vec::new();
    for part in &outline.parts {
        let mut heading = None;
        for paragraph in part.items.iter().filter_map(Item::paragraph) {
            if paragraph.heading.is_some() {
                heading = Some(paragraph.plain());
            }
            let stays = || kept.iter().any(|kept| kept.id == paragraph.id);
            if let Some(heading) = &heading
                && paragraph.fixed == Some(Fixed::Image)
                && stays()
            {
                let id = &paragraph.id;
                let message = format!(
                    "Hình {id} trong mục \"{}\" đang được giữ nguyên cho mọi tài liệu mới. Nếu đây là hình riêng của dự án cũ, hãy gán {id} trong blocks với text chỉ gồm một trường.",
                    shorten(heading, 60)
                );
                issues.push(Issue::warning(Some(id), message));
            }
        }
    }
    issues
}

/// Two fields with one value, once in capital letters. One field does both, so people need not type it twice.
fn find_upper_case(data: &Data) -> Vec<Issue> {
    let texts = data.iter().filter_map(|(name, value)| match value {
        Value::Text(text) => Some((name, text)),
        _ => None,
    });
    let texts: Vec<_> = texts.collect();
    let mut issues = Vec::new();
    for &(upper, capitals) in texts.iter().filter(|(_, text)| is_upper(text)) {
        let normal = texts
            .iter()
            .find(|(_, text)| !is_upper(text) && same_ignoring_case(text, capitals));
        if let Some((name, _)) = normal {
            let message = format!(
                "Trường \"{upper}\" chỉ là \"{name}\" viết hoa. Hãy bỏ \"{upper}\" và dùng {{{{{name}}}}} ở cả hai chỗ, chữ hoa được giữ tự động."
            );
            issues.push(Issue::warning(None, message));
        }
    }
    issues
}

/// Fixed text that looks like data of one project.
fn find_suspects(kept: &[Kept]) -> Vec<Issue> {
    static SUSPECTS: LazyLock<[(Regex, &str); 4]> = LazyLock::new(|| {
        let pattern = |source: &str| Regex::new(source).unwrap();
        [
            (
                pattern(
                    r"(?i)\b\d{1,2}[/.-]\d{1,2}[/.-](?:\d{4}|\d{2})\b|\b\d{4}-\d{2}-\d{2}\b|tháng\s+\d{1,2}(?:\s*[/,]?\s*(?:năm\s*)?\d{4})",
                ),
                "ngày tháng",
            ),
            (pattern(r"[\w.+-]+@[\w-]+\.[\w.]+"), "email"),
            (pattern(r"(?i)(?:https?://|www\.)\S+"), "địa chỉ web"),
            (
                pattern(r"(?:^|\D)(?:\+84|0)(?:[\s.-]?\d){8,10}(?:\D|$)"),
                "số điện thoại",
            ),
        ]
    });
    let mut issues = Vec::new();
    for Kept { id, text } in kept {
        let what: Vec<&str> = SUSPECTS
            .iter()
            .filter(|(pattern, _)| pattern.is_match(text))
            .map(|&(_, name)| name)
            .collect();
        if !what.is_empty() {
            issues.push(Issue::warning(
                Some(id),
                format!(
                    "{id} có {} nhưng đang được giữ nguyên cho mọi tài liệu mới: \"{}\".",
                    what.join(", "),
                    shorten(text, 90)
                ),
            ));
        }
    }
    issues
}
