//! Reduces a Word file to its simplest form before splitting it. Real files carry tracked changes, comments,
//! form controls and cross-references, which are hard to match and leak old content into the template.

use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

const MARKERS: &[&str] = &[
    "proofErr",
    "lastRenderedPageBreak",
    "bookmarkStart",
    "bookmarkEnd",
    "permStart",
    "permEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
    "customXmlInsRangeStart",
    "customXmlInsRangeEnd",
    "customXmlDelRangeStart",
    "customXmlDelRangeEnd",
    "customXmlMoveFromRangeStart",
    "customXmlMoveFromRangeEnd",
    "customXmlMoveToRangeStart",
    "customXmlMoveToRangeEnd",
    "customXmlPr",
    "smartTagPr",
    "rPrChange",
    "pPrChange",
    "sectPrChange",
    "tblPrChange",
    "tblPrExChange",
    "trPrChange",
    "tcPrChange",
    "tblGridChange",
    "numberingChange",
    "cellIns",
    "cellDel",
    "cellMerge",
];

/// Fields that Word computes itself are kept. All others become plain text.
const KEPT_FIELDS: [&str; 10] = [
    "PAGE",
    "NUMPAGES",
    "SECTION",
    "SECTIONPAGES",
    "SEQ",
    "STYLEREF",
    "TOC",
    "SYMBOL",
    "EQ",
    "=",
];

const CONTENTS_PLACEHOLDER: &str = "Nhấn chuột phải vào đây và chọn Update Field để tạo mục lục.";

/// Properties that say nothing about the content.
const KEPT_PROPERTIES: [&str; 7] = [
    "Application",
    "AppVersion",
    "DocSecurity",
    "ScaleCrop",
    "LinksUpToDate",
    "SharedDoc",
    "HyperlinksChanged",
];

/// Cleans one story of the document: body, header, footer or notes.
pub fn normalize_story(dom: &mut Dom, root: Node) {
    drop_fallbacks(dom, root);
    accept_revisions(dom, root);
    for marker in dom.find(root, MARKERS) {
        dom.detach(marker);
    }
    for reference in dom.find(root, &["commentReference"]) {
        drop_from_run(dom, reference);
    }
    for control in dom.find(root, &["sdt"]) {
        let content = dom.child(control, "sdtContent").unwrap_or(control);
        dom.unwrap(control, content);
    }
    for wrapper in dom.find(root, &["smartTag", "customXml"]) {
        dom.unwrap(wrapper, wrapper);
    }
    for link in dom.find(root, &["hyperlink"]) {
        if dom.attr(link, "id").is_none() {
            dom.unwrap(link, link);
        }
    }
    simplify_fields(dom, root);
    for paragraph in dom.find(root, &["p", "tr"]) {
        // These ids must be unique, and copying paragraphs would duplicate them. Word recreates them.
        dom.remove_attr(paragraph, "w14:paraId");
        dom.remove_attr(paragraph, "w14:textId");
    }
}

/// Cleans what the whole file shares: properties, comments, hidden data.
pub fn normalize_package(package: &mut Package, main: &str) -> Result<()> {
    for rel in package.relationships(main) {
        let private = [
            "comments",
            "commentsExtended",
            "commentsIds",
            "commentsExtensible",
            "people",
            "customXml",
            "attachedTemplate",
            "mailMergeSource",
            "glossaryDocument",
        ];
        if private.contains(&rel.kind.as_str()) {
            package.dom.detach(rel.element);
            package.delete(&rel.target);
        }
    }
    if let Some(settings) = package.related(main, "settings") {
        let root = package.root(&settings)?;
        for setting in package.dom.find(
            root,
            &[
                "attachedTemplate",
                "docVars",
                "mailMerge",
                "trackRevisions",
                "rsids",
            ],
        ) {
            package.dom.detach(setting);
        }
    }
    clean_properties(package)
}

/// Title, author, dates and so on belong to the old project.
pub fn clean_properties(package: &mut Package) -> Result<()> {
    for rel in package.relationships("") {
        match rel.kind.as_str() {
            "core-properties" | "extended-properties" if package.has(&rel.target) => {
                let root = package.root(&rel.target)?;
                for property in package.dom.children(root) {
                    if !KEPT_PROPERTIES.contains(&package.dom.name(property)) {
                        package.dom.detach(property);
                    }
                }
            }
            "custom-properties" | "thumbnail" => {
                package.dom.detach(rel.element);
                package.delete(&rel.target);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Text boxes are stored twice, the second time for Word 2007. Drop that copy so it cannot be missed.
fn drop_fallbacks(dom: &mut Dom, root: Node) {
    for alternate in dom.find(root, &["AlternateContent"]) {
        if dom.child(alternate, "Choice").is_some() && dom.has(alternate, &["txbxContent"]) {
            for fallback in dom.children_named(alternate, "Fallback") {
                dom.detach(fallback);
            }
        }
    }
}

/// Accepts all tracked changes.
fn accept_revisions(dom: &mut Dom, root: Node) {
    let mut deleted_marks = Vec::new();
    for change in dom.find(root, &["ins", "del", "moveFrom", "moveTo"]) {
        let Some(parent) = dom.parent(change) else {
            continue;
        };
        let gone = matches!(dom.name(change), "del" | "moveFrom");
        match dom.name(parent) {
            "rPr" | "numPr" => {
                if gone
                    && let Some(properties) = dom.parent(parent).filter(|&node| dom.is(node, "pPr"))
                {
                    deleted_marks.extend(dom.parent(properties));
                }
                dom.detach(change);
            }
            "trPr" if gone => {
                let row = dom.parent(parent).expect("row properties are in a row");
                dom.detach(row);
            }
            "trPr" => dom.detach(change),
            _ if gone => dom.detach(change),
            _ => dom.unwrap(change, change),
        }
    }
    // A deleted paragraph mark joins the paragraph with the next one.
    for paragraph in deleted_marks {
        let Some(next) = std::iter::successors(dom.next(paragraph), |&node| dom.next(node))
            .find(|&node| matches!(dom.name(node), "p" | "tbl"))
        else {
            continue;
        };
        if dom.is(next, "tbl") {
            continue;
        }
        let mut runs = dom.children(paragraph);
        runs.retain(|&run| !dom.is(run, "pPr"));
        for run in runs.into_iter().rev() {
            match dom.child(next, "pPr") {
                Some(properties) => dom.insert_after(run, properties),
                None => dom.prepend(next, run),
            }
        }
        dom.detach(paragraph);
    }
}

struct Field {
    code: String,
    begin: Node,
    end: Node,
    /// Control elements, dropped when a field becomes plain text.
    controls: Vec<Node>,
}

fn simplify_fields(dom: &mut Dom, root: Node) {
    for simple in dom.find(root, &["fldSimple"]) {
        if !is_kept(dom.attr(simple, "instr").unwrap_or_default()) {
            dom.unwrap(simple, simple);
        }
    }
    let mut open: Vec<Field> = Vec::new();
    let mut closed = Vec::new();
    for element in dom.find(root, &["fldChar", "instrText", "delInstrText"]) {
        match (dom.name(element), dom.attr(element, "fldCharType")) {
            ("fldChar", Some("begin")) => open.push(Field {
                code: String::new(),
                begin: element,
                end: element,
                controls: vec![element],
            }),
            ("fldChar", kind) => {
                let ends = kind == Some("end");
                let Some(field) = open.last_mut() else {
                    dom.detach(element);
                    continue;
                };
                field.controls.push(element);
                if ends {
                    field.end = element;
                    closed.extend(open.pop());
                }
            }
            _ => {
                if let Some(field) = open.last_mut() {
                    field.code.push_str(&dom.text(element));
                    field.controls.push(element);
                }
            }
        }
    }
    // Fields inside a table of contents disappear with it, so handle those first.
    for field in closed
        .iter()
        .filter(|field| field_type(&field.code) == "TOC")
    {
        collapse_contents(dom, field);
    }
    for field in closed.iter().filter(|field| !is_kept(&field.code)) {
        for &control in &field.controls {
            drop_from_run(dom, control);
        }
    }
}

fn is_kept(code: &str) -> bool {
    KEPT_FIELDS.contains(&field_type(code).as_str())
}

pub fn field_type(code: &str) -> String {
    let word = code
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_uppercase();
    if word.starts_with('=') {
        "=".into()
    } else {
        word
    }
}

fn drop_from_run(dom: &mut Dom, element: Node) {
    let Some(run) = dom.parent(element) else {
        return;
    };
    dom.detach(element);
    if dom.is(run, "r") && dom.children(run).iter().all(|&child| dom.is(child, "rPr")) {
        dom.detach(run);
    }
}

/// A table of contents holds every heading of the old project. Replace it with one paragraph that Word rebuilds.
fn collapse_contents(dom: &mut Dom, field: &Field) {
    let (Some(first), Some(last)) = (dom.closest(field.begin, "p"), dom.closest(field.end, "p"))
    else {
        return;
    };
    if dom.parent(first).is_none() || dom.parent(first) != dom.parent(last) {
        return;
    }
    let paragraph = dom.create(first, "p");
    if let Some(properties) = dom.child(first, "pPr") {
        let copy = dom.copy(properties);
        dom.append(paragraph, copy);
    }
    let mut add = |name: &str, attributes: &[(&str, &str)], text: &str| {
        let run = dom.create(first, "r");
        let content = dom.create(first, name);
        for (key, value) in attributes {
            dom.set_attr(content, key, *value);
        }
        dom.set_text(content, text);
        dom.append(run, content);
        dom.append(paragraph, run);
    };
    add(
        "fldChar",
        &[("w:fldCharType", "begin"), ("w:dirty", "true")],
        "",
    );
    add(
        "instrText",
        &[("xml:space", "preserve")],
        &format!(" {} ", field.code.trim()),
    );
    add("fldChar", &[("w:fldCharType", "separate")], "");
    add("t", &[], CONTENTS_PLACEHOLDER);
    add("fldChar", &[("w:fldCharType", "end")], "");
    dom.insert_after(paragraph, last);
    let old: Vec<Node> = std::iter::successors(Some(first), |&node| dom.next(node))
        .take_while(|&node| node != paragraph)
        .collect();
    for node in old {
        dom.detach(node);
    }
}
