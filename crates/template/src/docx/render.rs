//! Fills a Word template.

use std::collections::{HashMap, HashSet};

use super::{
    build::end_with_paragraph,
    styles::definition,
    text::{paragraph_like, read_text, replace_range},
};
use crate::{
    compile::{FieldInfo, FieldType},
    model::{Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    tags::{Tag, TagKind, Tags, UPPER, list_of, nearest_variant},
    template::{BlockKind, ContentBlock, Data, Manifest, Template, Value, lookup, printable},
};

pub fn render(template: &Template, data: &Data) -> Result<Vec<u8>> {
    let mut package = Package::open(&template.file)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let mut stories = package.dom.children_named(root, "body");
    for rel in package.relationships(&main) {
        if package.has(&rel.target) {
            match rel.kind.as_str() {
                "header" | "footer" => stories.push(package.root(&rel.target)?),
                "footnotes" | "endnotes" => {
                    let notes = package.root(&rel.target)?;
                    stories.extend(package.dom.children(notes));
                }
                _ => {}
            }
        }
    }
    let numbering = match package.related(&main, "numbering") {
        Some(part) => Some(package.root(&part)?),
        None => None,
    };
    let mut renderer = Renderer {
        manifest: &template.manifest,
        tags: Tags::new(template.manifest.delimiters.clone()),
        dom: &mut package.dom,
        lists: Lists {
            root: numbering,
            origins: HashMap::new(),
        },
        started: HashSet::new(),
    };
    let mut drawings = 0;
    for story in stories {
        let blocks = renderer.dom.children(story);
        renderer.blocks(&blocks, &[data])?;
        // Drawings are copied along with repeats, which duplicates their ids.
        for properties in renderer.dom.find(story, &["docPr"]) {
            drawings += 1;
            renderer
                .dom
                .set_attr(properties, "id", drawings.to_string());
        }
    }
    Ok(package.save())
}

struct Renderer<'t> {
    manifest: &'t Manifest,
    tags: Tags,
    dom: &'t mut Dom,
    lists: Lists,
    /// Repeats that already have an instance.
    started: HashSet<String>,
}

impl Renderer<'_> {
    /// Fills a list of sibling paragraphs and tables.
    fn blocks(&mut self, nodes: &[Node], scopes: &[&Data]) -> Result<()> {
        let mut index = 0;
        while let Some(&node) = nodes.get(index) {
            index += 1;
            if self.dom.is(node, "tbl") {
                self.table(node, scopes)?;
                continue;
            }
            let Some(tag) = self.only_tag(node) else {
                self.paragraph(node, scopes)?;
                continue;
            };
            if tag.kind == TagKind::Open {
                let Some(length) = nodes[index..]
                    .iter()
                    .position(|&node| self.is_close(node, &tag.name))
                else {
                    return Err(TemplateError::new(format!(
                        "Template thiếu dòng {} để kết thúc phần lặp.",
                        self.tags.write(TagKind::Close, &tag.name, "")
                    )));
                };
                self.repeat(
                    &tag.name,
                    &nodes[index..index + length],
                    scopes,
                    Self::blocks,
                )?;
                index += length;
                self.dom.detach(node);
                self.dom.detach(nodes[index]);
                index += 1;
            } else if tag.kind == TagKind::Field
                && self.field(&tag.name)?.kind == FieldType::Content
            {
                let mut samples = vec![(tag.variant, node)];
                while let Some(&node) = nodes.get(index)
                    && let Some(next) = self
                        .only_tag(node)
                        .filter(|next| next.kind == TagKind::Field && next.name == tag.name)
                {
                    samples.push((next.variant, node));
                    index += 1;
                }
                self.content(&samples, lookup(&tag.name, scopes));
            } else {
                self.paragraph(node, scopes)?;
            }
        }
        Ok(())
    }

    fn repeat(
        &mut self,
        name: &str,
        body: &[Node],
        scopes: &[&Data],
        render: fn(&mut Self, &[Node], &[&Data]) -> Result<()>,
    ) -> Result<()> {
        let Some(spec) = self
            .manifest
            .repeats
            .iter()
            .find(|repeat| repeat.name == name)
        else {
            return Err(TemplateError::new(format!(
                "Template có phần lặp {} không nằm trong danh sách.",
                self.tags.write(TagKind::Open, name, "")
            )));
        };
        let Some(&anchor) = body.first() else {
            return Ok(());
        };
        for entry in lookup(name, scopes).map(Value::entries).unwrap_or_default() {
            let copies: Vec<Node> = body.iter().map(|&node| self.dom.copy(node)).collect();
            for &copy in &copies {
                self.dom.insert_before(copy, anchor);
            }
            if !self.started.insert(name.into()) {
                self.lists.restart(self.dom, &copies, |list| {
                    spec.own_lists.iter().any(|own| own == list)
                });
            }
            let mut inner = scopes.to_vec();
            inner.push(entry);
            render(self, &copies, &inner)?;
        }
        for &node in body {
            self.dom.detach(node);
        }
        Ok(())
    }

    fn content(&mut self, samples: &[(String, Node)], value: Option<&Value>) {
        let first = samples[0].1;
        let variants: Vec<&str> = samples
            .iter()
            .map(|(variant, _)| variant.as_str())
            .collect();
        let mut list: Option<Node> = None;
        let mut counters = Vec::new();
        for block in value.map(Value::to_blocks).unwrap_or_default() {
            let variant = nearest_variant(block.kind, block.level, &variants);
            let sample = samples
                .iter()
                .find(|(other, _)| other == variant)
                .expect("picked from the samples")
                .1;
            // Without a list in the sample to imitate, type the bullet or number so that steps keep their order.
            let mark = typed_mark(&block, &mut counters);
            let mark = if list_of(variant).is_some() {
                ""
            } else {
                &mark
            };
            let paragraph = paragraph_like(
                self.dom,
                sample,
                &format!("{mark}{}", printable(&block.text)),
            );
            self.dom.insert_before(paragraph, first);
            if block.kind == BlockKind::Number && variant.starts_with("so") {
                if block.restart {
                    self.lists.restart(self.dom, &[paragraph], |_| true);
                } else if let Some(previous) = list {
                    copy_list(self.dom, previous, paragraph);
                }
                list = Some(paragraph);
            }
        }
        for &(_, sample) in samples {
            if self.dom.path(sample, &["pPr", "sectPr"]).is_some() {
                let end = read_text(self.dom, sample).len();
                replace_range(self.dom, sample, 0, end, "");
            } else {
                self.dom.detach(sample);
            }
        }
    }

    fn table(&mut self, table: Node, scopes: &[&Data]) -> Result<()> {
        let rows = self.dom.children_named(table, "tr");
        self.rows(&rows, scopes)?;
        if self.dom.child(table, "tr").is_none() {
            self.dom.detach(table);
        }
        Ok(())
    }

    fn rows(&mut self, rows: &[Node], scopes: &[&Data]) -> Result<()> {
        let mut index = 0;
        while let Some(&row) = rows.get(index) {
            if let Some((name, end)) = self.row_loop(&rows[index..])? {
                self.repeat(
                    &name,
                    &rows[index..index + end],
                    scopes,
                    |renderer, copies, inner| {
                        renderer.rows(copies, inner)?;
                        if let Some(&first) = copies.first() {
                            join_merged_cells(renderer.dom, first);
                        }
                        Ok(())
                    },
                )?;
                index += end;
                continue;
            }
            for cell in self.dom.children_named(row, "tc") {
                let blocks = self.dom.children(cell);
                self.blocks(&blocks, scopes)?;
                end_with_paragraph(self.dom, cell);
            }
            index += 1;
        }
        Ok(())
    }

    /// Row repeats: the opening tag starts the first cell, the closing tag ends the last one.
    /// Strips both when found and returns the name and the number of rows.
    fn row_loop(&mut self, rows: &[Node]) -> Result<Option<(String, usize)>> {
        let Some(cell) = self.dom.child(rows[0], "tc") else {
            return Ok(None);
        };
        let Some(head) = self.dom.child(cell, "p") else {
            return Ok(None);
        };
        let text = read_text(self.dom, head);
        let Some(open) = self.tags.read(&text).into_iter().next() else {
            return Ok(None);
        };
        if open.kind != TagKind::Open || !text[..open.start].trim().is_empty() {
            return Ok(None);
        }
        // Both tags stand alone inside one cell: this repeats paragraphs of the cell, not rows.
        if self.only_tag(head).is_some()
            && self
                .dom
                .children_named(cell, "p")
                .into_iter()
                .any(|paragraph| self.is_close(paragraph, &open.name))
        {
            return Ok(None);
        }
        for (index, &row) in rows.iter().enumerate() {
            let last = self.dom.children_named(row, "tc").pop();
            let Some(tail) = last.and_then(|cell| self.dom.children_named(cell, "p").pop()) else {
                continue;
            };
            let close = self
                .tags
                .read(&read_text(self.dom, tail))
                .into_iter()
                .rfind(|tag| tag.kind == TagKind::Close && tag.name == open.name);
            if let Some(close) = close {
                replace_range(self.dom, tail, close.start, close.end, "");
                replace_range(self.dom, head, open.start, open.end, "");
                return Ok(Some((open.name, index + 1)));
            }
        }
        Err(TemplateError::new(format!(
            "Template thiếu {} ở cuối dòng bảng để kết thúc phần lặp.",
            self.tags.write(TagKind::Close, &open.name, "")
        )))
    }

    fn paragraph(&mut self, paragraph: Node, scopes: &[&Data]) -> Result<()> {
        for text_box in self.dom.find(paragraph, &["txbxContent"]) {
            let blocks = self.dom.children(text_box);
            self.blocks(&blocks, scopes)?;
        }
        if !self.dom.is(paragraph, "p") {
            return Ok(());
        }
        for tag in self
            .tags
            .read(&read_text(self.dom, paragraph))
            .into_iter()
            .rev()
        {
            if tag.kind != TagKind::Field {
                let tag = self.tags.write(tag.kind, &tag.name, "");
                return Err(TemplateError::new(format!(
                    "{tag} đặt sai chỗ. Dấu này phải đứng riêng một dòng, hoặc ở đầu và cuối dòng của bảng."
                )));
            }
            let text = field_text(self.field(&tag.name)?, &tag, scopes);
            replace_range(self.dom, paragraph, tag.start, tag.end, &text);
        }
        Ok(())
    }

    fn field(&self, name: &str) -> Result<&FieldInfo> {
        find_field(self.manifest, &self.tags, name)
    }

    fn only_tag(&self, node: Node) -> Option<Tag> {
        if self.dom.is(node, "p") {
            self.tags.only(&read_text(self.dom, node))
        } else {
            None
        }
    }

    fn is_close(&self, node: Node, name: &str) -> bool {
        self.only_tag(node)
            .is_some_and(|tag| tag.kind == TagKind::Close && tag.name == name)
    }
}

pub fn find_field<'m>(manifest: &'m Manifest, tags: &Tags, name: &str) -> Result<&'m FieldInfo> {
    let field = manifest.fields.iter().find(|field| field.name == name);
    field.ok_or_else(|| {
        TemplateError::new(format!(
            "Template có chỗ điền {} không nằm trong danh sách trường.",
            tags.write(TagKind::Field, name, "")
        ))
    })
}

/// What replaces a tag inside a sentence or cell.
pub fn field_text(field: &FieldInfo, tag: &Tag, scopes: &[&Data]) -> String {
    if field.kind == FieldType::Image {
        return format!("[Chèn hình: {}]", field.label);
    }
    let text = lookup(&field.name, scopes)
        .map(Value::to_text)
        .unwrap_or_default();
    printable(&if tag.variant == UPPER {
        text.to_uppercase()
    } else {
        text
    })
}

/// Bullet or number as typed text, counted per level.
fn typed_mark(block: &ContentBlock, counters: &mut Vec<usize>) -> String {
    match block.kind {
        BlockKind::Bullet => "- ".into(),
        BlockKind::Number => {
            if block.restart {
                counters.clear();
            }
            counters.resize(block.level + 1, 0);
            counters[block.level] += 1;
            format!("{}. ", counters[block.level])
        }
        BlockKind::Text | BlockKind::Title => String::new(),
    }
}

/// Vertically merged cells: an empty cell joins the one above, as in the sample.
fn join_merged_cells(dom: &mut Dom, row: Node) {
    if !dom
        .previous(row)
        .is_some_and(|previous| dom.is(previous, "tr"))
    {
        return;
    }
    for cell in dom.children_named(row, "tc") {
        if let Some(merge) = dom.path(cell, &["tcPr", "vMerge"])
            && dom.attr(merge, "val") == Some("restart")
            && dom.text(cell).trim().is_empty()
            && !dom.has(cell, &["drawing", "pict"])
        {
            dom.remove_attr(merge, "w:val");
        }
    }
}

fn copy_list(dom: &mut Dom, from: Node, to: Node) {
    const LIST: [&str; 3] = ["pPr", "numPr", "numId"];
    if let (Some(id), Some(target)) = (
        dom.value(from, &LIST).map(String::from),
        dom.path(to, &LIST),
    ) {
        dom.set_attr(target, "w:val", id);
    }
}

/// Copies numbered lists so that numbering starts again from 1.
struct Lists {
    root: Option<Node>,
    /// Copy → original.
    origins: HashMap<String, String>,
}

impl Lists {
    /// Restarts the lists used in `nodes` whose original id is wanted.
    fn restart(&mut self, dom: &mut Dom, nodes: &[Node], wanted: impl Fn(&str) -> bool) {
        let mut copies: HashMap<String, String> = HashMap::new();
        for &node in nodes {
            let paragraphs = std::iter::once(node).chain(dom.find(node, &["p"]));
            let references: Vec<Node> = paragraphs
                .filter_map(|paragraph| dom.path(paragraph, &["pPr", "numPr", "numId"]))
                .collect();
            for reference in references {
                let id = dom.attr(reference, "val").unwrap_or_default().to_string();
                let origin = self.origins.get(&id).unwrap_or(&id).clone();
                if !wanted(&origin) {
                    continue;
                }
                let copy = match copies.get(&id) {
                    Some(copy) => copy.clone(),
                    None => {
                        let Some(copy) = self.copy(dom, &id) else {
                            continue;
                        };
                        self.origins.insert(copy.clone(), origin);
                        copies.insert(id, copy.clone());
                        copy
                    }
                };
                dom.set_attr(reference, "w:val", copy);
            }
        }
    }

    fn copy(&self, dom: &mut Dom, id: &str) -> Option<String> {
        let root = self.root?;
        let lists = dom.children_named(root, "num");
        let source = lists
            .iter()
            .copied()
            .find(|&list| dom.attr(list, "numId") == Some(id))?;
        let next = lists
            .iter()
            .filter_map(|&list| dom.attr(list, "numId")?.parse::<u32>().ok())
            .max()?
            + 1;
        let levels: Vec<(String, String)> = dom
            .children_named(definition(dom, root, source)?, "lvl")
            .into_iter()
            .map(|level| {
                (
                    dom.attr(level, "ilvl").unwrap_or("0").into(),
                    dom.value(level, &["start"]).unwrap_or("1").into(),
                )
            })
            .collect();
        let copy = dom.copy(source);
        dom.set_attr(copy, "w:numId", next.to_string());
        dom.remove_attr(copy, "w16cid:durableId");
        for (index, start) in levels {
            let existing = dom
                .children_named(copy, "lvlOverride")
                .into_iter()
                .find(|&level| dom.attr(level, "ilvl") == Some(&index));
            let level = existing.unwrap_or_else(|| {
                let level = dom.create(copy, "lvlOverride");
                dom.set_attr(level, "w:ilvl", index);
                dom.append(copy, level);
                level
            });
            if dom.child(level, "startOverride").is_none() {
                let restart = dom.create(copy, "startOverride");
                dom.set_attr(restart, "w:val", start);
                dom.prepend(level, restart);
            }
        }
        dom.insert_after(copy, *lists.last()?);
        Some(next.to_string())
    }
}
