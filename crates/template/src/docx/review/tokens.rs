//! Cuts paragraphs into words and signs, and puts them together again with what is new and what is gone.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
};

use similar::{Algorithm, DiffOp, capture_diff_slices};

use super::{Numbers, Pictures, Signed};
use crate::ooxml::dom::{Dom, Node};

/// The smallest part of a paragraph that can be new or gone.
#[derive(Clone, Debug)]
pub struct Token {
    /// Two tokens with the same key look the same to a reader.
    pub key: String,
    kind: What,
}

#[derive(Clone, Debug)]
enum What {
    /// A part of the text in a run.
    Text(Node),
    /// Something else in a run, such as a picture or a line break.
    Piece(Node, Node),
    /// Things between which nothing can change, such as a link or a field.
    Whole(Vec<Node>),
    /// What nobody sees, such as a bookmark.
    Silent(Node),
}

/// Percent of the letters of a paragraph that are the same. Below that, all of it counts as replaced.
const LEAST_SAME: usize = 35;

fn words(text: &str) -> Vec<&str> {
    let kind = |char: char| match char {
        char if char.is_alphanumeric() => 0,
        char if char.is_whitespace() => 1,
        _ => 2,
    };
    let (mut found, mut start, mut last) = (Vec::new(), 0, None);
    for (at, char) in text.char_indices() {
        let now = kind(char);
        if last.is_some_and(|last| last != now || now == 2) {
            found.push(&text[start..at]);
            start = at;
        }
        last = Some(now);
    }
    if start < text.len() {
        found.push(&text[start..]);
    }
    found
}

/// What tells a picture from others. Those that float, such as the boxes of a cover, always count as the same.
fn picture(dom: &Dom, node: Node, pictures: &Pictures) -> String {
    if dom.is(node, "drawing") && dom.child(node, "inline").is_some() {
        let all = dom.descend(node, |_| false).into_iter();
        let ids = all.filter_map(|one| dom.attr(one, "embed"));
        let mut hasher = DefaultHasher::new();
        for id in ids {
            pictures.get(id).map(|(_, data)| data).hash(&mut hasher);
        }
        return format!("\u{1}picture {:x}", hasher.finish());
    }
    format!("\u{1}{}", dom.name(node))
}

pub fn tokens(dom: &Dom, paragraph: Node, pictures: &Pictures) -> Vec<Token> {
    let mut found: Vec<Token> = Vec::new();
    // The runs of a field that has begun, and how many are open.
    let (mut field, mut depth) = (Vec::new(), 0usize);
    for child in dom.children(paragraph) {
        if dom.is(child, "pPr") {
            continue;
        }
        let begun = depth > 0;
        for one in dom.find(child, &["fldChar"]) {
            match dom.attr(one, "fldCharType") {
                Some("begin") => depth += 1,
                Some("end") => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if begun || depth > 0 {
            field.push(child);
            if depth == 0 {
                found.push(whole(dom, std::mem::take(&mut field)));
            }
            continue;
        }
        match dom.name(child) {
            "r" => run(dom, child, pictures, &mut found),
            "bookmarkStart" | "bookmarkEnd" | "proofErr" => found.push(Token {
                key: String::new(),
                kind: What::Silent(child),
            }),
            _ => found.push(whole(dom, vec![child])),
        }
    }
    if !field.is_empty() {
        found.push(whole(dom, field));
    }
    found
}

fn whole(dom: &Dom, nodes: Vec<Node>) -> Token {
    let text: String = nodes.iter().map(|&node| seen(dom, node)).collect();
    let key = format!("\u{1}{} {text}", dom.name(nodes[0]));
    Token {
        key,
        kind: What::Whole(nodes),
    }
}

/// The text of something, without the codes of fields.
fn seen(dom: &Dom, node: Node) -> String {
    let texts = dom.find(node, &["t"]).into_iter();
    texts.map(|text| dom.text(text)).collect()
}

fn run(dom: &Dom, run: Node, pictures: &Pictures, found: &mut Vec<Token>) {
    for piece in dom.children(run) {
        let key = match dom.name(piece) {
            "rPr" | "lastRenderedPageBreak" => continue,
            "t" => {
                let text = dom.text(piece).replace('\n', " ");
                found.extend(words(&text).into_iter().map(|word| Token {
                    key: word.into(),
                    kind: What::Text(run),
                }));
                continue;
            }
            "drawing" | "pict" | "object" | "AlternateContent" => picture(dom, piece, pictures),
            name => format!("\u{1}{name}"),
        };
        found.push(Token {
            key,
            kind: What::Piece(run, piece),
        });
    }
}

impl Token {
    fn is_silent(&self) -> bool {
        matches!(self.kind, What::Silent(_))
    }

    /// Letters and digits, or something that is no text.
    fn is_read(&self) -> bool {
        self.key.starts_with('\u{1}') || self.key.contains(char::is_alphanumeric)
    }

    fn weight(&self) -> usize {
        match self.key.starts_with('\u{1}') {
            true => 1,
            false => self
                .key
                .chars()
                .filter(|char| char.is_alphanumeric())
                .count(),
        }
    }
}

/// What a reader sees of some tokens.
pub fn key(tokens: &[Token]) -> String {
    tokens.iter().map(|token| &token.key[..]).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Same,
    New,
    Gone,
}

/// What happened to the words of a paragraph. Ranges of the old tokens are only for what is gone.
fn compare(old: &[Token], new: &[Token]) -> Vec<(State, Range<usize>)> {
    let keys = |tokens: &[Token]| -> Vec<String> {
        tokens.iter().map(|token| token.key.clone()).collect()
    };
    let whole = || vec![(State::Gone, 0..old.len()), (State::New, 0..new.len())];
    let changes = capture_diff_slices(Algorithm::Myers, &keys(old), &keys(new));
    let weight = |tokens: &[Token]| tokens.iter().map(Token::weight).sum::<usize>();
    let same = changes
        .iter()
        .filter(|one| matches!(one, DiffOp::Equal { .. }));
    let same: usize = same.map(|one| weight(&new[one.new_range()])).sum();
    if same * 100 < weight(old).max(weight(new)) * LEAST_SAME {
        return whole();
    }
    // A space that stayed between two words that changed is not worth a place of its own.
    let last = changes.len().saturating_sub(1);
    let mut groups: Vec<(bool, Range<usize>, Range<usize>)> = Vec::new();
    for (at, change) in changes.iter().enumerate() {
        let (from, to) = (change.old_range(), change.new_range());
        let equal = matches!(change, DiffOp::Equal { .. });
        let between = at > 0 && at < last && !new[to.clone()].iter().any(Token::is_read);
        let equal = equal && !between;
        match groups.last_mut() {
            Some((known, old, new)) if *known == equal => {
                old.end = from.end;
                new.end = to.end;
            }
            _ => groups.push((equal, from, to)),
        }
    }
    let mut found = Vec::new();
    for (equal, from, to) in groups {
        if equal {
            found.push((State::Same, to));
            continue;
        }
        if !from.is_empty() {
            found.push((State::Gone, from));
        }
        if !to.is_empty() {
            found.push((State::New, to));
        }
    }
    found
}

/// Writes tracked changes into a file.
pub struct Pen<'a> {
    pub signed: Signed<'a>,
    pub numbers: Numbers,
}

impl Pen<'_> {
    /// An element that says that something is new or gone.
    pub fn mark(&mut self, dom: &mut Dom, state: State) -> Node {
        let mark = dom.create_named(if state == State::New {
            "w:ins"
        } else {
            "w:del"
        });
        dom.set_attr(mark, "w:id", self.numbers.next());
        dom.set_attr(mark, "w:author", self.signed.by);
        dom.set_attr(mark, "w:date", self.signed.at);
        mark
    }

    /// Gives a paragraph the words of two versions of it. Returns whether they are different.
    pub fn merge(&mut self, dom: &mut Dom, paragraph: Node, old: &[Token], new: &[Token]) -> bool {
        let loud = |tokens: &[Token]| -> Vec<Token> {
            let loud = tokens.iter().filter(|token| !token.is_silent());
            loud.cloned().collect()
        };
        let before = loud(old);
        let after = loud(new);
        if key(&before) == key(&after) {
            return false;
        }
        // Where the silent ones stand between the others.
        let mut silent: Vec<(usize, Node)> = Vec::new();
        let mut count = 0;
        for token in new {
            match token.kind {
                What::Silent(node) => silent.push((count, node)),
                _ => count += 1,
            }
        }
        let parts = compare(&before, &after);
        for child in dom.children(paragraph) {
            if !dom.is(child, "pPr") {
                dom.detach(child);
            }
        }
        let mut silent = silent.into_iter().peekable();
        for (state, range) in parts {
            if state == State::Gone {
                self.write(dom, paragraph, &before[range], state);
                continue;
            }
            let mut start = range.start;
            while let Some((at, node)) = silent.next_if(|(at, _)| *at < range.end) {
                self.write(dom, paragraph, &after[start..at.max(start)], state);
                dom.append(paragraph, node);
                start = at.max(start);
            }
            self.write(dom, paragraph, &after[start..range.end], state);
        }
        for (_, node) in silent {
            dom.append(paragraph, node);
        }
        true
    }

    fn write(&mut self, dom: &mut Dom, paragraph: Node, tokens: &[Token], state: State) {
        let mut place = paragraph;
        let mut rest = tokens;
        while let Some(first) = rest.first() {
            let run = match &first.kind {
                What::Text(run) | What::Piece(run, _) => *run,
                What::Whole(nodes) => {
                    place = paragraph;
                    for &node in nodes {
                        self.whole(dom, paragraph, node, state);
                    }
                    rest = &rest[1..];
                    continue;
                }
                What::Silent(_) => {
                    rest = &rest[1..];
                    continue;
                }
            };
            let own = |token: &&Token| match token.kind {
                What::Text(one) | What::Piece(one, _) => one == run,
                _ => false,
            };
            let count = rest.iter().take_while(own).count();
            let (now, later) = rest.split_at(count);
            rest = later;
            if place == paragraph && state != State::Same {
                place = self.mark(dom, state);
                dom.append(paragraph, place);
            }
            let copy = written(dom, run, now, state);
            dom.append(place, copy);
        }
    }

    fn whole(&mut self, dom: &mut Dom, paragraph: Node, node: Node, state: State) {
        let node = dom.copy(node);
        if state == State::Same {
            dom.append(paragraph, node);
            return;
        }
        if state == State::Gone {
            forget(dom, node);
        }
        // Only runs and formulas can stand in a mark. In a link, the mark is inside.
        if matches!(dom.name(node), "r" | "oMath" | "oMathPara") {
            let mark = self.mark(dom, state);
            dom.append(mark, node);
            dom.append(paragraph, mark);
            return;
        }
        dom.append(paragraph, node);
        for run in dom.find(node, &["r"]) {
            let inside = dom
                .parent(run)
                .is_some_and(|one| dom.is(one, "ins") || dom.is(one, "del"));
            if inside || dom.closest(run, "drawing").is_some() {
                continue;
            }
            let mark = self.mark(dom, state);
            dom.insert_before(mark, run);
            dom.detach(run);
            dom.append(mark, run);
        }
        // A link that is gone leads nowhere.
        if state == State::Gone && dom.is(node, "hyperlink") {
            dom.unwrap(node, node);
        }
    }
}

/// A run with some of what another one has.
fn written(dom: &mut Dom, run: Node, tokens: &[Token], state: State) -> Node {
    let copy = dom.create_named("w:r");
    if let Some(look) = dom.child(run, "rPr") {
        let look = dom.copy(look);
        dom.append(copy, look);
    }
    let mut text = String::new();
    let flush = |dom: &mut Dom, text: &mut String| {
        if text.is_empty() {
            return;
        }
        let name = if state == State::Gone {
            "w:delText"
        } else {
            "w:t"
        };
        let node = dom.create_named(name);
        dom.set_attr(node, "xml:space", "preserve");
        dom.set_text(node, text);
        dom.append(copy, node);
        text.clear();
    };
    for token in tokens {
        match &token.kind {
            What::Text(_) => text.push_str(&token.key),
            What::Piece(_, piece) => {
                flush(dom, &mut text);
                let piece = dom.copy(*piece);
                dom.append(copy, piece);
            }
            _ => {}
        }
    }
    flush(dom, &mut text);
    copy
}

/// Texts that are gone have other names.
fn forget(dom: &mut Dom, node: Node) {
    for one in dom.find(node, &["t", "instrText"]) {
        let text = dom.text(one);
        let name = match dom.name(one) {
            "t" => "w:delText",
            _ => "w:delInstrText",
        };
        let gone = dom.create_named(name);
        dom.set_attr(gone, "xml:space", "preserve");
        dom.set_text(gone, &text);
        dom.insert_before(gone, one);
        dom.detach(one);
    }
}
