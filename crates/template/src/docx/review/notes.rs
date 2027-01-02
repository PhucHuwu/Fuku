//! Comments in Word, each at the words that it is about.

use std::collections::HashSet;

use unicode_normalization::UnicodeNormalization as _;

use super::{Note, Numbers, WORD, beside, written_by_word};
use crate::{
    docx::text::DETACHED,
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

const COMMENTS: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";

/// Where a letter stands: the text of a run, and the byte there.
#[derive(Clone, Copy)]
struct Place {
    text: Node,
    start: usize,
    end: usize,
}

/// The letters of a file, as somebody sees them who accepts everything.
struct Letters {
    letters: String,
    /// For each byte of `letters`.
    places: Vec<Place>,
}

impl Letters {
    fn of(dom: &Dom, body: Node, skip: &HashSet<Node>) -> Self {
        let (mut letters, mut places) = (String::new(), Vec::new());
        let blocks = dom.children(body).into_iter();
        for block in blocks.filter(|one| !skip.contains(one)) {
            let inside = dom.descend(block, |name| DETACHED.contains(&name) || name == "del");
            for text in inside.into_iter().filter(|&one| dom.is(one, "t")) {
                for (start, char) in dom.text(text).char_indices() {
                    if !char.is_alphanumeric() {
                        continue;
                    }
                    let end = start + char.len_utf8();
                    letters.extend(char.to_lowercase());
                    places.resize(letters.len(), Place { text, start, end });
                }
            }
        }
        Self { letters, places }
    }

    fn find(&self, quote: &str) -> Option<(Place, Place)> {
        let wanted = quote.nfc().filter(|char| char.is_alphanumeric());
        let wanted: String = wanted.flat_map(char::to_lowercase).collect();
        if wanted.is_empty() {
            return None;
        }
        let at = self.letters.find(&wanted)?;
        Some((self.places[at], self.places[at + wanted.len() - 1]))
    }
}

/// Cuts the element around a text in two, up to what stands in the paragraph. The text from `at` on comes into the
/// second one. Returns what stands before the cut and after it.
fn cut(
    dom: &mut Dom,
    text: Node,
    at: usize,
    numbers: &mut Numbers,
) -> (Option<Node>, Option<Node>) {
    let words = dom.text(text);
    let (first, second) = words.split_at(at);
    let (first, second) = (first.to_string(), second.to_string());
    // What goes into the second part, from the inside out.
    let mut before = Some(text);
    let mut after;
    if first.is_empty() {
        before = dom.previous(text).filter(|&one| !dom.is(one, "rPr"));
        after = Some(text);
    } else if second.is_empty() {
        after = dom.next(text);
    } else {
        let rest = dom.copy(text);
        dom.set_text(text, &first);
        dom.set_attr(text, "xml:space", "preserve");
        dom.set_text(rest, &second);
        dom.set_attr(rest, "xml:space", "preserve");
        dom.insert_after(rest, text);
        after = Some(rest);
    }
    let mut around = dom.parent(text);
    while let Some(node) = around.filter(|&node| matches!(dom.name(node), "r" | "ins")) {
        around = dom.parent(node);
        match (before, after) {
            (Some(_), Some(start)) => {
                let twin = dom.create(node, "r");
                let twin = if dom.is(node, "ins") {
                    let twin_mark = dom.create(node, "ins");
                    for (name, value) in dom.attributes(node).to_vec() {
                        dom.set_attr(twin_mark, &name, value);
                    }
                    dom.set_attr(twin_mark, "w:id", numbers.next());
                    twin_mark
                } else {
                    for (name, value) in dom.attributes(node).to_vec() {
                        dom.set_attr(twin, &name, value);
                    }
                    if let Some(look) = dom.child(node, "rPr") {
                        let look = dom.copy(look);
                        dom.append(twin, look);
                    }
                    twin
                };
                let mut next = Some(start);
                while let Some(one) = next {
                    next = dom.next(one);
                    dom.append(twin, one);
                }
                dom.insert_after(twin, node);
                (before, after) = (Some(node), Some(twin));
            }
            (None, _) => {
                before = dom.previous(node).filter(|&one| !is_look(dom, one));
                after = Some(node);
            }
            (_, None) => {
                before = Some(node);
                after = dom.next(node);
            }
        }
    }
    // In a link or a field, all of it is marked.
    while let Some(node) = around.filter(|&node| !dom.is(node, "p")) {
        around = dom.parent(node);
        (before, after) = (Some(node), Some(node));
    }
    (before, after)
}

fn is_look(dom: &Dom, node: Node) -> bool {
    matches!(dom.name(node), "rPr" | "pPr")
}

/// Returns how many notes are about words that are not there.
pub fn put(
    package: &mut Package,
    main: &str,
    root: Node,
    notes: &[Note],
    at: &str,
) -> Result<usize> {
    for old in package.relationships(main) {
        let kinds = [
            "comments",
            "commentsExtended",
            "commentsIds",
            "commentsExtensible",
        ];
        if kinds.contains(&old.kind.as_str()) {
            package.forget(&old);
        }
    }
    let dom = &mut package.dom;
    for old in dom.find(
        root,
        &["commentRangeStart", "commentRangeEnd", "commentReference"],
    ) {
        dom.detach(old);
    }
    if notes.is_empty() {
        return Ok(0);
    }
    let body = dom.child(root, "body").unwrap_or(root);
    let skip = written_by_word(dom, &dom.children(body));
    let mut numbers = Numbers::after(dom, root);
    let comments = dom.create_named("w:comments");
    dom.set_attr(comments, "xmlns:w", WORD);
    let mut loose = 0;
    for (id, note) in notes.iter().enumerate() {
        let id = id.to_string();
        // Each comment cuts runs, so the places of the letters are different after it.
        let letters = Letters::of(dom, body, &skip);
        let found = letters.find(&note.quote);
        let lost = found.is_none() && !note.quote.trim().is_empty();
        loose += usize::from(lost);
        // What is about the whole file stands at its first words.
        let whole = letters.places.first().map(|&first| (first, first));
        let Some((start, end)) = found.or(whole) else {
            continue;
        };
        // The end first, which leaves the start where it is.
        let (before, after) = cut(dom, end.text, end.end, &mut numbers);
        let close = marker(dom, "w:commentRangeEnd", &id);
        match (before, after) {
            (Some(before), _) => dom.insert_after(close, before),
            (None, Some(after)) => dom.insert_before(close, after),
            (None, None) => continue,
        }
        let reference = dom.create_named("w:r");
        let sign = marker(dom, "w:commentReference", &id);
        dom.append(reference, sign);
        dom.insert_after(reference, close);
        let (_, after) = cut(dom, start.text, start.start, &mut numbers);
        let open = marker(dom, "w:commentRangeStart", &id);
        if let Some(after) = after {
            dom.insert_before(open, after);
        }
        let text = match lost {
            true => format!("“{}”: {}", note.quote.trim(), note.text),
            false => note.text.clone(),
        };
        let comment = comment(dom, &id, &note.by, at, &text);
        dom.append(comments, comment);
    }
    let text = dom.serialize(comments);
    let name = package.add_part(&beside(main, "comments.xml"), COMMENTS, text.into_bytes());
    package.relate(main, "comments", &name);
    Ok(loose)
}

fn marker(dom: &mut Dom, name: &str, id: &str) -> Node {
    let marker = dom.create_named(name);
    dom.set_attr(marker, "w:id", id);
    marker
}

fn comment(dom: &mut Dom, id: &str, by: &str, at: &str, text: &str) -> Node {
    let comment = marker(dom, "w:comment", id);
    dom.set_attr(comment, "w:author", by);
    dom.set_attr(comment, "w:date", at);
    let initials = by.split_whitespace().filter_map(|word| word.chars().next());
    dom.set_attr(comment, "w:initials", initials.collect::<String>());
    for (number, line) in text.trim().lines().enumerate() {
        let paragraph = dom.create_named("w:p");
        let run = dom.create_named("w:r");
        if number == 0 {
            let sign = dom.create_named("w:annotationRef");
            dom.append(run, sign);
        }
        let words = dom.create_named("w:t");
        dom.set_attr(words, "xml:space", "preserve");
        dom.set_text(words, line);
        dom.append(run, words);
        dom.append(paragraph, run);
        dom.append(comment, paragraph);
    }
    comment
}
