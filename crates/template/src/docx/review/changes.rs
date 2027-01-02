//! What is different between two Word files, as Word itself would have marked it.

use std::collections::HashMap;

use similar::{Algorithm, DiffOp, capture_diff_slices};

use super::{
    Numbers, Pictures, Signed, WORD, beside, pictures,
    tokens::{Pen, State, Token, key, tokens},
    written_by_word,
};
use crate::{
    docx::order,
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// How far a paragraph or a row is looked for among others that have changed.
const REACH: usize = 40;
const NUMBERING: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";

/// A paragraph, or a table, or a row of one.
struct Block {
    node: Node,
    key: String,
}

type Pair = (Option<usize>, Option<usize>);

struct Tracker<'a> {
    pen: Pen<'a>,
    old: Pictures,
    new: Pictures,
    /// Lists of the older file that go on in the newer one.
    lists: HashMap<String, String>,
    /// What came from the older file.
    gone: Vec<Node>,
    count: usize,
}

/// Returns how many paragraphs and rows are different.
pub fn track(
    package: &mut Package,
    main: &str,
    root: Node,
    old: &[u8],
    signed: Signed,
) -> Result<usize> {
    let mut before = Package::open(old)?;
    let old_main = before.main_part()?;
    before.root(&old_main)?;
    let pictures_before = pictures(&before, &old_main);
    let after = pictures(package, main);
    let dom = &mut package.dom;
    // Both are in one tree from here on. What the older one refers to is brought along at the end.
    let old_root = dom.parse(&before.text(&old_main))?;
    for (name, value) in dom.attributes(old_root).to_vec() {
        if name.starts_with("xmlns:") && dom.attr(root, &name).is_none() {
            dom.set_attr(root, &name, value);
        }
    }
    let body = |dom: &Dom, root: Node| dom.child(root, "body").unwrap_or(root);
    let (old_body, body) = (body(dom, old_root), body(dom, root));
    let mut tracker = Tracker {
        pen: Pen {
            signed,
            numbers: Numbers::after(dom, root),
        },
        old: pictures_before,
        new: after,
        lists: HashMap::new(),
        gone: Vec::new(),
        count: 0,
    };
    let own = |dom: &Dom, body: Node| -> Vec<Node> {
        let all = dom.children(body);
        let skip = written_by_word(dom, &all);
        all.into_iter().filter(|one| !skip.contains(one)).collect()
    };
    let (from, to) = (own(dom, old_body), own(dom, body));
    tracker.blocks(dom, body, &from, &to, false);
    let Tracker {
        gone,
        mut lists,
        old,
        count,
        ..
    } = tracker;
    bring_pictures(package, main, body, &old);
    number_pictures(&mut package.dom, body);
    bring_lists(package, main, &mut before, &old_main, &gone, &mut lists)?;
    Ok(count)
}

/// Whether two things are the same one, before and after a change.
fn alike(before: &str, after: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|char: char| !char.is_alphanumeric());
        let words = words.filter(|word| !word.is_empty());
        words.map(str::to_lowercase).collect()
    };
    let (old, mut new) = (words(before), words(after));
    let longest = old.len().max(new.len());
    let common = old.iter().filter(|word| {
        let at = new.iter().position(|one| one == *word);
        at.map(|at| new.swap_remove(at)).is_some()
    });
    longest > 0 && common.count() * 2 >= longest
}

fn paired(old: &[Block], new: &[Block], alike: impl Fn(&Block, &Block) -> bool) -> Vec<Pair> {
    let keys = |blocks: &[Block]| -> Vec<String> {
        blocks.iter().map(|block| block.key.clone()).collect()
    };
    let mut pairs = Vec::new();
    for change in capture_diff_slices(Algorithm::Patience, &keys(old), &keys(new)) {
        let (before, after) = (change.old_range(), change.new_range());
        if let DiffOp::Equal { .. } = change {
            pairs.extend(before.zip(after).map(|(old, new)| (Some(old), Some(new))));
            continue;
        }
        let mut next = after.start;
        for at in before {
            let found = (next..after.end)
                .take(REACH)
                .find(|&other| alike(&old[at], &new[other]));
            let Some(found) = found else {
                pairs.push((Some(at), None));
                continue;
            };
            pairs.extend((next..found).map(|new| (None, Some(new))));
            pairs.push((Some(at), Some(found)));
            next = found + 1;
        }
        pairs.extend((next..after.end).map(|new| (None, Some(new))));
    }
    pairs
}

/// A cell has to end with a paragraph that stays, so its last ones belong together when both are different.
fn join_last(pairs: &mut Vec<Pair>) {
    let end = pairs
        .iter()
        .rposition(|(old, new)| old.is_some() && new.is_some());
    let start = end.map_or(0, |end| end + 1);
    let last = |side: fn(&Pair) -> Option<usize>| {
        let at = pairs[start..].iter().rposition(|pair| side(pair).is_some());
        at.map(|at| start + at)
    };
    let (Some(old), Some(new)) = (last(|pair| pair.0), last(|pair| pair.1)) else {
        return;
    };
    let both = (pairs[old].0, pairs[new].1);
    pairs.remove(old.max(new));
    pairs.remove(old.min(new));
    pairs.push(both);
}

fn cells(dom: &Dom, row: Node) -> Vec<Node> {
    dom.children_named(row, "tc")
}

fn columns(dom: &Dom, table: Node) -> usize {
    dom.child(table, "tblGrid")
        .map_or(0, |grid| dom.children_named(grid, "gridCol").len())
}

fn list_of(dom: &Dom, paragraph: Node) -> Option<Node> {
    dom.path(paragraph, &["pPr", "numPr", "numId"])
}

impl Tracker<'_> {
    fn words(&self, dom: &Dom, paragraph: Node, old: bool) -> Vec<Token> {
        tokens(dom, paragraph, if old { &self.old } else { &self.new })
    }

    fn key(&self, dom: &Dom, node: Node, old: bool) -> String {
        match dom.name(node) {
            "p" => key(&self.words(dom, node, old)),
            "tbl" => {
                let rows = dom.children_named(node, "tr").into_iter();
                let rows: Vec<String> = rows.map(|row| self.key(dom, row, old)).collect();
                format!("\u{2}{}", rows.join("\n"))
            }
            "tr" => {
                let cells = cells(dom, node).into_iter();
                let cells: Vec<String> = cells.map(|cell| self.key(dom, cell, old)).collect();
                cells.join("\t")
            }
            "tc" => {
                let inside = dom.children(node).into_iter();
                let inside = inside.filter(|&one| !dom.is(one, "tcPr"));
                let inside: Vec<String> = inside.map(|one| self.key(dom, one, old)).collect();
                inside.join("\n")
            }
            name => format!("\u{2}{name}"),
        }
    }

    fn all(&self, dom: &Dom, nodes: &[Node], old: bool) -> Vec<Block> {
        let block = |&node| Block {
            node,
            key: self.key(dom, node, old),
        };
        nodes.iter().map(block).collect()
    }

    /// Puts what is gone between what is there, and marks what is new. `cell` is for what stands in a cell of a table.
    fn blocks(&mut self, dom: &mut Dom, parent: Node, old: &[Node], new: &[Node], cell: bool) {
        let (old, new) = (self.all(dom, old, true), self.all(dom, new, false));
        let same = |before: &Block, after: &Block| {
            let table = dom.is(before.node, "tbl");
            dom.name(before.node) == dom.name(after.node)
                && (!table || columns(dom, before.node) == columns(dom, after.node))
                && alike(&before.key, &after.key)
        };
        let mut pairs = paired(&old, &new, same);
        let text = |blocks: &[Block]| blocks.iter().all(|one| dom.is(one.node, "p"));
        let cell = cell && text(&old) && text(&new);
        if cell {
            join_last(&mut pairs);
        }
        let order = self.place(dom, parent, &old, &new, &pairs);
        if cell {
            self.shift_marks(dom, &order);
        }
    }

    /// Returns everything that is in the file now, in its order.
    fn place(
        &mut self,
        dom: &mut Dom,
        parent: Node,
        old: &[Block],
        new: &[Block],
        pairs: &[Pair],
    ) -> Vec<(State, Node)> {
        let mut waiting: Vec<Node> = Vec::new();
        let mut order: Vec<(State, Node)> = Vec::new();
        for &(before, after) in pairs {
            let before = before.map(|at| &old[at]);
            let Some(after) = after.map(|at| &new[at]) else {
                if let Some(before) = before {
                    self.mark(dom, before.node, State::Gone);
                    waiting.push(before.node);
                    order.push((State::Gone, before.node));
                }
                continue;
            };
            for node in waiting.drain(..) {
                dom.insert_before(node, after.node);
            }
            match before {
                Some(before) => {
                    self.remember(dom, before.node, after.node);
                    if before.key != after.key {
                        self.change(dom, before.node, after.node);
                    }
                    order.push((State::Same, after.node));
                }
                None => {
                    self.mark(dom, after.node, State::New);
                    order.push((State::New, after.node));
                }
            }
        }
        let last = order.iter().rev().find(|(state, _)| *state != State::Gone);
        let mut last = last.map(|(_, node)| *node);
        for node in waiting {
            match last {
                Some(last) => dom.insert_after(node, last),
                None => dom.prepend(parent, node),
            }
            last = Some(node);
        }
        order
    }

    /// Lists go on with the numbers that they have now.
    fn remember(&mut self, dom: &Dom, old: Node, new: Node) {
        let number = |node| list_of(dom, node).and_then(|one| dom.attr(one, "val"));
        if let (Some(old), Some(new)) = (number(old), number(new)) {
            self.lists.entry(old.into()).or_insert_with(|| new.into());
        }
    }

    fn change(&mut self, dom: &mut Dom, old: Node, new: Node) {
        match dom.name(new) {
            "p" => {
                let (before, after) = (self.words(dom, old, true), self.words(dom, new, false));
                self.count += usize::from(self.pen.merge(dom, new, &before, &after));
            }
            "tbl" => {
                let rows = |node| dom.children_named(node, "tr");
                let old = self.all(dom, &rows(old), true);
                let rows = self.all(dom, &rows(new), false);
                let pairs = paired(&old, &rows, |old, new| same_row(dom, old, new));
                self.place(dom, new, &old, &rows, &pairs);
            }
            "tr" => {
                let count = self.count;
                for (old, new) in cells(dom, old).into_iter().zip(cells(dom, new)) {
                    let inside = |cell| -> Vec<Node> {
                        let all = dom.children(cell).into_iter();
                        all.filter(|&one| matches!(dom.name(one), "p" | "tbl"))
                            .collect()
                    };
                    let (from, to) = (inside(old), inside(new));
                    self.blocks(dom, new, &from, &to, true);
                }
                self.count = count + 1;
            }
            _ => {}
        }
    }

    /// Everything in this is new, or gone.
    fn mark(&mut self, dom: &mut Dom, node: Node, state: State) {
        if state == State::Gone && dom.is(node, "p") {
            self.gone.push(node);
        }
        match dom.name(node) {
            "p" => {
                let words = self.words(dom, node, state == State::Gone);
                if state == State::Gone {
                    self.count += usize::from(self.pen.merge(dom, node, &words, &[]));
                } else {
                    self.count += usize::from(self.pen.merge(dom, node, &[], &words));
                }
                self.mark_end(dom, node, state);
            }
            "tbl" => {
                for row in dom.children_named(node, "tr") {
                    self.mark(dom, row, state);
                }
            }
            "tr" => {
                let count = self.count;
                let mark = self.pen.mark(dom, state);
                let properties = order::properties(dom, node, "trPr");
                dom.append(properties, mark);
                for cell in cells(dom, node) {
                    for one in dom.children(cell) {
                        self.mark(dom, one, state);
                    }
                }
                self.count = count + 1;
            }
            _ => {}
        }
    }

    /// The end of a paragraph itself is new or gone.
    fn mark_end(&mut self, dom: &mut Dom, paragraph: Node, state: State) {
        let properties = order::properties(dom, paragraph, "pPr");
        let look = match dom.child(properties, "rPr") {
            Some(look) => look,
            None => order::set(dom, properties, "rPr", &[]),
        };
        let mark = self.pen.mark(dom, state);
        dom.prepend(look, mark);
    }

    /// The last paragraph of a cell cannot go, only what is in it. So the one before loses its end instead.
    fn shift_marks(&mut self, dom: &mut Dom, order: &[(State, Node)]) {
        let Some(stays) = order.iter().rposition(|(state, _)| *state == State::Same) else {
            return;
        };
        let Some(&(state, last)) = order[stays + 1..].last() else {
            return;
        };
        if let Some(look) = dom.path(last, &["pPr", "rPr"]) {
            for name in ["ins", "del"] {
                if let Some(mark) = dom.child(look, name) {
                    dom.detach(mark);
                }
            }
        }
        self.mark_end(dom, order[stays].1, state);
    }
}

/// Rows with an id in their first cell are the same when that is the same.
fn same_row(dom: &Dom, old: &Block, new: &Block) -> bool {
    if cells(dom, old.node).len() != cells(dom, new.node).len() {
        return false;
    }
    let id = |row: &Block| {
        let id = row.key.split('\t').next().unwrap_or_default().trim();
        let named = id.contains(char::is_alphabetic) && id.contains(char::is_numeric);
        (named && !id.contains(char::is_whitespace)).then(|| id.to_lowercase())
    };
    match (id(old), id(new)) {
        (Some(old), Some(new)) => old == new,
        _ => alike(&old.key, &new.key),
    }
}

/// Pictures that are gone are still shown, so the file needs them.
fn bring_pictures(package: &mut Package, main: &str, root: Node, old: &Pictures) {
    let known: HashMap<Vec<u8>, String> = pictures(package, main)
        .into_iter()
        .map(|(id, (_, data))| (data, id))
        .collect();
    let mut ids: HashMap<String, String> = HashMap::new();
    for gone in package.dom.find(root, &["del"]) {
        for one in package.dom.descend(gone, |_| false) {
            if let Some(id) = package.dom.attr(one, "embed").map(String::from) {
                let new = ids.get(&id).cloned().or_else(|| {
                    let (name, data) = old.get(&id)?;
                    let known = known.get(data).cloned();
                    Some(known.unwrap_or_else(|| {
                        let ending = name.rsplit('.').next().unwrap_or("png").to_lowercase();
                        let kind = match &ending[..] {
                            "jpg" => "image/jpeg".into(),
                            "svg" => "image/svg+xml".into(),
                            ending => format!("image/{ending}"),
                        };
                        let name = beside(main, &format!("media/gone1.{ending}"));
                        let name = package.add_part(&name, &kind, data.clone());
                        package.relate(main, "image", &name)
                    }))
                });
                match new {
                    Some(new) => {
                        package.dom.set_attr(one, "r:embed", new.as_str());
                        ids.insert(id, new);
                    }
                    None => drop_run(&mut package.dom, one),
                }
            } else if matches!(package.dom.name(one), "chart" | "relIds" | "imagedata") {
                drop_run(&mut package.dom, one);
            }
        }
    }
}

fn drop_run(dom: &mut Dom, inside: Node) {
    if let Some(run) = dom.closest(inside, "r") {
        dom.detach(run);
    }
}

/// Word wants a number of its own for every picture.
fn number_pictures(dom: &mut Dom, root: Node) {
    for (at, one) in dom.find(root, &["docPr"]).into_iter().enumerate() {
        dom.set_attr(one, "id", (at + 1).to_string());
    }
}

/// Lists that are gone as a whole keep their bullets and numbers.
fn bring_lists(
    package: &mut Package,
    main: &str,
    before: &mut Package,
    old_main: &str,
    gone: &[Node],
    lists: &mut HashMap<String, String>,
) -> Result<()> {
    for &paragraph in gone {
        let Some(list) = list_of(&package.dom, paragraph) else {
            continue;
        };
        let number = package.dom.attr(list, "val").unwrap_or("0").to_string();
        if number == "0" {
            continue;
        }
        if !lists.contains_key(&number) {
            let new = bring_list(package, main, before, old_main, &number)?;
            lists.insert(number.clone(), new.unwrap_or_else(|| "0".into()));
        }
        package.dom.set_attr(list, "w:val", lists[&number].as_str());
    }
    Ok(())
}

fn bring_list(
    package: &mut Package,
    main: &str,
    before: &mut Package,
    old_main: &str,
    number: &str,
) -> Result<Option<String>> {
    let Some(part) = before.related(old_main, "numbering") else {
        return Ok(None);
    };
    let old = before.root(&part)?;
    let find = |dom: &Dom, root, name: &str, id: &str, value: &str| {
        let all = dom.children_named(root, name).into_iter();
        let mut all = all.filter(|&one| dom.attr(one, id) == Some(value));
        all.next()
    };
    let num = find(&before.dom, old, "num", "numId", number);
    let kind = num.and_then(|num| before.dom.value(num, &["abstractNumId"]));
    let kind = kind.and_then(|kind| find(&before.dom, old, "abstractNum", "abstractNumId", kind));
    let (Some(num), Some(kind)) = (num, kind) else {
        return Ok(None);
    };
    let (num, kind) = (before.dom.serialize(num), before.dom.serialize(kind));
    let part = match package.related(main, "numbering") {
        Some(part) => part,
        None => {
            let empty = format!(r#"<w:numbering xmlns:w="{WORD}"/>"#);
            let name = beside(main, "numbering.xml");
            let name = package.add_part(&name, NUMBERING, empty.into_bytes());
            package.relate(main, "numbering", &name);
            name
        }
    };
    let root = package.root(&part)?;
    let dom = &mut package.dom;
    let free = |dom: &Dom, name: &str, id: &str| {
        let all = dom.children_named(root, name).into_iter();
        let all = all.filter_map(|one| dom.attr(one, id)?.parse::<u32>().ok());
        (all.max().unwrap_or(0) + 1).to_string()
    };
    let (num, kind) = (dom.parse(&num)?, dom.parse(&kind)?);
    let (num_id, kind_id) = (
        free(dom, "num", "numId"),
        free(dom, "abstractNum", "abstractNumId"),
    );
    dom.set_attr(num, "w:numId", num_id.as_str());
    dom.set_attr(kind, "w:abstractNumId", kind_id.as_str());
    if let Some(link) = dom.child(num, "abstractNumId") {
        dom.set_attr(link, "w:val", kind_id);
    }
    // Word would take it for the same list by these.
    order::unset(dom, kind, &["nsid", "tmpl"]);
    match dom.child(root, "num") {
        Some(first) => dom.insert_before(kind, first),
        None => dom.append(root, kind),
    }
    match dom.children_named(root, "num").last() {
        Some(&last) => dom.insert_after(num, last),
        None => dom.append(root, num),
    }
    Ok(Some(num_id))
}
