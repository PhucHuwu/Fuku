//! A small mutable XML tree. All parts of a file share one arena, so a node id is unique in the whole file.
//!
//! Names keep the prefix they have in the file and namespace declarations are plain attributes.
//! That is what Office expects: attributes such as `mc:Ignorable` refer to prefixes by name.

use quick_xml::{Reader, XmlVersion, events::Event};

use crate::model::{Result, TemplateError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Node(u32);

#[derive(Clone, Debug)]
enum Data {
    Element {
        name: Box<str>,
        attributes: Vec<(Box<str>, String)>,
    },
    Text(String),
}

#[derive(Clone, Debug)]
struct Slot {
    parent: Option<Node>,
    previous: Option<Node>,
    next: Option<Node>,
    first: Option<Node>,
    last: Option<Node>,
    data: Data,
}

#[derive(Default)]
pub struct Dom {
    slots: Vec<Slot>,
}

/// Far deeper than any real document. Stops files that were made to exhaust the stack.
const DEEPEST: usize = 500;
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

impl Dom {
    pub fn parse(&mut self, xml: &str) -> Result<Node> {
        let broken = |detail: String| TemplateError::new(format!("File bị hỏng: {detail}"));
        let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
        let mut open: Vec<Node> = Vec::new();
        let mut root = None;
        loop {
            let event = reader
                .read_event()
                .map_err(|error| broken(error.to_string()))?;
            match event {
                Event::Start(ref tag) | Event::Empty(ref tag) => {
                    let mut attributes = Vec::new();
                    for attribute in tag.attributes().with_checks(false) {
                        let attribute = attribute.map_err(|error| broken(error.to_string()))?;
                        let value = attribute
                            .normalized_value(XmlVersion::Explicit1_0)
                            .map_err(|error| broken(error.to_string()))?;
                        attributes.push((attribute.key.as_ref().into(), value.into_owned()));
                    }
                    let node = self.insert(Data::Element {
                        name: tag.name().as_ref().into(),
                        attributes,
                    });
                    match open.last() {
                        Some(&parent) => self.append(parent, node),
                        None if root.is_none() => root = Some(node),
                        None => return Err(broken("có hai phần tử gốc".into())),
                    }
                    if matches!(event, Event::Start(_)) {
                        open.push(node);
                        if open.len() > DEEPEST {
                            return Err(broken("nội dung lồng nhau quá sâu".into()));
                        }
                    }
                }
                Event::End(_) => {
                    open.pop();
                }
                Event::Text(text) => self.append_text(&open, &text.xml10_content()),
                Event::CData(text) => self.append_text(&open, &text.xml10_content()),
                Event::GeneralRef(reference) => {
                    let resolved = match reference
                        .resolve_char_ref()
                        .map_err(|error| broken(error.to_string()))?
                    {
                        Some(char) => char.to_string(),
                        None => match &*reference {
                            "lt" => "<".into(),
                            "gt" => ">".into(),
                            "amp" => "&".into(),
                            "quot" => "\"".into(),
                            "apos" => "'".into(),
                            // Office files have no document type definition, so there are no other entities.
                            name => return Err(broken(format!("ký hiệu &{name}; không hợp lệ"))),
                        },
                    };
                    self.append_text(&open, &resolved);
                }
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
                Event::Eof => break,
            }
        }
        match root {
            Some(root) if open.is_empty() => Ok(root),
            _ => Err(broken("nội dung bị cắt ngang".into())),
        }
    }

    fn append_text(&mut self, open: &[Node], text: &str) {
        let Some(&parent) = open.last() else { return };
        // Entities split a run of text into several events.
        if let Some(last) = self.slot(parent).last
            && let Data::Text(content) = &mut self.slot_mut(last).data
        {
            content.push_str(text);
            return;
        }
        let node = self.insert(Data::Text(text.into()));
        self.append(parent, node);
    }

    pub fn serialize(&self, root: Node) -> String {
        let mut out = String::from(DECLARATION);
        self.write(root, &mut out);
        out
    }

    fn write(&self, node: Node, out: &mut String) {
        match &self.slot(node).data {
            Data::Text(text) => escape(text, false, out),
            Data::Element { name, attributes } => {
                out.push('<');
                out.push_str(name);
                for (key, value) in attributes {
                    out.push(' ');
                    out.push_str(key);
                    out.push_str("=\"");
                    escape(value, true, out);
                    out.push('"');
                }
                let mut next = self.slot(node).first;
                if next.is_none() {
                    out.push_str("/>");
                    return;
                }
                out.push('>');
                while let Some(child) = next {
                    self.write(child, out);
                    next = self.slot(child).next;
                }
                out.push_str("</");
                out.push_str(name);
                out.push('>');
            }
        }
    }

    // Reading

    /// Name without prefix. Empty for text.
    pub fn name(&self, node: Node) -> &str {
        local(self.full_name(node))
    }

    pub fn full_name(&self, node: Node) -> &str {
        match &self.slot(node).data {
            Data::Element { name, .. } => name,
            Data::Text(_) => "",
        }
    }

    pub fn is(&self, node: Node, name: &str) -> bool {
        is_local(self.full_name(node), name)
    }

    pub fn is_element(&self, node: Node) -> bool {
        matches!(self.slot(node).data, Data::Element { .. })
    }

    pub fn attributes(&self, node: Node) -> &[(Box<str>, String)] {
        match &self.slot(node).data {
            Data::Element { attributes, .. } => attributes,
            Data::Text(_) => &[],
        }
    }

    /// Attribute by name without prefix, so `attr(node, "val")` reads `w:val`.
    pub fn attr(&self, node: Node, name: &str) -> Option<&str> {
        self.attributes(node)
            .iter()
            .find(|(key, _)| is_local(key, name))
            .map(|(_, value)| value.as_str())
    }

    /// Full name of an attribute that leads to another part, such as `r:id`.
    pub fn link_name(&self, node: Node) -> Option<String> {
        let mut names = self.attributes(node).iter().map(|(name, _)| name);
        names
            .find(|name| name.ends_with(":id"))
            .map(|name| name.to_string())
    }

    pub fn parent(&self, node: Node) -> Option<Node> {
        self.slot(node).parent
    }

    /// Next sibling element.
    pub fn next(&self, node: Node) -> Option<Node> {
        std::iter::successors(self.slot(node).next, |&n| self.slot(n).next)
            .find(|&n| self.is_element(n))
    }

    /// Previous sibling element.
    pub fn previous(&self, node: Node) -> Option<Node> {
        std::iter::successors(self.slot(node).previous, |&n| self.slot(n).previous)
            .find(|&n| self.is_element(n))
    }

    fn all_children(&self, node: Node) -> impl Iterator<Item = Node> + '_ {
        std::iter::successors(self.slot(node).first, |&n| self.slot(n).next)
    }

    /// Child elements. Collected, so the tree can be changed while going through them.
    pub fn children(&self, node: Node) -> Vec<Node> {
        self.all_children(node)
            .filter(|&n| self.is_element(n))
            .collect()
    }

    pub fn children_named(&self, node: Node, name: &str) -> Vec<Node> {
        self.all_children(node)
            .filter(|&n| self.is(n, name))
            .collect()
    }

    pub fn child(&self, node: Node, name: &str) -> Option<Node> {
        self.all_children(node).find(|&n| self.is(n, name))
    }

    /// Follows names downwards, e.g. `path(paragraph, &["pPr", "numPr", "numId"])`.
    pub fn path(&self, node: Node, names: &[&str]) -> Option<Node> {
        names
            .iter()
            .try_fold(node, |node, name| self.child(node, name))
    }

    /// The `val` attribute at the end of a path.
    pub fn value(&self, node: Node, names: &[&str]) -> Option<&str> {
        self.attr(self.path(node, names)?, "val")
    }

    /// The next node inside `root` in document order.
    fn after(&self, mut node: Node, root: Node, enter: bool) -> Option<Node> {
        if enter && let Some(first) = self.slot(node).first {
            return Some(first);
        }
        while node != root {
            let slot = self.slot(node);
            if slot.next.is_some() {
                return slot.next;
            }
            node = slot.parent?;
        }
        None
    }

    fn inside(&self, root: Node, skip: impl Fn(&str) -> bool) -> impl Iterator<Item = Node> {
        let next = move |&node: &Node| self.after(node, root, !skip(self.name(node)));
        std::iter::successors(self.slot(root).first, next).filter(|&node| self.is_element(node))
    }

    /// All descendant elements in document order. The content of elements for which `skip` is true is left out.
    pub fn descend(&self, node: Node, skip: impl Fn(&str) -> bool) -> Vec<Node> {
        self.inside(node, skip).collect()
    }

    pub fn find(&self, node: Node, names: &[&str]) -> Vec<Node> {
        let named = |&node: &Node| names.iter().any(|name| self.is(node, name));
        self.inside(node, |_| false).filter(named).collect()
    }

    pub fn has(&self, node: Node, names: &[&str]) -> bool {
        let mut inside = self.inside(node, |_| false);
        inside.any(|node| names.iter().any(|name| self.is(node, name)))
    }

    /// The closest enclosing element with this name, including the node itself.
    pub fn closest(&self, node: Node, name: &str) -> Option<Node> {
        std::iter::successors(Some(node), |&n| self.parent(n)).find(|&n| self.is(n, name))
    }

    pub fn text(&self, node: Node) -> String {
        let mut out = String::new();
        self.collect_text(node, &mut out);
        out
    }

    fn collect_text(&self, node: Node, out: &mut String) {
        match &self.slot(node).data {
            Data::Text(text) => out.push_str(text),
            Data::Element { .. } => self
                .all_children(node)
                .for_each(|child| self.collect_text(child, out)),
        }
    }

    // Changing

    /// A new element with the same prefix as an existing one.
    pub fn create(&mut self, like: Node, name: &str) -> Node {
        let full = match self.full_name(like).split_once(':') {
            Some((prefix, _)) => format!("{prefix}:{name}"),
            None => name.to_string(),
        };
        self.create_named(&full)
    }

    pub fn create_named(&mut self, full_name: &str) -> Node {
        self.insert(Data::Element {
            name: full_name.into(),
            attributes: Vec::new(),
        })
    }

    /// Sets an attribute by its full name.
    pub fn set_attr(&mut self, node: Node, name: &str, value: impl Into<String>) {
        if let Data::Element { attributes, .. } = &mut self.slot_mut(node).data {
            match attributes.iter_mut().find(|(key, _)| &**key == name) {
                Some((_, old)) => *old = value.into(),
                None => attributes.push((name.into(), value.into())),
            }
        }
    }

    pub fn remove_attr(&mut self, node: Node, name: &str) {
        if let Data::Element { attributes, .. } = &mut self.slot_mut(node).data {
            attributes.retain(|(key, _)| &**key != name);
        }
    }

    /// Replaces everything inside an element with text.
    pub fn set_text(&mut self, node: Node, text: &str) {
        for child in self.all_children(node).collect::<Vec<_>>() {
            self.detach(child);
        }
        if !text.is_empty() {
            let content = self.insert(Data::Text(text.into()));
            self.append(node, content);
        }
    }

    pub fn append(&mut self, parent: Node, node: Node) {
        self.detach(node);
        let last = self.slot(parent).last;
        self.link(node, parent, last, None);
    }

    pub fn prepend(&mut self, parent: Node, node: Node) {
        self.detach(node);
        let first = self.slot(parent).first;
        self.link(node, parent, None, first);
    }

    pub fn insert_before(&mut self, node: Node, reference: Node) {
        self.detach(node);
        let Slot {
            parent, previous, ..
        } = *self.slot(reference);
        self.link(
            node,
            parent.expect("reference is in the tree"),
            previous,
            Some(reference),
        );
    }

    pub fn insert_after(&mut self, node: Node, reference: Node) {
        self.detach(node);
        let Slot { parent, next, .. } = *self.slot(reference);
        self.link(
            node,
            parent.expect("reference is in the tree"),
            Some(reference),
            next,
        );
    }

    /// Takes a node out of the tree.
    pub fn detach(&mut self, node: Node) {
        let Slot {
            parent,
            previous,
            next,
            ..
        } = *self.slot(node);
        let Some(parent) = parent else { return };
        match previous {
            Some(previous) => self.slot_mut(previous).next = next,
            None => self.slot_mut(parent).first = next,
        }
        match next {
            Some(next) => self.slot_mut(next).previous = previous,
            None => self.slot_mut(parent).last = previous,
        }
        let slot = self.slot_mut(node);
        (slot.parent, slot.previous, slot.next) = (None, None, None);
    }

    /// Removes an element but keeps what is inside `content`, which is the element itself or a part of it.
    pub fn unwrap(&mut self, node: Node, content: Node) {
        for child in self.all_children(content).collect::<Vec<_>>() {
            self.insert_before(child, node);
        }
        self.detach(node);
    }

    /// A deep copy that is not in the tree yet.
    pub fn copy(&mut self, node: Node) -> Node {
        let data = self.slot(node).data.clone();
        let copy = self.insert(data);
        for child in self.all_children(node).collect::<Vec<_>>() {
            let child = self.copy(child);
            self.append(copy, child);
        }
        copy
    }

    fn insert(&mut self, data: Data) -> Node {
        let node = Node(u32::try_from(self.slots.len()).expect("fewer than 4 billion nodes"));
        self.slots.push(Slot {
            parent: None,
            previous: None,
            next: None,
            first: None,
            last: None,
            data,
        });
        node
    }

    fn link(&mut self, node: Node, parent: Node, previous: Option<Node>, next: Option<Node>) {
        let slot = self.slot_mut(node);
        (slot.parent, slot.previous, slot.next) = (Some(parent), previous, next);
        match previous {
            Some(previous) => self.slot_mut(previous).next = Some(node),
            None => self.slot_mut(parent).first = Some(node),
        }
        match next {
            Some(next) => self.slot_mut(next).previous = Some(node),
            None => self.slot_mut(parent).last = Some(node),
        }
    }

    fn slot(&self, node: Node) -> &Slot {
        &self.slots[node.0 as usize]
    }

    fn slot_mut(&mut self, node: Node) -> &mut Slot {
        &mut self.slots[node.0 as usize]
    }
}

impl Clone for Dom {
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
        }
    }
}

fn local(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

/// Whether a name is `local` apart from its prefix.
fn is_local(name: &str, local: &str) -> bool {
    let prefix = name.strip_suffix(local);
    prefix.is_some_and(|prefix| prefix.is_empty() || prefix.ends_with(':'))
}

fn escape(text: &str, attribute: bool, out: &mut String) {
    for char in text.chars() {
        match char {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\r' => out.push_str("&#13;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\t' if attribute => out.push_str("&#9;"),
            _ => out.push(char),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(xml: &str) -> String {
        let mut dom = Dom::default();
        let root = dom.parse(xml).unwrap();
        dom.serialize(root)
            .strip_prefix(DECLARATION)
            .unwrap()
            .to_string()
    }

    #[test]
    fn keeps_what_office_wrote() {
        let xml = r#"<w:p xmlns:w="urn:w" xmlns:mc="urn:mc" mc:Ignorable="w14 w15"><w:r a="1 &amp; 2 &lt;&quot;&#10;x"><w:t xml:space="preserve"> Đặt &lt;lịch&gt; &amp; khám </w:t></w:r><w:br/></w:p>"#;
        assert_eq!(round_trip(xml), xml);
        assert_eq!(
            round_trip("<a>x&#225;y<![CDATA[<b>]]></a>"),
            "<a>xáy&lt;b&gt;</a>"
        );
    }

    #[test]
    fn rejects_broken_xml() {
        let nested = |depth: usize| "<a>".repeat(depth) + &"</a>".repeat(depth);
        assert_eq!(round_trip(&nested(400)).matches("<a").count(), 400);
        for xml in ["<a><b></a>", "<a>", "", "<a/><b/>", "<a>&nope;</a>"] {
            assert!(Dom::default().parse(xml).is_err(), "{xml}");
        }
        assert!(Dom::default().parse(&nested(100_000)).is_err());
    }

    #[test]
    fn edits_the_tree() {
        let mut dom = Dom::default();
        let root = dom
            .parse("<x:a><x:b><x:c>1</x:c>2</x:b><x:d/></x:a>")
            .unwrap();
        let b = dom.child(root, "b").unwrap();
        let copy = dom.copy(b);
        dom.append(root, copy);
        dom.unwrap(b, b);
        let e = dom.create(root, "e");
        dom.set_attr(e, "x:val", "7");
        dom.insert_after(e, dom.child(root, "c").unwrap());
        assert_eq!(dom.value(root, &["e"]), Some("7"));
        let text = dom.serialize(root);
        assert!(
            text.ends_with(
                r#"<x:a><x:c>1</x:c><x:e x:val="7"/>2<x:d/><x:b><x:c>1</x:c>2</x:b></x:a>"#
            ),
            "{text}"
        );
        let names: Vec<_> = dom
            .descend(root, |name| name == "b")
            .into_iter()
            .map(|n| dom.name(n).to_string())
            .collect();
        assert_eq!(names, ["c", "e", "d", "b"]);
    }
}
