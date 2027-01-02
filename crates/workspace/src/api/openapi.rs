//! OpenAPI 3 and Swagger 2.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
};

use percent_encoding::percent_decode_str;

use super::{
    Answer, Api, Call, Content, Field, Named, Place, Rules, Wanted, example, fits,
    tree::{Entry, Node, Value},
};

/// Schemas that hold others go on for ever when they hold themselves.
const DEEPEST: usize = 8;
/// Of one body. Some have thousands, far more than anybody reads.
const MOST_FIELDS: usize = 200;
const MOST_FILES: usize = 300;
/// A reference that leads to a reference.
const MOST_HOPS: usize = 20;
const METHODS: [&str; 9] = [
    "get", "post", "put", "patch", "delete", "head", "options", "trace", "query",
];

/// Other files that a description is divided into, by their paths.
#[derive(Default)]
pub(super) struct Others {
    pub names: Vec<String>,
    nodes: BTreeMap<String, Node>,
    /// Those that could not be read.
    missing: BTreeSet<String>,
}

struct Reader<'a> {
    root: &'a Node,
    others: &'a Others,
    wanted: &'a Wanted<'a>,
    /// How many fields may still be read.
    left: Cell<usize>,
    /// Swagger 2, where types stand beside the names of parameters.
    old: bool,
    elsewhere: RefCell<BTreeSet<String>>,
    missing: RefCell<BTreeSet<String>>,
}

/// A schema with everything that it takes over from others.
struct Shape<'a> {
    itself: *const Node,
    parts: Vec<&'a Node>,
    /// The name that it has among the schemas.
    name: String,
    /// What it may be instead, with their names.
    variants: Vec<(String, &'a Node)>,
}

/// Where the fields of a schema go.
struct Fields {
    found: Vec<Field>,
    deepest: usize,
    /// Whether there is more below.
    cut: bool,
    /// The schemas that the one at hand is in.
    above: Vec<*const Node>,
    answer: bool,
    only: String,
}

/// Where a reference in the file `base` leads to, as a path of the project.
fn beside(base: &str, file: &str) -> Option<String> {
    let file = percent_decode_str(file).decode_utf8_lossy();
    if file.contains("://") || file.starts_with(['/', '\\']) || !fits(&file) {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for part in file.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Writes all references with the whole path of their file, and tells which files they name.
fn settle(node: &mut Node, number: usize, base: &str, main: &str, named: &mut Vec<String>) {
    node.file = number;
    match &mut node.value {
        Value::Word { .. } => {}
        Value::List(items) => {
            for item in items {
                settle(item, number, base, main, named);
            }
        }
        Value::Map(entries) => {
            for entry in entries {
                if let Value::Word { text, .. } = &mut entry.node.value
                    && entry.key == "$ref"
                {
                    let (file, way) = text.split_once('#').unwrap_or((text, ""));
                    let file = match file {
                        "" => Some(base.to_string()),
                        file => beside(base, file),
                    };
                    let Some(file) = file else { continue };
                    if file == main {
                        *text = format!("#{way}");
                    } else {
                        *text = format!("{file}#{way}");
                        if !named.contains(&file) {
                            named.push(file);
                        }
                    }
                }
                settle(&mut entry.node, number, base, main, named);
            }
        }
    }
}

/// Reads all files that a description refers to. `load` must only give files that may be read.
pub(super) fn others(root: &mut Node, path: &str, load: &dyn Fn(&str) -> Option<Node>) -> Others {
    let mut others = Others {
        names: vec![String::new()],
        ..Others::default()
    };
    let mut named = Vec::new();
    settle(root, 0, path, path, &mut named);
    let mut at = 0;
    while let Some(name) = named.get(at).cloned() {
        at += 1;
        let node = (at <= MOST_FILES).then(|| load(&name)).flatten();
        let Some(mut node) = node else {
            others.missing.insert(name);
            continue;
        };
        settle(&mut node, others.names.len(), &name, path, &mut named);
        others.names.push(name.clone());
        others.nodes.insert(name, node);
    }
    others
}

/// Whether the top of a file says that it describes an API.
pub(super) fn is(root: &Node) -> bool {
    let version = root.get("openapi").or_else(|| root.get("swagger"));
    version.and_then(Node::said).is_some()
        && (root.get("paths").is_some() || root.get("info").is_some())
}

pub(super) fn read(root: &Node, others: &Others, wanted: &Wanted) -> Option<Api> {
    if !is(root) {
        return None;
    }
    let old = root.get("openapi").is_none();
    let version = root.text(if old { "swagger" } else { "openapi" });
    let reader = Reader {
        root,
        others,
        wanted,
        left: Cell::new(match wanted {
            Wanted::Some(_) => usize::MAX,
            Wanted::Most(most) => *most,
        }),
        old,
        elsewhere: RefCell::default(),
        missing: RefCell::default(),
    };
    let empty = Node::map(Vec::new());
    let info = root.get("info").unwrap_or(&empty);
    let mut api = Api {
        form: format!("{} {version}", if old { "Swagger" } else { "OpenAPI" }),
        title: info.text("title"),
        version: info.text("version"),
        about: info.text("description"),
        servers: reader.servers(),
        auth: reader.ways_in(),
        ..Api::default()
    };
    for tag in root.get("tags").map(Node::items).unwrap_or_default() {
        api.groups.push(Named {
            name: tag.text("name"),
            about: tag.text("description"),
        });
    }
    let all = |name: &str| root.get(name).map(Node::entries).unwrap_or_default();
    for path in all("paths").iter().filter(|one| one.key.starts_with('/')) {
        reader.path(path, "", &mut api.calls);
    }
    for hook in all("webhooks") {
        reader.path(hook, "Webhook", &mut api.calls);
    }
    api.elsewhere = reader.elsewhere.into_inner();
    api.elsewhere.extend(others.missing.iter().cloned());
    api.missing = reader.missing.into_inner();
    Some(api)
}

impl<'a> Reader<'a> {
    /// What a reference stands for, and its name.
    fn follow(&self, node: &'a Node) -> Option<(&'a Node, String)> {
        let (mut node, mut name) = (node, String::new());
        for _ in 0..MOST_HOPS {
            let Some(link) = node.get("$ref").and_then(Node::said) else {
                return Some((node, name));
            };
            let (file, way) = link.split_once('#').unwrap_or((link, ""));
            let root = match file {
                "" => self.root,
                _ => match self.others.nodes.get(file) {
                    Some(root) => root,
                    None => {
                        self.elsewhere.borrow_mut().insert(file.into());
                        return None;
                    }
                },
            };
            let way = percent_decode_str(way).decode_utf8_lossy();
            let mut found = Some(root);
            // A whole file is called after its name.
            name = file.rsplit('/').next().unwrap_or(file).into();
            name = name.split('.').next().unwrap_or_default().into();
            for part in way.split('/').skip(1) {
                let part = part.replace("~1", "/").replace("~0", "~");
                found = found.and_then(|one| match part.parse::<usize>() {
                    Ok(at) if !one.items().is_empty() => one.items().get(at),
                    _ => one.get(&part),
                });
                name = part;
            }
            let Some(found) = found else {
                self.missing.borrow_mut().insert(link.into());
                return None;
            };
            node = found;
        }
        self.missing.borrow_mut().insert(name);
        None
    }

    fn servers(&self) -> Vec<Named> {
        if self.old {
            let host = self.root.text("host");
            let base = self.root.text("basePath");
            if host.is_empty() && base.is_empty() {
                return Vec::new();
            }
            let schemes = self.root.get("schemes").map(Node::items);
            let schemes = schemes.unwrap_or_default().iter().filter_map(Node::said);
            let mut schemes: Vec<String> = schemes.map(|one| format!("{one}://")).collect();
            if schemes.is_empty() || host.is_empty() {
                schemes = vec![String::new()];
            }
            let server = |scheme: String| Named {
                name: format!("{scheme}{host}{base}"),
                about: String::new(),
            };
            return schemes.into_iter().map(server).collect();
        }
        let servers = self.root.get("servers").map(Node::items);
        let servers = servers.unwrap_or_default().iter().map(|server| {
            let mut name = server.text("url");
            let variables = server.get("variables").map(Node::entries);
            for variable in variables.unwrap_or_default() {
                let value = variable.node.text("default");
                name = name.replace(&format!("{{{}}}", variable.key), &value);
            }
            let about = server.text("description");
            Named { name, about }
        });
        servers.filter(|server| !server.name.is_empty()).collect()
    }

    fn ways_in(&self) -> Vec<Named> {
        let ways = match self.old {
            true => self.root.get("securityDefinitions"),
            false => (self.root.get("components")).and_then(|all| all.get("securitySchemes")),
        };
        let ways = ways.map(Node::entries).unwrap_or_default();
        let way = |entry: &'a Entry| {
            let (node, _) = self.follow(&entry.node)?;
            let how = match &node.text("type")[..] {
                "apiKey" => format!("API key in {} {}", node.text("in"), node.text("name")),
                "http" => match &node.text("scheme").to_lowercase()[..] {
                    "bearer" => format!("Bearer {}", node.text("bearerFormat")),
                    "basic" => "Basic".into(),
                    other => format!("HTTP {other}"),
                },
                "basic" => "Basic".into(),
                "oauth2" => {
                    let flows = node.get("flows").map(Node::entries).unwrap_or_default();
                    let flows: Vec<&str> = flows.iter().map(|flow| &flow.key[..]).collect();
                    let flow = node.text("flow");
                    format!("OAuth 2.0 {}{flow}", flows.join(", "))
                }
                "openIdConnect" => "OpenID Connect".into(),
                "mutualTLS" => "Mutual TLS".into(),
                other => other.into(),
            };
            let about = node.text("description");
            let dot = if about.is_empty() { "" } else { ". " };
            Some(Named {
                name: entry.key.clone(),
                about: format!("{}{dot}{about}", how.trim()),
            })
        };
        ways.iter().filter_map(way).collect()
    }

    /// All calls of a path. Webhooks and callbacks have a group of their own, as Fuku's user does not make them.
    fn path(&self, entry: &'a Entry, group: &str, calls: &mut Vec<Call>) {
        let Some((node, _)) = self.follow(&entry.node) else {
            return;
        };
        for method in METHODS {
            let Some(found) = node.entry(method) else {
                continue;
            };
            // Its details may be in a file of their own.
            let inside = self.follow(&found.node).map(|(inside, _)| inside);
            let call = self.call(&entry.key, node, found, inside, group);
            calls.push(call);
            let callbacks = inside.and_then(|inside| inside.get("callbacks"));
            let callbacks = callbacks.map(Node::entries);
            for callback in callbacks.unwrap_or_default() {
                let Some((callback, _)) = self.follow(&callback.node) else {
                    continue;
                };
                for path in callback.entries() {
                    // A callback of a callback is not read.
                    if group != "Callback" {
                        self.path(path, "Callback", calls);
                    }
                }
            }
        }
    }

    fn file(&self, node: &Node) -> String {
        self.others
            .names
            .get(node.file)
            .cloned()
            .unwrap_or_default()
    }

    fn call(
        &self,
        path: &str,
        above: &'a Node,
        entry: &'a Entry,
        inside: Option<&'a Node>,
        group: &str,
    ) -> Call {
        let node = inside.unwrap_or(&entry.node);
        let own = std::ptr::eq(node, &entry.node);
        let (id, summary) = (node.text("operationId"), node.text("summary"));
        let tags = node.get("tags").map(Node::items).unwrap_or_default();
        let tag = tags.iter().find_map(Node::said).unwrap_or_default();
        let mut call = Call {
            method: entry.key.to_uppercase(),
            path: path.into(),
            name: if summary.is_empty() {
                id.clone()
            } else {
                summary
            },
            id,
            about: node.text("description"),
            group: if group.is_empty() { tag } else { group }.into(),
            deprecated: node.truth("deprecated") == Some(true),
            auth: self.needed(node),
            file: self.file(node),
            first: if own { entry.line } else { node.first },
            last: node.last,
            ..Call::default()
        };
        let whole = match self.wanted {
            Wanted::Some(places) => places.contains(&call.place()),
            Wanted::Most(_) => self.left.get() > 0,
        };
        if !whole {
            call.partial = true;
            return call;
        }
        let mut given: Vec<&Node> = Vec::new();
        for one in [above, node] {
            let all = one.get("parameters").map(Node::items).unwrap_or_default();
            for parameter in all {
                let Some((parameter, _)) = self.follow(parameter) else {
                    continue;
                };
                let same = |known: &&Node| {
                    ["name", "in"].map(|key| known.text(key))
                        == ["name", "in"].map(|key| parameter.text(key))
                };
                match given.iter().position(same) {
                    Some(at) => given[at] = parameter,
                    None => given.push(parameter),
                }
            }
        }
        let mut form = Vec::new();
        for parameter in given {
            let place = match &parameter.text("in")[..] {
                "path" => Place::Path,
                "query" | "querystring" => Place::Query,
                "header" => Place::Header,
                "cookie" => Place::Cookie,
                "body" => {
                    for kind in self.forms(node, "consumes") {
                        let content = self.content(&kind, parameter, false);
                        call.body.push(content);
                    }
                    continue;
                }
                "formData" => {
                    form.push(self.parameter(parameter, Place::Body));
                    continue;
                }
                _ => continue,
            };
            call.inputs.push(self.parameter(parameter, place));
        }
        if !form.is_empty() {
            let file = form.iter().any(|field| field.kind == "file");
            let usual = match file {
                true => "multipart/form-data",
                false => "application/x-www-form-urlencoded",
            };
            let mut forms = self.forms(node, "consumes").into_iter();
            let kind = forms.find(|kind| !kind.ends_with("json"));
            call.body.push(Content {
                form: kind.unwrap_or(usual.into()),
                fields: form,
                ..Content::default()
            });
        }
        if let Some((body, _)) = node.get("requestBody").and_then(|body| self.follow(body)) {
            for one in body.get("content").map(Node::entries).unwrap_or_default() {
                let mut content = self.content(&one.key, &one.node, false);
                content.required = Some(body.truth("required") == Some(true));
                content.about = body.text("description");
                call.body.push(content);
            }
        }
        for one in node.get("responses").map(Node::entries).unwrap_or_default() {
            if let Some((found, _)) = self.follow(&one.node) {
                call.answers.push(self.answer(node, one, found));
            }
        }
        let contents = call.answers.iter().flat_map(|answer| &answer.content);
        let contents = contents.chain(&call.body);
        let count: usize = contents.map(|content| content.fields.len()).sum();
        self.left.set(self.left.get().saturating_sub(count + 1));
        call
    }

    /// The ways to sign in that a call accepts, where several that are needed together are one.
    fn needed(&self, call: &'a Node) -> Vec<String> {
        let all = call.get("security").or_else(|| self.root.get("security"));
        let all = all.map(Node::items).unwrap_or_default();
        let way = |one: &Node| {
            let names: Vec<&str> = one.entries().iter().map(|entry| &entry.key[..]).collect();
            names.join(" + ")
        };
        let ways: Vec<String> = all.iter().map(way).collect();
        // An empty one stands for no need to sign in.
        match ways.iter().any(String::is_empty) {
            true => Vec::new(),
            false => ways,
        }
    }

    /// The formats in Swagger 2.
    fn forms(&self, call: &Node, key: &str) -> Vec<String> {
        let all = call.get(key).or_else(|| self.root.get(key));
        let all = all.map(Node::items).unwrap_or_default();
        let forms: Vec<String> = all.iter().filter_map(Node::said).map(Into::into).collect();
        match forms.is_empty() {
            true => vec!["application/json".into()],
            false => forms,
        }
    }

    fn answer(&self, call: &'a Node, entry: &'a Entry, node: &'a Node) -> Answer {
        let mut answer = Answer {
            status: entry.key.clone(),
            about: node.text("description"),
            file: self.file(&entry.node),
            line: entry.line,
            ..Answer::default()
        };
        for header in node.get("headers").map(Node::entries).unwrap_or_default() {
            if let Some((found, _)) = self.follow(&header.node) {
                let mut field = self.parameter(found, Place::Header);
                field.name.clone_from(&header.key);
                field.required = None;
                answer.headers.push(field);
            }
        }
        if self.old {
            if node.get("schema").is_some() {
                let examples = node.get("examples");
                for form in self.forms(call, "produces") {
                    let mut content = self.content(&form, node, true);
                    if let Some(given) = examples.and_then(|all| all.get(&form)) {
                        content.example = example(given);
                    }
                    answer.content.push(content);
                }
            }
        } else {
            for one in node.get("content").map(Node::entries).unwrap_or_default() {
                let content = self.content(&one.key, &one.node, true);
                answer.content.push(content);
            }
        }
        answer
    }

    /// The value of the first example.
    fn example_of(&self, node: &'a Node) -> String {
        if let Some(given) = node.get("example") {
            return example(given);
        }
        let Some(all) = node.get("examples") else {
            return String::new();
        };
        if let Some(first) = all.items().first() {
            return example(first);
        }
        let first = all.entries().first();
        let first = first.and_then(|first| self.follow(&first.node));
        let value = first.and_then(|(first, _)| first.get("value"));
        value.map(example).unwrap_or_default()
    }

    /// `node` has a schema and maybe examples.
    fn content(&self, form: &str, node: &'a Node, answer: bool) -> Content {
        let mut content = Content {
            form: form.into(),
            about: if answer {
                String::new()
            } else {
                node.text("description")
            },
            required: node.truth("required"),
            example: self.example_of(node),
            ..Content::default()
        };
        let Some(schema) = node.get("schema") else {
            return content;
        };
        // As deep as there is room for. What lies on top is never left out for something deeper.
        for deepest in 0..DEEPEST {
            let mut fields = Fields {
                found: Vec::new(),
                deepest,
                cut: false,
                above: Vec::new(),
                answer,
                only: String::new(),
            };
            self.fields(schema, "", 0, &mut fields);
            if deepest > 0 && fields.found.len() > MOST_FIELDS {
                break;
            }
            content.cut = fields.cut;
            content.fields = fields.found;
            if !content.cut {
                break;
            }
        }
        if let Some(shape) = self.shape(schema) {
            content.kind = self.kind(&shape);
            if content.example.is_empty() {
                let examples = shape.parts.iter().map(|part| self.example_of(part));
                let mut examples = examples.filter(|one| !one.is_empty());
                content.example = examples.next().unwrap_or_default();
            }
        }
        content
    }

    fn parameter(&self, node: &'a Node, place: Place) -> Field {
        let content = node.get("content").map(Node::entries).unwrap_or_default();
        let content = content.first().and_then(|one| one.node.get("schema"));
        // In Swagger 2, the parameter itself says what it looks like.
        let schema = node.get("schema").or(content).unwrap_or(node);
        let mut field = self.field(schema, node.text("name"), place, node, node.first);
        let about = node.text("description");
        if !about.is_empty() {
            field.about = about;
        }
        field.required = Some(place == Place::Path || node.truth("required") == Some(true));
        field.deprecated |= node.truth("deprecated") == Some(true);
        let example = self.example_of(node);
        if !example.is_empty() {
            field.example = example;
        }
        field
    }

    /// `at` stands in the file in which its name is on that line.
    fn field(&self, schema: &'a Node, name: String, place: Place, at: &Node, line: usize) -> Field {
        let mut field = Field {
            place,
            name,
            file: self.file(at),
            line,
            ..Field::default()
        };
        let Some(shape) = self.shape(schema) else {
            return field;
        };
        field.kind = self.kind(&shape);
        field.rules = self.rules(&shape);
        field.about = shape.text("description");
        if field.about.is_empty() {
            field.about = shape.text("title");
        }
        let examples = shape.parts.iter().map(|part| self.example_of(part));
        let mut examples = examples.filter(|one| !one.is_empty());
        field.example = examples.next().unwrap_or_default();
        field.read_only = shape.is("readOnly");
        field.write_only = shape.is("writeOnly");
        field.deprecated = shape.is("deprecated");
        field
    }

    fn shape(&self, schema: &'a Node) -> Option<Shape<'a>> {
        let (node, name) = self.follow(schema)?;
        let mut shape = Shape {
            itself: node,
            parts: Vec::new(),
            name,
            variants: Vec::new(),
        };
        // Since version 3.1, something may stand beside a reference, and says more than it.
        if !std::ptr::eq(node, schema) && schema.entries().len() > 1 {
            shape.parts.push(schema);
        }
        self.gather(node, &mut shape, 0);
        Some(shape)
    }

    fn gather(&self, node: &'a Node, shape: &mut Shape<'a>, depth: usize) {
        if depth > DEEPEST || shape.parts.iter().any(|known| std::ptr::eq(*known, node)) {
            return;
        }
        shape.parts.push(node);
        let all = |key: &str| node.get(key).map(Node::items).unwrap_or_default();
        for part in all("allOf") {
            if let Some((part, _)) = self.follow(part) {
                self.gather(part, shape, depth + 1);
            }
        }
        for variant in all("oneOf").iter().chain(all("anyOf")) {
            let Some((found, name)) = self.follow(variant) else {
                continue;
            };
            if found.text("type") == "null" {
                continue;
            }
            let title = found.text("title");
            let name = if name.is_empty() { title } else { name };
            shape.variants.push((name, found));
        }
        // A type or null, as newer files write it.
        if shape.variants.len() == 1 && depth < DEEPEST {
            let (name, only) = shape.variants.remove(0);
            if shape.name.is_empty() {
                shape.name = name;
            }
            self.gather(only, shape, depth + 1);
        }
    }

    /// For example `string (date)`, `array of Book` or `Card | Cash`.
    fn kind(&self, shape: &Shape<'a>) -> String {
        let named = |plain: &str| match &shape.name[..] {
            "" => plain.to_string(),
            name => name.into(),
        };
        if !shape.variants.is_empty() {
            let variants = shape.variants.iter().map(|(name, node)| match &name[..] {
                "" => self
                    .shape(node)
                    .map_or(String::new(), |one| self.kind(&one)),
                name => name.into(),
            });
            let mut names: Vec<String> = variants.filter(|name| !name.is_empty()).collect();
            names.dedup();
            return names.join(" | ");
        }
        let kinds = shape.kinds();
        match kinds.first().map_or("", |kind| &kind[..]) {
            "array" => {
                let inside = shape.get("items").and_then(|items| self.shape(items));
                let inside = inside.map(|inside| self.kind(&inside));
                match inside.filter(|inside| !inside.is_empty()) {
                    Some(inside) => format!("array of {inside}"),
                    None => "array".into(),
                }
            }
            "object" => {
                let values = shape.get("additionalProperties");
                let values = values.filter(|one| !one.entries().is_empty());
                match values.and_then(|values| self.shape(values)) {
                    Some(inside) if shape.properties().is_empty() => {
                        format!("map of {}", self.kind(&inside))
                    }
                    _ => named("object"),
                }
            }
            "" => named("any"),
            _ => {
                let kinds = kinds.join(" | ");
                match &shape.text("format")[..] {
                    "" => kinds,
                    format => format!("{kinds} ({format})"),
                }
            }
        }
    }

    fn rules(&self, shape: &Shape<'a>) -> Rules {
        let mut rules = Rules {
            min: shape.text("minimum"),
            max: shape.text("maximum"),
            above: shape.text("exclusiveMinimum"),
            below: shape.text("exclusiveMaximum"),
            shortest: shape.text("minLength"),
            longest: shape.text("maxLength"),
            fewest: shape.text("minItems"),
            most: shape.text("maxItems"),
            step: shape.text("multipleOf"),
            pattern: shape.text("pattern"),
            default: shape.get("default").map(example).unwrap_or_default(),
            nullable: shape.is("nullable") || shape.says_null(),
            unique: shape.is("uniqueItems"),
            values: Vec::new(),
        };
        // Until version 3.0 they say whether the limit itself is meant.
        for (limit, past) in [
            (&mut rules.min, &mut rules.above),
            (&mut rules.max, &mut rules.below),
        ] {
            match &past[..] {
                "true" => *past = std::mem::take(limit),
                "false" => past.clear(),
                _ => {}
            }
        }
        let inside = shape.get("items").and_then(|items| self.shape(items));
        for one in [Some(shape), inside.as_ref()].into_iter().flatten() {
            if rules.values.is_empty() {
                let values = one.get("enum").map(Node::items).unwrap_or_default();
                let only = one.get("const").into_iter();
                let values = values.iter().chain(only).filter_map(Node::said);
                rules.values = values.map(Into::into).collect();
            }
        }
        rules
    }

    /// Everything that is inside of a schema, with the way to it.
    fn fields(&self, schema: &'a Node, way: &str, level: usize, out: &mut Fields) {
        let Some(shape) = self.shape(schema) else {
            return;
        };
        if out.above.len() > 2 * DEEPEST || out.above.contains(&shape.itself) {
            return;
        }
        if level > out.deepest {
            out.cut |= !shape.properties().is_empty();
        }
        out.above.push(shape.itself);
        let needed: Vec<&str> = shape
            .all("required")
            .flat_map(Node::items)
            .filter_map(Node::said)
            .collect();
        for property in shape.properties() {
            if level > out.deepest || level > 0 && out.found.len() > MOST_FIELDS {
                break;
            }
            let dot = if way.is_empty() { "" } else { "." };
            let name = format!("{way}{dot}{}", property.key);
            let mut field = self.field(
                &property.node,
                name,
                Place::Body,
                &property.node,
                property.line,
            );
            if field.read_only && !out.answer || field.write_only && out.answer {
                continue;
            }
            field.required = Some(needed.contains(&&property.key[..]));
            field.only.clone_from(&out.only);
            let name = field.name.clone();
            out.found.push(field);
            self.fields(&property.node, &name, level + 1, out);
        }
        if let Some(items) = shape.get("items") {
            self.fields(items, &format!("{way}[]"), level, out);
        }
        if let Some(values) = shape.get("additionalProperties") {
            let dot = if way.is_empty() { "" } else { "." };
            self.fields(values, &format!("{way}{dot}*"), level, out);
        }
        for (name, variant) in &shape.variants {
            let before = out.only.clone();
            if before.is_empty() {
                out.only.clone_from(name);
            }
            self.fields(variant, way, level, out);
            out.only = before;
        }
        out.above.pop();
    }
}

impl<'a> Shape<'a> {
    fn all(&self, key: &str) -> impl Iterator<Item = &'a Node> {
        self.parts.iter().filter_map(move |part| part.get(key))
    }

    fn get(&self, key: &str) -> Option<&'a Node> {
        self.all(key).next()
    }

    fn text(&self, key: &str) -> String {
        let text = self.get(key).and_then(Node::said);
        text.unwrap_or_default().trim().into()
    }

    fn is(&self, key: &str) -> bool {
        self.parts.iter().any(|part| part.truth(key) == Some(true))
    }

    fn properties(&self) -> Vec<&'a Entry> {
        let mut found: Vec<&Entry> = Vec::new();
        for entry in self.all("properties").flat_map(Node::entries) {
            if !found.iter().any(|known| known.key == entry.key) {
                found.push(entry);
            }
        }
        found
    }

    fn says_null(&self) -> bool {
        let null = |node: &Node| node.is_null() || node.said() == Some("null");
        let kinds = self.all("type").flat_map(Node::items);
        let values = self.all("enum").flat_map(Node::items);
        let variants = self.all("oneOf").chain(self.all("anyOf"));
        let variants = variants.flat_map(Node::items);
        kinds.chain(values).any(null) || variants.into_iter().any(|one| one.text("type") == "null")
    }

    fn kinds(&self) -> Vec<String> {
        let Some(kind) = self.get("type") else {
            // Many files leave it out.
            let kind = match () {
                () if !self.properties().is_empty() => "object",
                () if self.get("additionalProperties").is_some() => "object",
                () if self.get("items").is_some() => "array",
                () if self.get("enum").is_some() => "string",
                () => return Vec::new(),
            };
            return vec![kind.into()];
        };
        let all = kind.items().iter().chain(std::iter::once(kind));
        let all = all.filter_map(Node::said).filter(|kind| *kind != "null");
        all.map(Into::into).collect()
    }
}
