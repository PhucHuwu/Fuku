//! Splits a Word file into items with ids.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::{
    house::numbers::{Counts, Numbers},
    normalize::{field_type, normalize_package, normalize_story},
    styles::{self, Numbering, Styles, heading_level, is_on},
    text::{DETACHED, read_text},
};
use crate::{
    fonts,
    model::{
        Cell, Fixed, Item, Kind, List, ListKind, Outline, Paragraph, Part, Result, Row, Table,
        TemplateError,
    },
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// An open Word file, cleaned up and split into items with ids.
pub struct DocxFile {
    pub package: Package,
    pub main: String,
    pub outline: Outline,
    /// Id → element in the file.
    pub nodes: HashMap<String, Node>,
    /// The item that a document of Fuku begins with, if one was written into this file.
    pub begin: Option<usize>,
}

/// Word keeps this hidden bookmark when somebody changes a file. It stands where the content of a document begins.
pub const BEGIN: &str = "_FukuContent";

impl DocxFile {
    pub fn open(data: &[u8]) -> Result<Self> {
        let mut package = Package::open(data)?;
        let main = package.main_part()?;
        let root = package.root(&main)?;
        check_dialect(&package.dom, root)?;
        normalize_package(&mut package, &main)?;
        let (styles, numbering) = styles::load(&mut package, &main)?;
        let numbers = Numbers::existing(&mut package, &main)?;

        let mut stories = Vec::new();
        let body = package
            .dom
            .child(root, "body")
            .ok_or_else(|| TemplateError::new("File Word không có nội dung."))?;
        stories.push(("b".to_string(), "Thân tài liệu".to_string(), body));
        // Bookmarks are dropped with everything else that is not text.
        let marked = after_mark(&package.dom, body);
        for (kind, prefix, title) in [("header", "h", "Đầu trang"), ("footer", "f", "Chân trang")]
        {
            let targets: Vec<String> = package
                .relationships(&main)
                .into_iter()
                .filter(|rel| rel.kind == kind && package.has(&rel.target))
                .map(|rel| rel.target)
                .collect();
            for (index, target) in targets.iter().enumerate() {
                stories.push((
                    format!("{prefix}{}.", index + 1),
                    format!("{title} {}", index + 1),
                    package.root(target)?,
                ));
            }
        }
        for &(_, _, story) in &stories {
            normalize_story(&mut package.dom, story);
        }
        let mut notes = Vec::new();
        for (kind, prefix, title) in [
            ("footnote", "n", "Chú thích cuối trang"),
            ("endnote", "e", "Chú thích cuối tài liệu"),
        ] {
            if let Some(part) = package.related(&main, &format!("{kind}s")) {
                let root = package.root(&part)?;
                normalize_story(&mut package.dom, root);
                notes.push((kind, prefix, title, root));
            }
        }

        let outline = Outline {
            kind: Kind::Docx,
            parts: Vec::new(),
            warnings: font_warning(&mut package, &main)?.into_iter().collect(),
        };
        let mut reader = Reader {
            dom: &package.dom,
            styles,
            numbering,
            numbers,
            counts: Counts::default(),
            outline,
            nodes: HashMap::new(),
        };
        for (prefix, title, story) in stories {
            reader.add_story(&prefix, title, story);
        }
        for (kind, prefix, title, root) in notes {
            reader.add_notes(kind, prefix, title, root, body);
        }
        let Reader { outline, nodes, .. } = reader;
        let items = &outline.parts[0].items;
        let begin = items
            .iter()
            .position(|item| marked.contains(&nodes[item.id()]));
        Ok(Self {
            begin: begin.filter(|_| !marked.is_empty()),
            package,
            main,
            outline,
            nodes,
        })
    }
}

/// The block with the bookmark, and all behind it.
fn after_mark(dom: &Dom, body: Node) -> HashSet<Node> {
    let marks = dom.find(body, &["bookmarkStart"]).into_iter();
    let mut marks = marks.filter(|&mark| dom.attr(mark, "name") == Some(BEGIN));
    let block = marks.next().and_then(|mark| {
        let mut around = std::iter::successors(Some(mark), |&node| dom.parent(node));
        around.find(|&node| dom.parent(node) == Some(body))
    });
    std::iter::successors(block, |&block| dom.next(block)).collect()
}

fn check_dialect(dom: &Dom, root: Node) -> Result<()> {
    if dom.name(root) != "document" {
        return Err(TemplateError::new("Đây không phải file Word."));
    }
    if dom
        .attributes(root)
        .iter()
        .any(|(_, value)| value.contains("purl.oclc.org/ooxml/wordprocessingml"))
    {
        return Err(TemplateError::new(
            "File được lưu ở dạng \"Strict Open XML\". Hãy mở bằng Word và lưu lại dạng \"Word Document (.docx)\".",
        ));
    }
    if dom.full_name(root) != "w:document" {
        return Err(TemplateError::new(
            "File do công cụ khác tạo ra và chưa được hỗ trợ. Hãy mở bằng Word rồi lưu lại.",
        ));
    }
    Ok(())
}

struct Reader<'d> {
    dom: &'d Dom,
    styles: Styles,
    numbering: Numbering,
    numbers: Option<Numbers>,
    counts: Counts,
    outline: Outline,
    nodes: HashMap<String, Node>,
}

impl Reader<'_> {
    fn add_story(&mut self, prefix: &str, title: String, container: Node) {
        let items = self.blocks(container, prefix, 0);
        self.outline.parts.push(Part {
            id: prefix.trim_end_matches('.').into(),
            title: title.clone(),
            items,
            notes: Vec::new(),
        });
        // Each text box is its own part because it is outside the flow of the text.
        for text_box in self.dom.find(container, &["txbxContent"]) {
            if self
                .dom
                .parent(text_box)
                .and_then(|parent| self.dom.closest(parent, "txbxContent"))
                .is_some()
            {
                continue;
            }
            let number = self
                .outline
                .parts
                .iter()
                .filter(|part| part.id.starts_with('x'))
                .count()
                + 1;
            let items = self.blocks(text_box, &format!("x{number}."), 0);
            let title = format!("Khung chữ {number} (trong {})", title.to_lowercase());
            self.outline.parts.push(Part {
                id: format!("x{number}"),
                title,
                items,
                notes: Vec::new(),
            });
        }
    }

    /// Notes live in a separate part of the file.
    fn add_notes(&mut self, kind: &str, prefix: &str, title: &str, root: Node, body: Node) {
        let ids: HashMap<Node, &String> = self.nodes.iter().map(|(id, &node)| (node, id)).collect();
        let references = self.dom.find(body, &[&format!("{kind}Reference")]);
        let anchors: HashMap<&str, String> = references
            .into_iter()
            .filter_map(|reference| {
                let paragraph = self.dom.closest(reference, "p")?;
                Some((
                    self.dom.attr(reference, "id")?,
                    ids.get(&paragraph)?.to_string(),
                ))
            })
            .collect();
        let mut items = Vec::new();
        for note in self.dom.children_named(root, kind) {
            let Some(anchor) = self.dom.attr(note, "id").and_then(|id| anchors.get(id)) else {
                continue;
            };
            for mut item in self.blocks(note, prefix, items.len()) {
                if let Item::Paragraph(paragraph) = &mut item {
                    paragraph.anchor = Some(anchor.clone());
                }
                items.push(item);
            }
        }
        if !items.is_empty() {
            self.outline.parts.push(Part {
                id: prefix.into(),
                title: title.into(),
                items,
                notes: Vec::new(),
            });
        }
    }

    fn blocks(&mut self, container: Node, prefix: &str, from: usize) -> Vec<Item> {
        let mut out = Vec::new();
        for element in self.dom.children(container) {
            let id = format!("{prefix}{}", from + out.len() + 1);
            out.push(match self.dom.name(element) {
                "p" => Item::Paragraph(self.paragraph(element, &id)),
                "tbl" => Item::Table(self.table(element, &id)),
                _ => continue,
            });
            self.nodes.insert(id, element);
        }
        out
    }

    fn table(&mut self, element: Node, id: &str) -> Table {
        let dom = self.dom;
        let mut rows = Vec::new();
        for (index, row) in self
            .dom
            .children_named(element, "tr")
            .into_iter()
            .enumerate()
        {
            let row_id = format!("{id}.r{}", index + 1);
            let mut cells = Vec::new();
            for (index, cell) in self.dom.children_named(row, "tc").into_iter().enumerate() {
                let cell_id = format!("{row_id}.c{}", index + 1);
                let items = self.blocks(cell, &format!("{cell_id}."), 0);
                self.nodes.insert(cell_id.clone(), cell);
                let format = dom.child(cell, "tcPr");
                let value = |name: &str| dom.value(format?, &[name]);
                let merged = format.and_then(|format| dom.child(format, "vMerge"));
                cells.push(Cell {
                    span: value("gridSpan")
                        .and_then(|span| span.parse().ok())
                        .unwrap_or(1),
                    covered: merged.is_some() && value("vMerge") != Some("restart"),
                    ..Cell::new(cell_id, items)
                });
            }
            self.nodes.insert(row_id.clone(), row);
            rows.push(Item::Row(Row {
                id: row_id,
                cells,
                level: 0,
            }));
        }
        Table {
            id: id.into(),
            rows,
            hidden: false,
        }
    }

    fn paragraph(&mut self, element: Node, id: &str) -> Paragraph {
        let dom = self.dom;
        let property = |names: &[&str]| {
            dom.child(element, "pPr")
                .and_then(|properties| dom.value(properties, names))
        };
        let style = self.styles.get(property(&["pStyle"]));
        let heading = match property(&["outlineLvl"]) {
            Some(outline) => heading_level(outline),
            None => style.heading,
        };
        let list_id = property(&["numPr", "numId"])
            .or(style.list.as_deref())
            .filter(|&id| id != "0");
        let level = property(&["numPr", "ilvl"])
            .and_then(|level| level.parse().ok())
            .unwrap_or(style.level);
        let kind = list_id.and_then(|list| self.numbering.kind(list, level));
        let list = list_id.filter(|_| heading.is_none()).and_then(|list| {
            Some(List {
                kind: kind?,
                level,
                id: list.into(),
            })
        });
        let number = list_id
            .zip(self.numbers.as_ref())
            .and_then(|(list, numbers)| {
                let number = self.counts.next(dom, numbers, list, level)?;
                (kind == Some(ListKind::Number) && !number.trim().is_empty()).then_some(number)
            });
        let text = read_text(dom, element);
        let bold = is_bold(dom, element, style.bold);
        let fixed = if text.trim().is_empty() {
            fixed_kind(dom, element)
        } else {
            is_contents(dom, element).then_some(Fixed::Contents)
        };

        let mut look = vec![style.name.clone()];
        if let Some(list) = &list {
            let kind = if list.kind == ListKind::Bullet {
                "gạch đầu dòng"
            } else {
                "đánh số"
            };
            look.push(format!("{kind} cấp {}", list.level + 1));
        }
        if bold && heading.is_none() {
            look.push("đậm".into());
        }
        Paragraph {
            id: id.into(),
            text,
            look: look.join(", "),
            heading,
            list,
            number,
            bold,
            fixed,
            ..Paragraph::default()
        }
    }
}

fn fixed_kind(dom: &Dom, paragraph: Node) -> Option<Fixed> {
    if dom.has(paragraph, &["txbxContent"]) {
        Some(Fixed::TextBox)
    } else if dom.has(paragraph, &["object", "oMath"]) {
        Some(Fixed::Other)
    } else {
        dom.has(paragraph, &["drawing", "pict"])
            .then_some(Fixed::Image)
    }
}

fn is_contents(dom: &Dom, paragraph: Node) -> bool {
    let inside = dom.descend(paragraph, |name| DETACHED.contains(&name));
    inside
        .into_iter()
        .any(|element| dom.is(element, "instrText") && field_type(&dom.text(element)) == "TOC")
}

/// The whole paragraph is bold.
fn is_bold(dom: &Dom, paragraph: Node, style_bold: bool) -> bool {
    let mut runs = dom.descend(paragraph, |name| DETACHED.contains(&name));
    runs.retain(|&run| {
        dom.is(run, "r")
            && dom
                .children_named(run, "t")
                .into_iter()
                .any(|text| !dom.text(text).trim().is_empty())
    });
    let bold = |&run: &Node| {
        dom.path(run, &["rPr", "b"])
            .map_or(style_bold, |bold| dom.attr(bold, "val").is_none_or(is_on))
    };
    !runs.is_empty() && runs.iter().all(bold)
}

fn font_warning(package: &mut Package, main: &str) -> Result<Option<String>> {
    let mut names = BTreeSet::new();
    for part in [Some(main.to_string()), package.related(main, "styles")]
        .into_iter()
        .flatten()
    {
        let root = package.root(&part)?;
        for element in package.dom.find(root, &["rFonts"]) {
            let used = ["ascii", "hAnsi"]
                .into_iter()
                .filter_map(|key| package.dom.attr(element, key));
            names.extend(used.filter(|name| fonts::is_old(name)).map(String::from));
        }
    }
    Ok(fonts::warning(names))
}
