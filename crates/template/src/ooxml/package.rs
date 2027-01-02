//! An open .docx or .xlsx file: a zip archive of XML parts connected by relationships.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io::{Cursor, Read, Write},
    sync::LazyLock,
};

use regex::Regex;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::dom::{Dom, Node};
use crate::model::{Result, TemplateError};

const CONTENT_TYPES: &str = "[Content_Types].xml";
/// Far above any real document. Stops files that were made to fill up the memory.
const MAX_SIZE: u64 = 1 << 30;

pub struct Package {
    pub dom: Dom,
    /// In the order they had in the file.
    entries: Vec<(String, Vec<u8>)>,
    /// Parts parsed so far.
    roots: HashMap<String, Node>,
}

#[derive(Clone)]
pub struct Relationship {
    pub id: String,
    /// Last part of the relationship type, e.g. "image" or "header".
    pub kind: String,
    /// Path of the part. For links: an address, or "#" and a place in the document.
    pub target: String,
    /// Whether this is a link, which leads to no part of the file.
    pub is_link: bool,
    pub element: Node,
}

/// Relationships used implicitly: no id in the content points to them.
const IMPLICIT: [&str; 28] = [
    "styles",
    "stylesWithEffects",
    "settings",
    "webSettings",
    "fontTable",
    "theme",
    "themeOverride",
    "numbering",
    "footnotes",
    "endnotes",
    "comments",
    "glossaryDocument",
    "sharedStrings",
    "calcChain",
    "pivotTable",
    "pivotCacheDefinition",
    "chartColorStyle",
    "chartStyle",
    "sheetMetadata",
    "person",
    "threadedComment",
    "slide",
    "slideLayout",
    "slideMaster",
    "notesSlide",
    "notesMaster",
    "presProps",
    "tableStyles",
];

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

impl Package {
    pub fn open(data: &[u8]) -> Result<Self> {
        let unreadable = || {
            TemplateError::new(if data.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
                "File ở định dạng cũ (.doc, .xls) hoặc đang được bảo vệ bằng mật khẩu. Hãy mở bằng Word/Excel, bỏ mật khẩu nếu có, rồi lưu lại dạng .docx hoặc .xlsx."
            } else {
                "Không đọc được file. File có thể bị hỏng hoặc không phải .docx, .xlsx."
            })
        };
        let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|_| unreadable())?;
        let mut entries = Vec::with_capacity(archive.len());
        let mut left = MAX_SIZE;
        for index in 0..archive.len() {
            let file = archive.by_index(index).map_err(|_| unreadable())?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().map_err(|_| unreadable())?.replace('\\', "/");
            if entries.iter().any(|(entry, _)| *entry == name) {
                return Err(unreadable());
            }
            let mut bytes = Vec::new();
            left -= file
                .take(left)
                .read_to_end(&mut bytes)
                .map_err(|_| unreadable())? as u64;
            if left == 0 {
                return Err(TemplateError::new("File quá lớn nên không xử lý được."));
            }
            entries.push((name, bytes));
        }
        let mut package = Self {
            dom: Dom::default(),
            entries,
            roots: HashMap::new(),
        };
        if !package.has(CONTENT_TYPES) {
            return Err(not_office());
        }
        for name in package.names() {
            if name == CONTENT_TYPES || name.ends_with(".rels") {
                package.root(&name)?;
            }
        }
        Ok(package)
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|(entry, _)| entry == name)
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|(name, _)| name.clone()).collect()
    }

    /// Parts that hold XML, for scanning the whole file.
    pub fn xml_names(&self) -> Vec<String> {
        let mut names = self.names();
        names.retain(|name| is_xml(name));
        names
    }

    pub fn bytes(&self, name: &str) -> Result<&[u8]> {
        let entry = self.entries.iter().find(|(entry, _)| entry == name);
        entry
            .map(|(_, bytes)| bytes.as_slice())
            .ok_or_else(|| TemplateError::new(format!("File thiếu phần {name}.")))
    }

    /// The root element of a part.
    pub fn root(&mut self, name: &str) -> Result<Node> {
        if let Some(&root) = self.roots.get(name) {
            return Ok(root);
        }
        let text = String::from_utf8_lossy(self.bytes(name)?).into_owned();
        let root = self.dom.parse(&text)?;
        self.roots.insert(name.into(), root);
        Ok(root)
    }

    /// Current XML of a part, including changes that are not saved yet.
    pub fn text(&self, name: &str) -> String {
        match self.roots.get(name) {
            Some(&root) => self.dom.serialize(root),
            None => String::from_utf8_lossy(self.bytes(name).unwrap_or_default()).into_owned(),
        }
    }

    /// What the part used goes with it, so that another one can have its name.
    pub fn delete(&mut self, name: &str) {
        let rels = rels_name(name);
        self.entries
            .retain(|(entry, _)| entry != name && *entry != rels);
        self.roots.remove(name);
        self.roots.remove(&rels);
        let part = format!("/{name}");
        for entry in self
            .dom
            .children_named(self.roots[CONTENT_TYPES], "Override")
        {
            if self.dom.attr(entry, "PartName") == Some(&part) {
                self.dom.detach(entry);
            }
        }
    }

    /// Relationships of a part, or of the whole file for "".
    pub fn relationships(&self, part: &str) -> Vec<Relationship> {
        let Some(&root) = self.roots.get(&rels_name(part)) else {
            return Vec::new();
        };
        let read = |element: Node| {
            let attr = |name| self.dom.attr(element, name).unwrap_or_default();
            let target = attr("Target");
            let is_link = attr("TargetMode") == "External" || target.starts_with('#');
            Relationship {
                id: attr("Id").into(),
                kind: attr("Type").rsplit('/').next().unwrap_or_default().into(),
                target: if is_link {
                    target.into()
                } else {
                    resolve(part, target)
                },
                is_link,
                element,
            }
        };
        self.dom
            .children_named(root, "Relationship")
            .into_iter()
            .map(read)
            .collect()
    }

    /// Addresses outside of the file that its links lead to.
    pub fn addresses(&self) -> BTreeSet<String> {
        let links = self.names().into_iter().flat_map(|part| {
            let links = self.relationships(&part).into_iter();
            links.filter(|rel| rel.is_link && !rel.target.starts_with('#'))
        });
        links.map(|link| link.target).collect()
    }

    /// The part a relationship of this kind leads to, if the file has it.
    pub fn related(&self, part: &str, kind: &str) -> Option<String> {
        self.relationships(part)
            .into_iter()
            .find(|rel| rel.kind == kind && self.has(&rel.target))
            .map(|rel| rel.target)
    }

    /// Deletes a relationship and the part it leads to.
    pub fn forget(&mut self, rel: &Relationship) {
        self.dom.detach(rel.element);
        if !rel.is_link {
            self.delete(&rel.target);
        }
    }

    /// Title, author, dates and so on belong to the old project.
    pub fn forget_properties(&mut self) -> Result<()> {
        for rel in self.relationships("") {
            match rel.kind.as_str() {
                "core-properties" | "extended-properties" if self.has(&rel.target) => {
                    let root = self.root(&rel.target)?;
                    for property in self.dom.children(root) {
                        if !KEPT_PROPERTIES.contains(&self.dom.name(property)) {
                            self.dom.detach(property);
                        }
                    }
                }
                // The last one is a ribbon with buttons for macros.
                "custom-properties" | "thumbnail" | "extensibility" => self.forget(&rel),
                _ => {}
            }
        }
        Ok(())
    }

    /// Office templates and files with macros become plain documents. Says whether there were macros.
    pub fn make_plain(&mut self, main: &str, content_type: &str) -> bool {
        self.set_content_type(main, content_type);
        let macros: Vec<Relationship> = self
            .relationships(main)
            .into_iter()
            .filter(|rel| matches!(rel.kind.as_str(), "vbaProject" | "attachedToolbars"))
            .collect();
        for rel in &macros {
            self.forget(rel);
        }
        !macros.is_empty()
    }

    /// Name and root element of all parts of one kind that a part uses.
    pub fn related_roots(&mut self, part: &str, kind: &str) -> Result<Vec<(String, Node)>> {
        let mut found = Vec::new();
        for rel in self.relationships(part) {
            if rel.kind == kind && self.has(&rel.target) {
                let root = self.root(&rel.target)?;
                found.push((rel.target, root));
            }
        }
        Ok(found)
    }

    pub fn content_type(&self, part: &str) -> Option<String> {
        let entry = self.override_of(part)?;
        self.dom.attr(entry, "ContentType").map(Into::into)
    }

    pub fn set_content_type(&mut self, part: &str, content_type: &str) {
        let root = self.roots[CONTENT_TYPES];
        let entry = self.override_of(part).unwrap_or_else(|| {
            let entry = self.dom.create(root, "Override");
            self.dom.set_attr(entry, "PartName", format!("/{part}"));
            self.dom.append(root, entry);
            entry
        });
        self.dom.set_attr(entry, "ContentType", content_type);
    }

    fn override_of(&self, part: &str) -> Option<Node> {
        let overrides = self
            .dom
            .children_named(self.roots[CONTENT_TYPES], "Override");
        let is = |entry: &Node| {
            let name = self.dom.attr(*entry, "PartName").unwrap_or_default();
            name.strip_prefix('/') == Some(part)
        };
        overrides.into_iter().find(is)
    }

    /// Copies a part together with parts that can only belong to one other part, such as the charts of a sheet.
    /// Pictures and the like are shared. Returns the name of the copy.
    pub fn copy_part(&mut self, part: &str) -> Result<String> {
        const OWNED: [&str; 7] = [
            "drawing",
            "chart",
            "chartEx",
            "chartStyle",
            "chartColorStyle",
            "table",
            "vmlDrawing",
        ];
        let copy = self.free_name(part);
        let root = self.root(part)?;
        let root = self.dom.copy(root);
        self.entries.push((copy.clone(), Vec::new()));
        self.roots.insert(copy.clone(), root);
        if let Some(content_type) = self.content_type(part) {
            self.set_content_type(&copy, &content_type);
        }
        if let Some(&rels) = self.roots.get(&rels_name(part)) {
            let rels = self.dom.copy(rels);
            self.entries.push((rels_name(&copy), Vec::new()));
            self.roots.insert(rels_name(&copy), rels);
            for rel in self.relationships(&copy) {
                if OWNED.contains(&rel.kind.as_str()) && self.has(&rel.target) {
                    let target = self.copy_part(&rel.target)?;
                    self.dom
                        .set_attr(rel.element, "Target", format!("/{target}"));
                }
            }
        }
        Ok(copy)
    }

    /// The same name with another number: xl/worksheets/sheet3.xml → xl/worksheets/sheet7.xml.
    fn free_name(&self, part: &str) -> String {
        let (stem, extension) = part.rsplit_once('.').unwrap_or((part, "xml"));
        let stem = stem.trim_end_matches(|char: char| char.is_ascii_digit());
        (1..)
            .map(|number| format!("{stem}{number}.{extension}"))
            .find(|name| !self.has(name))
            .expect("there are more numbers than parts")
    }

    /// Adds a relationship of the same kind as an existing one. Returns its id.
    pub fn copy_relationship(&mut self, like: &Relationship, target: &str) -> String {
        let list = self
            .dom
            .parent(like.element)
            .expect("relationships are in a list");
        let id = self.free_id(list);
        let copy = self.dom.copy(like.element);
        self.dom.set_attr(copy, "Id", id.as_str());
        self.dom.set_attr(copy, "Target", format!("/{target}"));
        self.dom.append(list, copy);
        id
    }

    /// An id that no relationship of the list has.
    fn free_id(&self, list: Node) -> String {
        let taken: HashSet<&str> = self
            .dom
            .children(list)
            .into_iter()
            .filter_map(|rel| self.dom.attr(rel, "Id"))
            .collect();
        (1..)
            .map(|number| format!("rId{number}"))
            .find(|id| !taken.contains(id.as_str()))
            .expect("there are more numbers than relationships")
    }

    /// Adds a part. A name that is taken gets another number. Returns the name.
    pub fn add_part(&mut self, name: &str, content_type: &str, data: Vec<u8>) -> String {
        let name = if self.has(name) {
            self.free_name(name)
        } else {
            name.to_string()
        };
        self.entries.push((name.clone(), data));
        // Pictures are declared once for all files with the same ending.
        match name.rsplit_once('.') {
            Some((_, ending)) if content_type.starts_with("image/") => {
                self.declare(ending, content_type);
            }
            _ => self.set_content_type(&name, content_type),
        }
        name
    }

    fn declare(&mut self, ending: &str, content_type: &str) {
        let root = self.roots[CONTENT_TYPES];
        let known = self.dom.children_named(root, "Default");
        let is = |entry: &Node| self.dom.attr(*entry, "Extension") == Some(ending);
        if !known.iter().any(is) {
            let entry = self.dom.create(root, "Default");
            self.dom.set_attr(entry, "Extension", ending);
            self.dom.set_attr(entry, "ContentType", content_type);
            self.dom.prepend(root, entry);
        }
    }

    /// Connects a part with another one. Returns the id of the relationship.
    pub fn relate(&mut self, part: &str, kind: &str, target: &str) -> String {
        let name = rels_name(part);
        let list = match self.roots.get(&name) {
            Some(&list) => list,
            None => {
                let list = self.dom.create_named("Relationships");
                let space = "http://schemas.openxmlformats.org/package/2006/relationships";
                self.dom.set_attr(list, "xmlns", space);
                self.entries.push((name.clone(), Vec::new()));
                self.roots.insert(name, list);
                list
            }
        };
        let id = self.free_id(list);
        let rel = self.dom.create(list, "Relationship");
        let kinds = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        self.dom.set_attr(rel, "Id", id.as_str());
        self.dom.set_attr(rel, "Type", format!("{kinds}/{kind}"));
        self.dom.set_attr(rel, "Target", format!("/{target}"));
        self.dom.append(list, rel);
        id
    }

    /// The main part: word/document.xml or xl/workbook.xml.
    pub fn main_part(&self) -> Result<String> {
        self.related("", "officeDocument").ok_or_else(not_office)
    }

    /// Deletes parts that are no longer used. Pictures and links of removed content stay in the
    /// file even though nobody sees them, so they have to be deleted for real.
    pub fn prune(&mut self) {
        let mut reached = HashSet::from([CONTENT_TYPES.to_string()]);
        let mut queue = vec![String::new()];
        while let Some(part) = queue.pop() {
            let relationships = self.relationships(&part);
            if relationships.is_empty() {
                continue;
            }
            reached.insert(rels_name(&part));
            let used = if is_xml(&part) {
                Some(used_ids(&self.text(&part)))
            } else {
                None
            };
            for rel in relationships {
                let unused = used.as_ref().is_some_and(|used| {
                    !IMPLICIT.contains(&rel.kind.as_str()) && !used.contains(&rel.id)
                });
                if unused || !(rel.is_link || self.has(&rel.target)) {
                    self.dom.detach(rel.element);
                } else if !rel.is_link && reached.insert(rel.target.clone()) {
                    queue.push(rel.target);
                }
            }
        }
        for name in self.names() {
            if !reached.contains(&name) {
                self.delete(&name);
            }
        }
    }

    pub fn save(&self) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in &self.entries {
            writer
                .start_file(name.as_str(), options)
                .expect("names are unique");
            let written = match self.roots.get(name) {
                Some(&root) => writer.write_all(self.dom.serialize(root).as_bytes()),
                None => writer.write_all(bytes),
            };
            written.expect("writing to memory cannot fail");
        }
        writer
            .finish()
            .expect("writing to memory cannot fail")
            .into_inner()
    }
}

fn not_office() -> TemplateError {
    TemplateError::new("Không đọc được file: đây không phải file Word hay Excel.")
}

fn is_xml(name: &str) -> bool {
    [".xml", ".rels", ".vml"]
        .iter()
        .any(|extension| name.to_ascii_lowercase().ends_with(extension))
}

fn used_ids(xml: &str) -> HashSet<String> {
    static ID: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\s[\w.-]+:(?:id|embed|link|pict|href|dm|lo|qs|cs|relid|topLeft|topRight|bottomLeft|bottomRight)="([^"]*)""#).unwrap()
    });
    ID.captures_iter(xml)
        .map(|found| found[1].to_string())
        .collect()
}

fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((folder, name)) => format!("{folder}/_rels/{name}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// Resolves the target of a relationship against the part it belongs to.
fn resolve(part: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.into();
    }
    let mut path: Vec<&str> = part.split('/').collect();
    path.pop();
    for step in target.split('/') {
        match step {
            "." | "" => {}
            ".." => drop(path.pop()),
            name => path.push(name),
        }
    }
    path.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_paths() {
        assert_eq!(resolve("", "word/document.xml"), "word/document.xml");
        assert_eq!(
            resolve("word/document.xml", "media/a.png"),
            "word/media/a.png"
        );
        assert_eq!(
            resolve("xl/worksheets/sheet1.xml", "../drawings/d.xml"),
            "xl/drawings/d.xml"
        );
        assert_eq!(
            resolve("xl/workbook.xml", "/xl/styles.xml"),
            "xl/styles.xml"
        );
        assert_eq!(
            (rels_name(""), rels_name("word/document.xml")),
            ("_rels/.rels".into(), "word/_rels/document.xml.rels".into())
        );
    }
}
