//! Text of paragraphs and changes to it.

use crate::ooxml::dom::{Dom, Node};

/// Elements with their own content, not part of the line of text.
pub const DETACHED: [&str; 8] = [
    "drawing",
    "pict",
    "object",
    "AlternateContent",
    "pPr",
    "rPr",
    "oMath",
    "oMathPara",
];

/// A stretch of text and where it lives in the file: a w:t element, or w:tab, w:br...
struct Piece {
    element: Node,
    start: usize,
    end: usize,
}

struct Text {
    raw: String,
    pieces: Vec<Piece>,
}

/// Text of a paragraph, without the text of boxes anchored to it.
pub fn read_text(dom: &Dom, paragraph: Node) -> String {
    read(dom, paragraph).raw
}

fn read(dom: &Dom, paragraph: Node) -> Text {
    let mut out = Text {
        raw: String::new(),
        pieces: Vec::new(),
    };
    for element in dom.descend(paragraph, |name| DETACHED.contains(&name)) {
        if !dom
            .parent(element)
            .is_some_and(|parent| dom.is(parent, "r"))
        {
            continue;
        }
        let start = out.raw.len();
        match dom.name(element) {
            // A line break inside the XML source is not a line break in the document.
            "t" => out.raw.push_str(&dom.text(element).replace('\n', " ")),
            // Page and column breaks are not text.
            "br" if !matches!(dom.attr(element, "type"), Some("page" | "column")) => {
                out.raw.push('\n')
            }
            "cr" => out.raw.push('\n'),
            "tab" | "ptab" => out.raw.push('\t'),
            "noBreakHyphen" => out.raw.push('-'),
            _ => continue,
        }
        out.pieces.push(Piece {
            element,
            start,
            end: out.raw.len(),
        });
    }
    out
}

/// Replaces a range of the text and keeps the formatting and everything around it.
/// An empty range means insertion. The new text may have several lines.
pub fn replace_range(dom: &mut Dom, paragraph: Node, start: usize, end: usize, text: &str) {
    let current = read(dom, paragraph);
    if start == end {
        return insert(dom, paragraph, &current, start, text);
    }
    let touched: Vec<&Piece> = current
        .pieces
        .iter()
        .filter(|piece| piece.start < end && piece.end > start)
        .collect();
    // Old links must not stick to the new text.
    for piece in &touched {
        let run = dom.parent(piece.element).expect("text is in a run");
        if let Some(link) = dom.parent(run).filter(|&node| dom.is(node, "hyperlink")) {
            dom.unwrap(link, link);
        }
    }
    let host = longest_run(dom, &current, start, end);
    let mut placed = false;
    for &&Piece {
        element,
        start: from,
        end: to,
    } in &touched
    {
        let here = !placed && dom.parent(element) == host;
        let new = if here { text } else { "" };
        if dom.is(element, "t") {
            splice(
                dom,
                element,
                start.max(from) - from,
                end.min(to) - from,
                new,
            );
        } else {
            if !new.is_empty() {
                let added = new_text(dom, element, new);
                dom.insert_after(added, element);
                expand_controls(dom, added);
            }
            dom.detach(element);
        }
        placed |= here;
    }
    for piece in touched {
        drop_empty(dom, piece.element);
    }
}

fn insert(dom: &mut Dom, paragraph: Node, current: &Text, at: usize, text: &str) {
    let before = current
        .pieces
        .iter()
        .rfind(|piece| piece.start < at && piece.end >= at);
    let after = current
        .pieces
        .iter()
        .find(|piece| piece.start <= at && piece.end > at);
    for piece in [before, after].into_iter().flatten() {
        if dom.is(piece.element, "t") {
            return splice(dom, piece.element, at - piece.start, at - piece.start, text);
        }
    }
    let added = new_text(dom, paragraph, text);
    match (before, after) {
        (Some(piece), _) => dom.insert_after(added, piece.element),
        (None, Some(piece)) => dom.insert_before(added, piece.element),
        (None, None) => {
            let run = dom.create(paragraph, "r");
            if let Some(format) = mark_format(dom, paragraph) {
                dom.append(run, format);
            }
            dom.append(run, added);
            dom.append(paragraph, run);
        }
    }
    expand_controls(dom, added);
}

/// The run with most of the text of a paragraph.
pub fn main_run(dom: &Dom, paragraph: Node) -> Option<Node> {
    let text = read(dom, paragraph);
    longest_run(dom, &text, 0, text.raw.len())
}

/// New text takes the formatting of the longest run in the replaced range.
fn longest_run(dom: &Dom, text: &Text, start: usize, end: usize) -> Option<Node> {
    let mut lengths: Vec<(Node, usize)> = Vec::new();
    for piece in text
        .pieces
        .iter()
        .filter(|piece| piece.start < end && piece.end > start)
    {
        let run = dom.parent(piece.element)?;
        let length = text.raw[start.max(piece.start)..end.min(piece.end)]
            .chars()
            .count();
        match lengths.iter_mut().find(|(node, _)| *node == run) {
            Some((_, total)) => *total += length,
            None => lengths.push((run, length)),
        }
    }
    let longest = lengths.iter().map(|&(_, length)| length).max()?;
    lengths
        .into_iter()
        .find(|&(_, length)| length == longest)
        .map(|(run, _)| run)
}

/// Formatting of the paragraph mark, which Word applies to text typed into an empty paragraph.
fn mark_format(dom: &mut Dom, paragraph: Node) -> Option<Node> {
    let format = dom.path(paragraph, &["pPr", "rPr"])?;
    Some(dom.copy(format))
}

fn splice(dom: &mut Dom, element: Node, from: usize, to: usize, text: &str) {
    let mut content = dom.text(element);
    content.replace_range(from..to, text);
    set_text(dom, element, &content);
    if text.contains(['\n', '\t']) {
        expand_controls(dom, element);
    }
}

pub fn set_text(dom: &mut Dom, element: Node, text: &str) {
    dom.set_text(element, text);
    if text.trim().len() != text.len() {
        dom.set_attr(element, "xml:space", "preserve");
    }
}

/// Word ignores line breaks inside w:t; they have to be w:br elements.
fn expand_controls(dom: &mut Dom, element: Node) {
    for piece in dom.text(element).split_inclusive(['\n', '\t']) {
        let line = piece.trim_end_matches(['\n', '\t']);
        if !line.is_empty() {
            let text = new_text(dom, element, line);
            dom.insert_before(text, element);
        }
        if line.len() < piece.len() {
            let control = dom.create(element, if piece.ends_with('\n') { "br" } else { "tab" });
            dom.insert_before(control, element);
        }
    }
    dom.detach(element);
}

fn new_text(dom: &mut Dom, like: Node, text: &str) -> Node {
    let element = dom.create(like, "t");
    set_text(dom, element, text);
    element
}

fn drop_empty(dom: &mut Dom, element: Node) {
    let Some(run) = dom.parent(element) else {
        return;
    };
    if dom.is(element, "t") && dom.text(element).is_empty() {
        dom.detach(element);
        if dom.children(run).iter().all(|&child| dom.is(child, "rPr")) {
            dom.detach(run);
        }
    }
}

/// A new paragraph that looks like the sample but only contains the given text.
pub fn paragraph_like(dom: &mut Dom, sample: Node, text: &str) -> Node {
    let paragraph = dom.create(sample, "p");
    if let Some(properties) = dom.child(sample, "pPr") {
        let copy = dom.copy(properties);
        for section in dom.children_named(copy, "sectPr") {
            dom.detach(section);
        }
        dom.append(paragraph, copy);
    }
    let current = read(dom, sample);
    let run = dom.create(sample, "r");
    let format = match longest_run(dom, &current, 0, current.raw.len()) {
        Some(longest) => dom.child(longest, "rPr").map(|format| dom.copy(format)),
        None => mark_format(dom, sample),
    };
    if let Some(format) = format {
        dom.append(run, format);
    }
    let content = new_text(dom, run, text);
    dom.append(run, content);
    expand_controls(dom, content);
    dom.append(paragraph, run);
    paragraph
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(xml: &str, start: usize, end: usize, text: &str) -> String {
        let mut dom = Dom::default();
        let paragraph = dom.parse(xml).unwrap();
        replace_range(&mut dom, paragraph, start, end, text);
        dom.serialize(paragraph).lines().skip(1).collect()
    }

    #[test]
    fn replaces_text_across_runs() {
        let xml = "<w:p><w:r><w:t>Tên: A</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>BC</w:t><w:br/><w:t>D</w:t></w:r><w:r><w:t>E</w:t></w:r></w:p>";
        // The longest run in the range gives the formatting.
        assert_eq!(
            edit(xml, 6, 12, "x"),
            r#"<w:p><w:r><w:t xml:space="preserve">Tên: </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>x</w:t></w:r></w:p>"#
        );
        assert_eq!(
            edit("<w:p><w:r><w:t>ab</w:t></w:r></w:p>", 1, 1, "x\ny"),
            "<w:p><w:r><w:t>ax</w:t><w:br/><w:t>yb</w:t></w:r></w:p>"
        );
    }

    #[test]
    fn types_into_an_empty_paragraph() {
        assert_eq!(
            edit("<w:p><w:pPr><w:rPr><w:i/></w:rPr></w:pPr></w:p>", 0, 0, "x"),
            "<w:p><w:pPr><w:rPr><w:i/></w:rPr></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t>x</w:t></w:r></w:p>"
        );
    }

    #[test]
    fn drops_old_links_around_new_text() {
        let xml = r#"<w:p><w:hyperlink r:id="rId1"><w:r><w:t>cũ</w:t></w:r></w:hyperlink></w:p>"#;
        assert_eq!(
            edit(xml, 0, 3, "mới"),
            "<w:p><w:r><w:t>mới</w:t></w:r></w:p>"
        );
    }
}
