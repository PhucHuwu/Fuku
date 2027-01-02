//! JSON and YAML with the lines that everything stands on, so that it can be cited.

use std::{collections::HashMap, fmt::Write as _, ops::Range, sync::LazyLock};

use regex::Regex;
use saphyr_parser::{Event, Parser, ScalarStyle, Span};

/// Deeper files are made to break programs.
const DEEPEST: usize = 200;
/// Aliases in YAML can make a small file as large as they like.
const MOST_NODES: usize = 3_000_000;

#[derive(Clone, Debug)]
pub(super) struct Node {
    /// Which of the files it stands in. 0 is the one that was asked for.
    pub file: usize,
    /// Lines, from 1.
    pub first: usize,
    pub last: usize,
    /// Where it stands in the text. Only known in JSON.
    pub at: Range<usize>,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    /// `quoted` is always a text. Anything else may also be a number, `true`, `false` or `null`.
    Word {
        text: String,
        quoted: bool,
    },
    List(Vec<Node>),
    Map(Vec<Entry>),
}

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub key: String,
    pub line: usize,
    pub node: Node,
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?$").expect("it is valid")
});

impl Node {
    fn new(value: Value, first: usize) -> Self {
        Self {
            file: 0,
            first,
            last: first,
            at: 0..0,
            value,
        }
    }

    pub fn word(text: &str, quoted: bool) -> Self {
        let text = text.into();
        Self::new(Value::Word { text, quoted }, 0)
    }

    pub fn map(entries: Vec<(String, Self)>) -> Self {
        let entries = entries.into_iter();
        let entry = |(key, node)| Entry { key, line: 0, node };
        Self::new(Value::Map(entries.map(entry).collect()), 0)
    }

    pub fn list(items: Vec<Self>) -> Self {
        Self::new(Value::List(items), 0)
    }

    pub fn entries(&self) -> &[Entry] {
        match &self.value {
            Value::Map(entries) => entries,
            _ => &[],
        }
    }

    pub fn items(&self) -> &[Self] {
        match &self.value {
            Value::List(items) => items,
            _ => &[],
        }
    }

    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries().iter().find(|entry| entry.key == key)
    }

    pub fn get(&self, key: &str) -> Option<&Self> {
        self.entry(key).map(|entry| &entry.node)
    }

    pub fn is_null(&self) -> bool {
        let Value::Word { text, quoted } = &self.value else {
            return false;
        };
        !quoted && matches!(&text[..], "" | "~" | "null" | "Null" | "NULL")
    }

    /// Any single value as it is written.
    pub fn said(&self) -> Option<&str> {
        match &self.value {
            Value::Word { text, .. } if !self.is_null() => Some(text),
            _ => None,
        }
    }

    /// The value of a key, or nothing.
    pub fn text(&self, key: &str) -> String {
        let text = self.get(key).and_then(Self::said);
        text.unwrap_or_default().trim().into()
    }

    pub fn truth(&self, key: &str) -> Option<bool> {
        match self.get(key)?.said()? {
            "true" | "True" | "TRUE" => Some(true),
            "false" | "False" | "FALSE" => Some(false),
            _ => None,
        }
    }

    fn write(&self, out: &mut String, depth: usize) {
        let line = |out: &mut String, depth| {
            let _ = write!(out, "\n{:1$}", "", 2 * depth);
        };
        match &self.value {
            Value::Word { text, quoted } => {
                let plain = !quoted
                    && (matches!(&text[..], "true" | "false" | "null") || NUMBER.is_match(text));
                match () {
                    () if self.is_null() => out.push_str("null"),
                    () if plain => out.push_str(text),
                    () => out.push_str(&quote(text)),
                }
            }
            Value::List(items) if items.is_empty() => out.push_str("[]"),
            Value::Map(entries) if entries.is_empty() => out.push_str("{}"),
            Value::List(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    out.push_str(if index > 0 { "," } else { "" });
                    line(out, depth + 1);
                    item.write(out, depth + 1);
                }
                line(out, depth);
                out.push(']');
            }
            Value::Map(entries) => {
                out.push('{');
                for (index, entry) in entries.iter().enumerate() {
                    out.push_str(if index > 0 { "," } else { "" });
                    line(out, depth + 1);
                    let _ = write!(out, "{}: ", quote(&entry.key));
                    entry.node.write(out, depth + 1);
                }
                line(out, depth);
                out.push('}');
            }
        }
    }

    /// As JSON with a line for everything.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out
    }
}

pub(super) fn quote(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Reads JSON, and whatever is not JSON as YAML.
pub(super) fn parse(text: &str) -> Option<Node> {
    let start = text.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    match start.chars().next()? {
        '{' | '[' => json(text).or_else(|| yaml(text)),
        _ => yaml(text),
    }
}

pub(super) fn json(text: &str) -> Option<Node> {
    let mut json = Json {
        text,
        at: 0,
        line: 1,
    };
    let node = json.value(0)?;
    json.space();
    (json.at == text.len()).then_some(node)
}

struct Json<'a> {
    text: &'a str,
    at: usize,
    line: usize,
}

impl Json<'_> {
    fn next(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        loop {
            match self.next() {
                Some(b'\n') => self.line += 1,
                Some(b' ' | b'\t' | b'\r') => {}
                _ if self.text[self.at..].starts_with('\u{feff}') => self.at += 2,
                _ => return,
            }
            self.at += 1;
        }
    }

    fn take(&mut self, sign: u8) -> bool {
        self.space();
        let found = self.next() == Some(sign);
        self.at += usize::from(found);
        found
    }

    fn string(&mut self) -> Option<String> {
        let bytes = self.text.as_bytes();
        let start = self.at;
        let mut end = start + 1;
        loop {
            match bytes.get(end)? {
                b'"' => break,
                b'\\' => end += 2,
                b'\n' => return None,
                _ => end += 1,
            }
        }
        self.at = end + 1;
        let whole = self.text.get(start..=end)?;
        // Tabs do not belong into a text, but some programs write them.
        serde_json::from_str(whole)
            .or_else(|_| serde_json::from_str(&whole.replace('\t', "\\t")))
            .ok()
    }

    fn value(&mut self, depth: usize) -> Option<Node> {
        self.space();
        let (first, start) = (self.line, self.at);
        if depth > DEEPEST {
            return None;
        }
        let value = match self.next()? {
            b'{' => {
                self.at += 1;
                let mut entries = Vec::new();
                while !self.take(b'}') {
                    if !entries.is_empty() && !self.take(b',') {
                        return None;
                    }
                    if self.take(b'}') {
                        break;
                    }
                    if self.next()? != b'"' {
                        return None;
                    }
                    let line = self.line;
                    let key = self.string()?;
                    if !self.take(b':') {
                        return None;
                    }
                    let node = self.value(depth + 1)?;
                    entries.push(Entry { key, line, node });
                }
                Value::Map(entries)
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                while !self.take(b']') {
                    if !items.is_empty() && !self.take(b',') {
                        return None;
                    }
                    if self.take(b']') {
                        break;
                    }
                    items.push(self.value(depth + 1)?);
                }
                Value::List(items)
            }
            b'"' => Value::Word {
                text: self.string()?,
                quoted: true,
            },
            _ => {
                let rest = &self.text[self.at..];
                let end = rest.find(|char: char| char.is_whitespace() || ",]}".contains(char));
                let text = &rest[..end.unwrap_or(rest.len())];
                if !matches!(text, "true" | "false" | "null") && !NUMBER.is_match(text) {
                    return None;
                }
                self.at += text.len();
                Value::Word {
                    text: text.into(),
                    quoted: false,
                }
            }
        };
        Some(Node {
            file: 0,
            first,
            last: self.line,
            at: start..self.at,
            value,
        })
    }
}

/// The first document of a YAML file.
fn yaml(text: &str) -> Option<Node> {
    let mut reader = Yaml {
        events: Parser::new_from_str(text.trim_start_matches('\u{feff}')),
        named: HashMap::new(),
        left: MOST_NODES,
    };
    loop {
        let (event, span) = reader.events.next()?.ok()?;
        match event {
            Event::Nothing | Event::StreamStart | Event::DocumentStart(_) => {}
            Event::StreamEnd | Event::DocumentEnd => return None,
            _ => return reader.node(event, span, 0),
        }
    }
}

struct Yaml<'a> {
    events: Parser<'a, saphyr_parser::StrInput<'a>>,
    /// What aliases stand for, and how large it is.
    named: HashMap<usize, (Node, usize)>,
    left: usize,
}

impl<'a> Yaml<'a> {
    fn node(&mut self, event: Event<'a>, span: Span, depth: usize) -> Option<Node> {
        if depth > DEEPEST {
            return None;
        }
        let before = self.left;
        self.left = self.left.checked_sub(1)?;
        let first = span.start.line();
        let (name, value, last) = match event {
            Event::Alias(name) => {
                let (node, size) = self.named.get(&name)?;
                self.left = self.left.checked_sub(*size)?;
                let mut node = node.clone();
                // It is cited where it is used.
                (node.first, node.last) = (first, first);
                return Some(node);
            }
            Event::Scalar(text, style, name, _) => {
                let quoted = style != ScalarStyle::Plain;
                let text = text.into_owned();
                let end = span.end.line();
                // The end of a block is the start of the line below.
                let below = span.end.col() == 0 && end > first;
                (name, Value::Word { text, quoted }, end - usize::from(below))
            }
            Event::SequenceStart(name, _) => {
                let mut items = Vec::new();
                loop {
                    match self.events.next()?.ok()? {
                        (Event::SequenceEnd, _) => break,
                        (event, span) => items.push(self.node(event, span, depth + 1)?),
                    }
                }
                let last = items.iter().map(|item: &Node| item.last).max();
                (name, Value::List(items), last.unwrap_or(first))
            }
            Event::MappingStart(name, _) => {
                let mut entries: Vec<Entry> = Vec::new();
                let mut merged = Vec::new();
                loop {
                    let (event, span) = self.events.next()?.ok()?;
                    if event == Event::MappingEnd {
                        break;
                    }
                    let key = self.node(event, span, depth + 1)?;
                    let (event, span) = self.events.next()?.ok()?;
                    let node = self.node(event, span, depth + 1)?;
                    let Value::Word { text, quoted } = key.value else {
                        continue;
                    };
                    let line = key.first;
                    if text == "<<" && !quoted {
                        merged.push(node);
                    } else {
                        entries.push(Entry {
                            key: text,
                            line,
                            node,
                        });
                    }
                }
                let last = entries.iter().map(|one| one.node.last.max(one.line)).max();
                for node in &merged {
                    for one in std::iter::once(node).chain(node.items()) {
                        for entry in one.entries() {
                            if !entries.iter().any(|known| known.key == entry.key) {
                                entries.push(entry.clone());
                            }
                        }
                    }
                }
                (name, Value::Map(entries), last.unwrap_or(first))
            }
            _ => return None,
        };
        let node = Node {
            file: 0,
            first,
            last: last.max(first),
            at: 0..0,
            value,
        };
        if name > 0 {
            self.named.insert(name, (node.clone(), before - self.left));
        }
        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_and_yaml_know_their_lines() {
        let json = "\u{feff}{\n\t\"a\": [1, \"x\\u00e1\\ud83d\\ude00\"],\n  \"b\": {\n    \"c\": null\n  }\n}\n";
        let node = parse(json).unwrap();
        assert_eq!((node.first, node.last), (1, 6));
        assert_eq!(node.entry("b").unwrap().line, 3);
        assert_eq!(node.get("b").unwrap().last, 5);
        let words: Vec<_> = node
            .get("a")
            .unwrap()
            .items()
            .iter()
            .map(Node::said)
            .collect();
        assert_eq!(words, [Some("1"), Some("xá😀")]);
        assert!(node.get("b").unwrap().get("c").unwrap().is_null());

        let yaml = "# first\na:\n  - 1\n  - |\n    two\n    lines\nb:\n  c: ~\n  '200': ok\n";
        let node = parse(yaml).unwrap();
        assert_eq!(node.entry("a").unwrap().line, 2);
        let items = node.get("a").unwrap().items();
        assert_eq!((items[1].first, items[1].last), (4, 6));
        assert_eq!(items[1].said(), Some("two\nlines\n"));
        assert_eq!((node.entry("b").unwrap().line, node.last), (7, 9));
        assert_eq!(node.get("b").unwrap().text("200"), "ok");
    }

    #[test]
    fn what_is_written_again_says_the_same() {
        let json = r#"{"b":[1.50,true,null,"a\"b"],"a":{},"c":[]}"#;
        let pretty = parse(json).unwrap().pretty();
        let same = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        assert_eq!(same(&pretty), same(json));
        assert!(pretty.starts_with("{\n  \"b\": [\n    1.50,\n"));
        let yaml = parse("a: 2026-01-02\nb: 007\nc: 1e3\nd: 'true'\n").unwrap();
        assert_eq!(
            same(&yaml.pretty()),
            serde_json::json!({ "a": "2026-01-02", "b": "007", "c": 1e3, "d": "true" })
        );
    }

    #[test]
    fn aliases_and_depth_have_an_end() {
        let node = parse("base: &x\n  a: 1\n  b: 2\nmore:\n  <<: *x\n  b: 3\nlist: *x\n").unwrap();
        let more = node.get("more").unwrap();
        assert_eq!((more.text("a"), more.text("b")), ("1".into(), "3".into()));
        assert_eq!(node.get("list").unwrap().first, 7);
        let mut bomb = String::from("a0: &a0 [x,x,x,x,x,x,x,x,x,x]\n");
        for at in 1..12 {
            let before = vec![format!("*a{}", at - 1); 10].join(",");
            let _ = writeln!(bomb, "a{at}: &a{at} [{before}]");
        }
        assert!(parse(&bomb).is_none());
        assert!(parse(&"[".repeat(100_000)).is_none());
        for broken in ["", "{\"a\" 1}", "a: [1"] {
            assert!(parse(broken).is_none(), "{broken}");
        }
        assert!(json("{\"a\": }").is_none() && json("{} {}").is_none());
    }
}
