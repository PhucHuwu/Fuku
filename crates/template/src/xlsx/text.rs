//! Text of cells, drawings, headers and footers, and changes to it.

use std::sync::LazyLock;

use regex::Regex;

use crate::ooxml::dom::{Dom, Node};

/// A stretch of text and where it lives: a `t` element, or a line break.
struct Piece {
    element: Node,
    start: usize,
    end: usize,
}

/// Text of a cell (its `is` element) or of a paragraph in a drawing.
pub fn read_text(dom: &Dom, container: Node) -> String {
    read(dom, container).0
}

fn read(dom: &Dom, container: Node) -> (String, Vec<Piece>) {
    let mut text = String::new();
    let mut pieces = Vec::new();
    // Pronunciation hints (rPh) are not part of the text.
    for element in dom.descend(container, |name| matches!(name, "rPr" | "pPr" | "rPh")) {
        let start = text.len();
        match dom.name(element) {
            "t" => text.push_str(&dom.text(element)),
            "br" => text.push('\n'),
            _ => continue,
        }
        pieces.push(Piece {
            element,
            start,
            end: text.len(),
        });
    }
    (text, pieces)
}

/// Replaces a range of the text. The new text looks like the longest part of the text it replaces.
/// An empty range means insertion.
pub fn replace_range(dom: &mut Dom, container: Node, start: usize, end: usize, text: &str) {
    let (_, pieces) = read(dom, container);
    let touched: Vec<&Piece> = if start == end {
        let at = |piece: &&Piece| {
            dom.is(piece.element, "t") && piece.start <= start && start <= piece.end
        };
        pieces.iter().find(at).into_iter().collect()
    } else {
        pieces
            .iter()
            .filter(|piece| piece.start < end && start < piece.end)
            .collect()
    };
    let overlap = |piece: &Piece| end.min(piece.end) - start.max(piece.start);
    let host = touched
        .iter()
        .filter(|piece| dom.is(piece.element, "t"))
        .max_by_key(|piece| (overlap(piece), std::cmp::Reverse(piece.start)))
        .map(|piece| piece.element);
    if host.is_none() && !text.is_empty() {
        append(dom, container, text);
    }
    for piece in touched {
        if !dom.is(piece.element, "t") {
            dom.detach(piece.element);
            continue;
        }
        let mut content = dom.text(piece.element);
        let range = start.max(piece.start) - piece.start..end.min(piece.end) - piece.start;
        content.replace_range(
            range,
            if host == Some(piece.element) {
                text
            } else {
                ""
            },
        );
        set_text(dom, piece.element, &content);
        if content.is_empty() {
            drop_piece(dom, piece.element);
        }
    }
}

fn append(dom: &mut Dom, container: Node, text: &str) {
    let content = dom.create(container, "t");
    set_text(dom, content, text);
    if dom.is(container, "is") {
        return dom.append(container, content);
    }
    let run = dom.create(container, "r");
    let format = dom.child(container, "endParaRPr");
    dom.append(run, content);
    match format {
        Some(format) => dom.insert_before(run, format),
        None => dom.append(container, run),
    }
}

fn set_text(dom: &mut Dom, element: Node, text: &str) {
    dom.set_text(element, text);
    // Drawings keep spaces without being told.
    let in_cell = dom.closest(element, "is").is_some();
    if in_cell && (text.trim().len() != text.len() || text.contains('\n')) {
        dom.set_attr(element, "xml:space", "preserve");
    }
}

fn drop_piece(dom: &mut Dom, element: Node) {
    match dom.parent(element).filter(|&run| dom.is(run, "r")) {
        Some(run) => dom.detach(run),
        None => dom.detach(element),
    }
}

/// The element that holds the text of a cell. Turns the cell into a text cell if it is none.
pub fn text_of_cell(dom: &mut Dom, cell: Node) -> Node {
    if let Some(text) = dom.child(cell, "is") {
        return text;
    }
    clear(dom, cell);
    let text = dom.create(cell, "is");
    dom.append(cell, text);
    dom.set_attr(cell, "t", "inlineStr");
    text
}

pub fn set_number(dom: &mut Dom, cell: Node, value: f64) {
    set_value(dom, cell, &format!("{value}"));
}

pub fn set_boolean(dom: &mut Dom, cell: Node, value: bool) {
    set_value(dom, cell, if value { "1" } else { "0" });
    dom.set_attr(cell, "t", "b");
}

fn set_value(dom: &mut Dom, cell: Node, value: &str) {
    clear(dom, cell);
    let content = dom.create(cell, "v");
    dom.set_text(content, value);
    dom.append(cell, content);
}

/// Empties a cell but keeps its look.
pub fn clear(dom: &mut Dom, cell: Node) {
    for child in dom.children(cell) {
        dom.detach(child);
    }
    for attribute in ["t", "cm", "vm"] {
        dom.remove_attr(cell, attribute);
    }
}

static ESCAPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"_x([0-9A-Fa-f]{4})_").unwrap());

/// Excel writes characters that XML does not allow as _x0007_, and "\r\n" as "_x000D_\n".
pub fn unescape(text: &str) -> String {
    let decode = |found: &regex::Captures| {
        let code = u32::from_str_radix(&found[1], 16).unwrap_or_default();
        char::from_u32(code)
            .filter(|&char| char == '\t' || char == '\n' || char >= ' ')
            .map_or(String::new(), String::from)
    };
    ESCAPE.replace_all(text, decode).into_owned()
}

/// Keeps Excel from reading a part of the text as an escaped character.
pub fn escape(text: &str) -> String {
    ESCAPE.replace_all(text, "_x005F_x${1}_").into_owned()
}

/// One of the three sections of a header or footer, e.g. "Trang &P" in `&L&"Arial,Bold"&9Dự án A&RTrang &P`.
#[derive(Debug, PartialEq, Eq)]
pub struct Section {
    /// 'L', 'C' or 'R'.
    pub place: char,
    /// Text without codes for its look. Codes such as &P for the page number stay.
    pub text: String,
    /// For every character of `text`: where it is in the original.
    origins: Vec<(usize, usize)>,
}

pub fn header_sections(raw: &str) -> Vec<Section> {
    static LOOK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^&(?:"[^"]*"|\d+|K(?:[0-9A-Fa-f]{6}|\d\d[+-]\d{3})|[BIUESXYOH])"#).unwrap()
    });
    let mut sections = Vec::new();
    let mut current = Section {
        place: 'C',
        text: String::new(),
        origins: Vec::new(),
    };
    let mut at = 0;
    while let Some(first) = raw[at..].chars().next() {
        let rest = &raw[at..];
        let mut push = |text: &str, length: usize| {
            for char in text.chars() {
                current.text.push(char);
                current.origins.push((at, at + length));
            }
            length
        };
        at += match rest.chars().nth(1).filter(|_| first == '&') {
            Some(place @ ('L' | 'C' | 'R')) => {
                let next = Section {
                    place,
                    text: String::new(),
                    origins: Vec::new(),
                };
                sections.push(std::mem::replace(&mut current, next));
                2
            }
            Some('&') => push("&", 2),
            Some(_) if LOOK.is_match(rest) => LOOK.find(rest).map_or(0, |found| found.len()),
            _ => push(first.encode_utf8(&mut [0; 4]), first.len_utf8()),
        };
    }
    sections.push(current);
    sections.retain(|section| !section.text.trim().is_empty());
    sections
}

impl Section {
    /// Replaces a range of `text` in the original.
    pub fn replace(&self, raw: &str, start: usize, end: usize, text: &str) -> String {
        let chars = |bytes: usize| self.text[..bytes].chars().count();
        let from = self.origins[chars(start)].0;
        let to = self.origins[chars(end) - 1].1;
        // Digits after a code would be read as a font size.
        let digits = raw[..from].ends_with(|char: char| char.is_ascii_digit())
            && text.starts_with(|char: char| char.is_ascii_digit());
        let gap = if digits { " " } else { "" };
        format!(
            "{}{gap}{}{}",
            &raw[..from],
            text.replace('&', "&&"),
            &raw[to..]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(xml: &str, start: usize, end: usize, text: &str) -> String {
        let mut dom = Dom::default();
        let root = dom.parse(xml).unwrap();
        replace_range(&mut dom, root, start, end, text);
        dom.serialize(root)
            .lines()
            .skip(1)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn replaces_text_and_keeps_its_look() {
        let xml = "<is><r><t>Tên: A</t></r><r><rPr><b/></rPr><t>BCD</t></r><r><t>E</t></r><rPh><t>x</t></rPh></is>";
        assert_eq!(
            edit(xml, 6, 11, "Mới"),
            r#"<is><r><t xml:space="preserve">Tên: </t></r><r><rPr><b/></rPr><t>Mới</t></r><rPh><t>x</t></rPh></is>"#
        );
        assert_eq!(
            edit("<is><t>ab</t></is>", 0, 0, "x\ny"),
            "<is><t xml:space=\"preserve\">x\nyab</t></is>"
        );
        assert_eq!(edit("<is><t>ab</t></is>", 2, 2, "x"), "<is><t>abx</t></is>");
        assert_eq!(edit("<is/>", 0, 0, "x"), "<is><t>x</t></is>");
        assert_eq!(
            edit(
                "<a:p><a:r><a:t>Cũ</a:t></a:r><a:br/><a:r><a:t>B</a:t></a:r><a:endParaRPr/></a:p>",
                0,
                6,
                "Mới"
            ),
            "<a:p><a:r><a:t>Mới</a:t></a:r><a:endParaRPr/></a:p>"
        );
        assert_eq!(
            edit("<a:p><a:endParaRPr/></a:p>", 0, 0, "x"),
            "<a:p><a:r><a:t>x</a:t></a:r><a:endParaRPr/></a:p>"
        );
    }

    #[test]
    fn reads_and_edits_headers() {
        let raw = r#"&L&"Times New Roman,Bold"&9Dự án A && B&C&KFF0000&10&A&RTrang &P/&N"#;
        let sections = header_sections(raw);
        let found: Vec<_> = sections
            .iter()
            .map(|section| (section.place, section.text.as_str()))
            .collect();
        assert_eq!(
            found,
            [('L', "Dự án A & B"), ('C', "&A"), ('R', "Trang &P/&N")]
        );
        let start = "Dự án ".len();
        let edited = sections[0].replace(raw, start, sections[0].text.len(), "X & Y");
        assert_eq!(
            edited,
            r#"&L&"Times New Roman,Bold"&9Dự án X && Y&C&KFF0000&10&A&RTrang &P/&N"#
        );
        assert_eq!(
            header_sections("&9Tên")[0].replace("&9Tên", 0, "Tên".len(), "2026"),
            "&9 2026"
        );
        assert!(header_sections("&L&\"Arial\"&9 ").is_empty());
    }

    #[test]
    fn escapes_what_excel_would_decode() {
        assert_eq!(unescape("a_x000D_\nb_x0007__x005F_"), "a\nb_");
        assert_eq!(
            unescape(&escape("cột _x0041_ và _x_")),
            "cột _x0041_ và _x_"
        );
    }
}
