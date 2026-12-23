//! Builds a Word template from a sample and its checked labels. The formatting of the sample is kept.

use std::collections::{HashMap, HashSet};

use super::{
    read::DocxFile,
    text::{paragraph_like, read_text, replace_range},
};
use crate::{
    compile::{Compiled, Range, RepeatInfo},
    model::{Item, Kind, ListKind, Paragraph, Result, TemplateError, paragraphs},
    ooxml::dom::{Dom, Node},
    segments::{Segment, Segments},
    tags::{TagKind, Tags, UPPER, variant_of},
    template::{BlockKind, Manifest, Template},
};

pub fn build(sample: &[u8], compiled: &Compiled) -> Result<Template> {
    // Open the file again, because building edits it in place.
    let file = DocxFile::open(sample)?;
    let texts: Vec<&str> = file
        .outline
        .parts
        .iter()
        .flat_map(|part| paragraphs(&part.items))
        .map(|paragraph| paragraph.text.as_str())
        .collect();
    let tags = Tags::for_text(&texts.join("\n")).ok_or_else(|| {
        TemplateError::new(
            "File mẫu đã dùng hết các ký hiệu «», ⟦⟧ và {{}} nên không đánh dấu chỗ điền được.",
        )
    })?;
    let mut builder = Builder {
        file,
        compiled,
        tags,
    };
    let manifest = builder.run()?;
    Ok(Template {
        file: builder.file.package.save(),
        manifest,
    })
}

struct Builder<'c, 'a> {
    file: DocxFile,
    compiled: &'c Compiled<'a>,
    tags: Tags,
}

impl Builder<'_, '_> {
    fn dom(&mut self) -> &mut Dom {
        &mut self.file.package.dom
    }

    fn node(&self, id: &str) -> Node {
        self.file.nodes[id]
    }

    fn nodes(&self, range: &Range) -> Vec<Node> {
        range
            .items()
            .iter()
            .map(|item| self.node(item.id()))
            .collect()
    }

    fn run(&mut self) -> Result<Manifest> {
        let compiled = self.compiled;
        let mut manifest = Manifest::new(compiled, Kind::Docx, self.tags.delimiters.clone());
        let body = self.file.package.root(&self.file.main)?;
        for (repeat, spec) in compiled.repeats.iter().zip(&mut manifest.repeats) {
            spec.own_lists = self.own_lists(repeat, body);
        }

        let all: HashMap<String, Paragraph> = self
            .file
            .outline
            .parts
            .iter()
            .flat_map(|part| paragraphs(&part.items))
            .map(|paragraph| (paragraph.id.clone(), paragraph.clone()))
            .collect();
        for (id, segments) in &compiled.segments {
            if segments.has_field() {
                self.fill_paragraph(&all[*id], segments);
            }
        }
        let (rows, blocks): (Vec<_>, Vec<_>) = compiled
            .repeats
            .iter()
            .partition(|repeat| matches!(repeat.example.first(), Item::Row(_)));
        // Outer repeats first, so that their tags end up outside the tags of inner ones.
        for repeat in blocks {
            self.wrap_blocks(repeat);
        }
        // A note can only be referenced once, so copies of a repeat cannot carry any.
        for repeat in &compiled.repeats {
            for node in self.nodes(&repeat.example) {
                for reference in self
                    .dom()
                    .find(node, &["footnoteReference", "endnoteReference"])
                {
                    let run = self
                        .dom()
                        .parent(reference)
                        .expect("references are in a run");
                    self.dom().detach(run);
                }
            }
        }
        for (field, range) in &compiled.contents {
            self.build_content(field, range);
        }
        for repeat in &compiled.repeats {
            self.drop_others(repeat);
        }
        for node in compiled
            .removed
            .iter()
            .flat_map(|range| self.nodes(range))
            .collect::<Vec<_>>()
        {
            self.drop(node);
        }
        // Row tags are inserted at the very start and end, so inner repeats go first.
        for repeat in rows.into_iter().rev() {
            self.wrap_rows(repeat);
        }
        self.repair_cells(body);
        self.drop_unused_notes(body)?;
        self.file.package.prune();
        Ok(manifest)
    }

    fn fill_paragraph(&mut self, item: &Paragraph, segments: &Segments) {
        let node = self.node(&item.id);
        let tag = |tags: &Tags, segment: &Segment| match segment {
            Segment::Field { name, upper } => {
                tags.write(TagKind::Field, name, if *upper { UPPER } else { "" })
            }
            Segment::Text(text) => text.clone(),
        };
        if item.fixed.is_some() {
            // Placeholder for a picture: drop the old one, keep its position and alignment.
            let text = tag(&self.tags, &segments.list[0]);
            let placeholder = paragraph_like(self.dom(), node, &text);
            self.dom().insert_before(placeholder, node);
            self.dom().detach(node);
            self.file.nodes.insert(item.id.clone(), placeholder);
            return;
        }
        let values = segments
            .read(&item.text)
            .expect("labels were checked against the same text");
        for found in values.into_iter().rev() {
            let text = tag(&self.tags, &segments.list[found.segment]);
            replace_range(self.dom(), node, found.start, found.end, &text);
        }
    }

    /// Turns a content area into a group of sample paragraphs, one for each look found in the sample.
    fn build_content(&mut self, field: &str, range: &Range) {
        let first = self.node(range.first().id());
        let mut samples: Vec<(String, Node)> = Vec::new();
        for paragraph in range.items().iter().filter_map(Item::paragraph) {
            if paragraph.fixed.is_some() || paragraph.is_blank() {
                continue;
            }
            let (kind, level) = match &paragraph.list {
                Some(list) if list.kind == ListKind::Bullet => (BlockKind::Bullet, list.level),
                Some(list) => (BlockKind::Number, list.level),
                None if paragraph.bold || paragraph.heading.is_some() => (BlockKind::Title, 0),
                None => (BlockKind::Text, 0),
            };
            let variant = variant_of(kind, level);
            if samples.iter().all(|(other, _)| *other != variant) {
                samples.push((variant, self.node(&paragraph.id)));
            }
        }
        if samples.is_empty() {
            samples.push((String::new(), first));
        }
        for (variant, sample) in samples {
            let text = self.tags.write(TagKind::Field, field, &variant);
            let paragraph = paragraph_like(self.dom(), sample, &text);
            self.dom().insert_before(paragraph, first);
        }
        for node in self.nodes(range) {
            self.drop(node);
        }
    }

    fn wrap_blocks(&mut self, repeat: &RepeatInfo) {
        let (first, last) = (
            self.node(repeat.example.first().id()),
            self.node(repeat.example.last().id()),
        );
        let open = self.tag_line(first, TagKind::Open, &repeat.name);
        let close = self.tag_line(first, TagKind::Close, &repeat.name);
        let dom = self.dom();
        dom.insert_before(open, first);
        dom.insert_after(close, last);
        // Word merges adjacent tables into one, so keep an empty line between them.
        if dom.is(first, "tbl") && dom.is(last, "tbl") {
            let gap = dom.create(first, "p");
            dom.insert_after(gap, last);
        }
    }

    fn tag_line(&mut self, like: Node, kind: TagKind, name: &str) -> Node {
        let text = self.tags.write(kind, name, "");
        let dom = self.dom();
        let paragraph = dom.create(like, "p");
        let run = dom.create(like, "r");
        let content = dom.create(like, "t");
        dom.set_text(content, &text);
        dom.append(run, content);
        dom.append(paragraph, run);
        paragraph
    }

    fn wrap_rows(&mut self, repeat: &RepeatInfo) {
        let mut rows = self.nodes(&repeat.example);
        rows.retain(|&row| self.file.package.dom.parent(row).is_some());
        let (Some(&first), Some(&last)) = (rows.first(), rows.last()) else {
            return;
        };
        let open = self.tags.write(TagKind::Open, &repeat.name, "");
        let close = self.tags.write(TagKind::Close, &repeat.name, "");
        let dom = self.dom();
        if let Some(&head) = dom
            .children_named(first, "tc")
            .first()
            .and_then(|&cell| dom.child(cell, "p"))
            .as_ref()
        {
            replace_range(dom, head, 0, 0, &open);
        }
        if let Some(tail) = dom
            .children_named(last, "tc")
            .last()
            .and_then(|&cell| dom.children_named(cell, "p").pop())
        {
            let end = read_text(dom, tail).len();
            replace_range(dom, tail, end, end, &close);
        }
    }

    fn drop_others(&mut self, repeat: &RepeatInfo) {
        let RepeatInfo {
            region, example, ..
        } = repeat;
        for index in (region.from..example.from).chain(example.to + 1..region.to + 1) {
            let node = self.node(region.siblings[index].id());
            self.drop(node);
        }
    }

    fn drop(&mut self, node: Node) {
        let dom = self.dom();
        // A paragraph that carries section settings (page size, orientation) must stay; only its text goes.
        if dom.path(node, &["pPr", "sectPr"]).is_some() {
            for child in dom.children(node) {
                if !dom.is(child, "pPr") {
                    dom.detach(child);
                }
            }
        } else {
            dom.detach(node);
        }
    }

    /// Lists that only occur in the example: every instance has its own list starting from 1.
    fn own_lists(&self, repeat: &RepeatInfo, body: Node) -> Vec<String> {
        let dom = &self.file.package.dom;
        let example: HashSet<Node> = self.nodes(&repeat.example).into_iter().collect();
        let mut inside = Vec::new();
        let mut outside = HashSet::new();
        for paragraph in dom.find(body, &["p"]) {
            let Some(list) = dom
                .value(paragraph, &["pPr", "numPr", "numId"])
                .filter(|&id| id != "0")
            else {
                continue;
            };
            if std::iter::successors(Some(paragraph), |&node| dom.parent(node))
                .any(|node| example.contains(&node))
            {
                if !inside.iter().any(|other| other == list) {
                    inside.push(list.to_string());
                }
            } else {
                outside.insert(list);
            }
        }
        inside.retain(|list| !outside.contains(list.as_str()));
        inside
    }

    /// Word requires every cell to end with a paragraph.
    fn repair_cells(&mut self, body: Node) {
        for cell in self.dom().find(body, &["tc"]) {
            end_with_paragraph(self.dom(), cell);
        }
    }

    /// Notes of removed content live in a separate part and must be removed as well.
    fn drop_unused_notes(&mut self, body: Node) -> Result<()> {
        for kind in ["footnote", "endnote"] {
            let Some(part) = self
                .file
                .package
                .related(&self.file.main, &format!("{kind}s"))
            else {
                continue;
            };
            let root = self.file.package.root(&part)?;
            let dom = self.dom();
            let references = dom.find(body, &[&format!("{kind}Reference")]);
            let used: HashSet<String> = references
                .into_iter()
                .filter_map(|reference| dom.attr(reference, "id").map(String::from))
                .collect();
            for note in dom.children_named(root, kind) {
                // Separators have a type and are always needed.
                let normal = dom.attr(note, "type").is_none_or(|kind| kind == "normal");
                if normal && !dom.attr(note, "id").is_some_and(|id| used.contains(id)) {
                    dom.detach(note);
                }
            }
        }
        Ok(())
    }
}

pub fn end_with_paragraph(dom: &mut Dom, cell: Node) {
    if !dom
        .children(cell)
        .last()
        .is_some_and(|&last| dom.is(last, "p"))
    {
        let paragraph = dom.create(cell, "p");
        dom.append(cell, paragraph);
    }
}
