//! Collections and environments of Postman, without their secrets.

use std::sync::LazyLock;

use regex::Regex;

use super::{
    Answer, Api, Call, Content, Field, Named, Place, example, shortened,
    tree::{self, Node, Value},
};

/// Folders inside of folders.
const DEEPEST: usize = 20;
const MOST_FIELDS: usize = 400;
/// Said by every program, or about the connection.
const USUAL: [&str; 12] = [
    "accept",
    "accept-encoding",
    "accept-language",
    "authorization",
    "cache-control",
    "connection",
    "content-length",
    "content-type",
    "host",
    "origin",
    "postman-token",
    "user-agent",
];

macro_rules! pattern {
    ($name:ident, $text:literal) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($text).expect("the pattern is valid"));
    };
}
pattern!(
    CHECK,
    r#"(?:pm\.test\(\s*|tests\[\s*)(?:"((?:[^"\\]|\\.)+)"|'((?:[^'\\]|\\.)+)'|`([^`]+)`)"#
);
pattern!(
    STATUS,
    r"(?:to\.have\.status\(\s*|(?:responseCode|response)\.code\)?(?:\.to\.(?:eql|equal|be\.eql)\(|\s*={2,3})\s*)([1-5][0-9]{2})\b"
);
pattern!(
    ADDRESS,
    r"^(?:\w+://)?(\{\{[^{}]+\}\}|[^/?#{}]+)?([^?#]*)(?:\?([^#]*))?"
);
pattern!(VARIABLE, r"^\{\{([^{}]+)\}\}$");

/// The way to sign in, and what it is called for people.
type Auth = Option<Option<String>>;

pub(super) fn read(root: &Node) -> Option<Api> {
    if root.get("values").is_some() && root.get("item").is_none() {
        return Some(Api {
            form: "Postman environment".into(),
            title: root.text("name"),
            variables: variables(root.get("values")?),
            ..Api::default()
        });
    }
    // Their own service wraps it once more.
    let root = root.get("collection").unwrap_or(root);
    let (info, items) = (root.get("info")?, root.get("item")?);
    let mut api = Api {
        form: "Postman".into(),
        title: info.text("name"),
        version: version(info.get("version")),
        about: about(info),
        variables: root.get("variable").map(variables).unwrap_or_default(),
        ..Api::default()
    };
    let auth = auth(root).flatten();
    folder(items, &[], &auth, &mut api, 0);
    Some(api)
}

fn version(node: Option<&Node>) -> String {
    let Some(node) = node else {
        return String::new();
    };
    match node.said() {
        Some(text) => text.into(),
        None => {
            let parts = ["major", "minor", "patch"].map(|part| node.text(part));
            let parts: Vec<String> = parts.into_iter().filter(|one| !one.is_empty()).collect();
            parts.join(".")
        }
    }
}

/// A text, or a text with its format.
fn about(node: &Node) -> String {
    let Some(about) = node.get("description") else {
        return String::new();
    };
    match about.said() {
        Some(text) => text.trim().into(),
        None => about.text("content"),
    }
}

fn variables(all: &Node) -> Vec<Named> {
    let used = all
        .items()
        .iter()
        .filter(|one| one.truth("disabled") != Some(true) && one.truth("enabled") != Some(false));
    let variable = |one: &Node| {
        let name = match &one.text("key")[..] {
            "" => one.text("id"),
            key => key.into(),
        };
        Named {
            name,
            about: one.text("value"),
        }
    };
    let variables = used.map(variable);
    variables.filter(|one| !one.name.is_empty()).collect()
}

fn folder(items: &Node, above: &[String], auth: &Option<String>, api: &mut Api, depth: usize) {
    for item in items.items() {
        let own = self::auth(item);
        if let Some(inside) = item.get("item") {
            let mut way = above.to_vec();
            way.push(item.text("name").replace('/', "-"));
            api.groups.push(Named {
                name: way.join(" / "),
                about: about(item),
            });
            let auth = own.unwrap_or_else(|| auth.clone());
            if depth < DEEPEST {
                folder(inside, &way, &auth, api, depth + 1);
            }
        } else if let Some(request) = item.get("request") {
            let own = self::auth(request).or(own);
            let auth = own.unwrap_or_else(|| auth.clone());
            let call = call(item, request, above.join(" / "), auth, api);
            api.calls.push(call);
        }
    }
}

/// Nothing if it is taken over from the folder.
fn auth(node: &Node) -> Auth {
    let auth = node.get("auth")?;
    let kind = auth.text("type");
    let part = |key: &str| {
        let parts = auth.get(&kind)?;
        let mut items = parts.items().iter();
        let found = items.find(|item| item.text("key") == key);
        let text = found.map_or_else(|| parts.text(key), |item| item.text("value"));
        Some(text).filter(|text| !text.is_empty())
    };
    Some(match &kind[..] {
        "" => return None,
        "noauth" => None,
        "bearer" => Some("Bearer".into()),
        "basic" => Some("Basic".into()),
        "digest" => Some("Digest".into()),
        "oauth1" => Some("OAuth 1.0".into()),
        "oauth2" => Some("OAuth 2.0".into()),
        "apikey" => {
            let place = part("in").unwrap_or("header".into());
            Some(format!(
                "API key in {place} {}",
                part("key").unwrap_or_default()
            ))
        }
        other => Some(other.into()),
    })
}

fn add<T: PartialEq>(list: &mut Vec<T>, one: T) {
    if !list.contains(&one) {
        list.push(one);
    }
}

fn call(item: &Node, request: &Node, group: String, auth: Option<String>, api: &mut Api) -> Call {
    let method = request.text("method").to_uppercase();
    let mut call = Call {
        method: if method.is_empty() {
            "GET".into()
        } else {
            method
        },
        name: item.text("name"),
        about: match about(request) {
            text if text.is_empty() => about(item),
            text => text,
        },
        group,
        first: item.first,
        last: item.last,
        ..Call::default()
    };
    let empty = Node::word("", true);
    let url = match request.said() {
        Some(_) => request,
        None => request.get("url").unwrap_or(&empty),
    };
    address(url, &mut call, api);
    let mut signed = auth;
    let headers = request.get("header").map(Node::items).unwrap_or_default();
    for header in headers {
        let name = header.text("key");
        let off = header.truth("disabled") == Some(true);
        if name.to_lowercase() == "authorization" && !off && signed.is_none() {
            let value = header.text("value");
            let kind = value
                .split_once(' ')
                .map_or("Authorization", |(kind, _)| kind);
            signed = Some(kind.into());
        }
        if !name.is_empty() && !USUAL.contains(&&name.to_lowercase()[..]) {
            call.inputs.push(given(header, Place::Header));
        }
    }
    if let Some(way) = signed {
        add(
            &mut api.auth,
            Named {
                name: way.clone(),
                about: String::new(),
            },
        );
        call.auth.push(way);
    }
    if let Some(body) = request.get("body") {
        call.body.extend(self::body(body, headers));
    }
    for response in item.get("response").map(Node::items).unwrap_or_default() {
        call.answers.push(answer(response));
    }
    let events = item.get("event").map(Node::items).unwrap_or_default();
    for event in events.iter().filter(|one| one.text("listen") == "test") {
        let script = event.get("script").and_then(|script| script.get("exec"));
        let Some(script) = script else { continue };
        let lines = script.items().iter().chain(std::iter::once(script));
        for line in lines {
            let text = line.said().unwrap_or_default();
            for found in CHECK.captures_iter(text) {
                let name = (1..=3).find_map(|at| found.get(at));
                add(
                    &mut call.checks,
                    name.map_or("", |name| name.as_str()).into(),
                );
            }
            for found in STATUS.captures_iter(text) {
                let status = &found[1];
                if !call.answers.iter().any(|one| one.status == status) {
                    call.answers.push(Answer {
                        status: status.into(),
                        line: if line.first > 0 {
                            line.first
                        } else {
                            event.first
                        },
                        ..Answer::default()
                    });
                }
            }
        }
    }
    call
}

/// What somebody has filled in, which says nothing about whether it is needed.
fn given(node: &Node, place: Place) -> Field {
    let kind = node.text("type");
    Field {
        place,
        name: node.text("key"),
        kind: match &kind[..] {
            "file" => "file".into(),
            _ => "string".into(),
        },
        about: about(node),
        required: (node.truth("disabled") == Some(true)).then_some(false),
        example: node.text("value"),
        line: node.first,
        ..Field::default()
    }
}

fn address(url: &Node, call: &mut Call, api: &mut Api) {
    let raw = match url.said() {
        Some(text) => text.into(),
        None => url.text("raw"),
    };
    let raw = match raw.is_empty() {
        false => raw,
        true => {
            let join = |key: &str, sign: &str| {
                let parts = url.get(key).map(Node::items).unwrap_or_default();
                let parts: Vec<&str> = parts.iter().filter_map(Node::said).collect();
                parts.join(sign)
            };
            format!("{}/{}", join("host", "."), join("path", "/"))
        }
    };
    let Some(found) = ADDRESS.captures(raw.trim()) else {
        return;
    };
    let part = |at: usize| found.get(at).map_or("", |part| part.as_str());
    let start = found.get(2).map_or(0, |path| path.start());
    let server = &raw.trim()[..start];
    if !server.is_empty() {
        let about = VARIABLE.captures(server).and_then(|name| {
            let known = api.variables.iter().find(|one| one.name == name[1]);
            known.map(|one| one.about.clone())
        });
        add(
            &mut api.servers,
            Named {
                name: server.into(),
                about: about.unwrap_or_default(),
            },
        );
    }
    let known = url.get("variable").map(Node::items).unwrap_or_default();
    let parts = part(2).split('/').map(|part| {
        let variable = VARIABLE.captures(part);
        let name = match (part.strip_prefix(':'), &variable) {
            (Some(name), _) if !name.is_empty() => name,
            (_, Some(found)) => found.get(1).map_or("", |name| name.as_str()),
            _ => return part.into(),
        };
        let mut field = Field {
            place: Place::Path,
            name: name.into(),
            kind: "string".into(),
            line: url.first,
            ..Field::default()
        };
        if let Some(known) = known.iter().find(|one| one.text("key") == name) {
            field = given(known, Place::Path);
        } else if variable.is_some() {
            field.example = part.into();
        }
        field.required = Some(true);
        call.inputs.push(field);
        format!("{{{name}}}")
    });
    let path = parts.collect::<Vec<String>>().join("/");
    call.path = if path.is_empty() { "/".into() } else { path };
    if let Some(query) = url.get("query") {
        let query = query.items().iter().map(|one| given(one, Place::Query));
        call.inputs.extend(query.filter(|one| !one.name.is_empty()));
    } else {
        for one in part(3).split('&').filter(|one| !one.is_empty()) {
            let (name, value) = one.split_once('=').unwrap_or((one, ""));
            call.inputs.push(Field {
                place: Place::Query,
                name: name.into(),
                kind: "string".into(),
                example: value.into(),
                line: url.first,
                ..Field::default()
            });
        }
    }
}

/// The format that the headers name.
fn form(headers: &[Node]) -> Option<String> {
    let mut headers = headers.iter();
    let header = headers.find(|one| one.text("key").eq_ignore_ascii_case("content-type"))?;
    let value = header.text("value");
    let form = value.split(';').next().unwrap_or_default().trim();
    (!form.is_empty()).then(|| form.into())
}

fn body(body: &Node, headers: &[Node]) -> Option<Content> {
    if body.truth("disabled") == Some(true) {
        return None;
    }
    let mode = body.text("mode");
    let inside = body.get(&mode)?;
    let mut content = Content::default();
    match &mode[..] {
        "raw" => {
            let text = inside.said().unwrap_or_default();
            if text.trim().is_empty() {
                return None;
            }
            let raw = body.get("options").and_then(|all| all.get("raw"));
            let usual = match &raw.map(|raw| raw.text("language")).unwrap_or_default()[..] {
                "xml" => "application/xml",
                "html" => "text/html",
                "text" => "text/plain",
                "javascript" => "application/javascript",
                _ if text.trim_start().starts_with(['{', '[']) => "application/json",
                _ => "text/plain",
            };
            content = seen(text, body.first);
            content.form = form(headers).unwrap_or(usual.into());
        }
        "urlencoded" | "formdata" => {
            let fields = inside.items().iter().map(|one| given(one, Place::Body));
            content.fields = fields.filter(|one| !one.name.is_empty()).collect();
            content.form = match &mode[..] {
                "formdata" => "multipart/form-data",
                _ => "application/x-www-form-urlencoded",
            }
            .into();
        }
        "graphql" => {
            let variables = inside.text("variables");
            content = seen(&variables, body.first);
            content.form = "GraphQL".into();
            content.example = shortened(inside.text("query"));
        }
        _ => content.form = "application/octet-stream".into(),
    }
    Some(content)
}

fn answer(response: &Node) -> Answer {
    let headers = response.get("header").map(Node::items).unwrap_or_default();
    let text = response.text("body");
    let content = (!text.is_empty()).then(|| {
        let mut content = seen(&text, response.first);
        let usual = match content.fields.is_empty() {
            true => "text/plain",
            false => "application/json",
        };
        content.form = form(headers).unwrap_or(usual.into());
        content
    });
    let status = match &response.text("code")[..] {
        "" => "default".into(),
        code => code.into(),
    };
    Answer {
        status,
        about: response.text("name"),
        headers: Vec::new(),
        content: content.into_iter().collect(),
        file: String::new(),
        line: response.first,
    }
}

/// What an example shows. What is true of all of them cannot be known.
fn seen(text: &str, line: usize) -> Content {
    let mut content = Content {
        example: shortened(text.trim().into()),
        ..Content::default()
    };
    if let Some(node) = tree::json(&filled(text)) {
        content.kind = kind(&node).into();
        if content.example.lines().count() == 1 && node.said().is_none() {
            content.example = example(&node);
        }
        fields(&node, "", line, &mut content.fields, 0);
    }
    content
}

/// JSON in which variables may stand without quotes, and comments anywhere.
fn filled(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut quoted = false;
    while let Some(char) = rest.chars().next() {
        let mut length = char.len_utf8();
        if quoted {
            if char == '\\' {
                length += rest[1..].chars().next().map_or(0, char::len_utf8);
            }
            quoted = char != '"';
        } else if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            continue;
        } else if let Some(end) = rest.strip_prefix("{{").and_then(|rest| rest.find("}}"))
            && !rest[2..2 + end].contains(['"', '{', '\n'])
        {
            length = end + 4;
            out.push_str(&tree::quote(&rest[..length]));
            rest = &rest[length..];
            continue;
        } else {
            quoted = char == '"';
        }
        out.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    out
}

fn kind(node: &Node) -> &'static str {
    match &node.value {
        Value::List(_) => "array",
        Value::Map(_) => "object",
        _ if node.is_null() => "null",
        Value::Word { quoted: true, .. } => "string",
        Value::Word { text, .. } => match &text[..] {
            "true" | "false" => "boolean",
            text if text.contains(['.', 'e', 'E']) => "number",
            _ => "integer",
        },
    }
}

fn fields(node: &Node, way: &str, line: usize, out: &mut Vec<Field>, depth: usize) {
    if depth > DEEPEST || out.len() >= MOST_FIELDS {
        return;
    }
    let dot = if way.is_empty() { "" } else { "." };
    for entry in node.entries() {
        let name = format!("{way}{dot}{}", entry.key);
        let value = &entry.node;
        let first = value.items().first();
        out.push(Field {
            name: name.clone(),
            kind: match first {
                Some(first) => format!("array of {}", kind(first)),
                None => kind(value).into(),
            },
            example: match first {
                Some(first) => first.said(),
                None => value.said(),
            }
            .unwrap_or_default()
            .into(),
            line,
            ..Field::default()
        });
        fields(value, &name, line, out, depth + 1);
    }
    // The first one shows what all of them look like.
    if let Some(first) = node.items().first() {
        fields(first, &format!("{way}[]"), line, out, depth + 1);
    }
}
