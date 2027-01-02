//! Descriptions of APIs: OpenAPI, Swagger and the collections and environments of Postman.

mod openapi;
mod postman;
mod secrets;
mod tell;
mod tree;
mod trials;

use std::{borrow::Cow, collections::BTreeSet, path::Path};

use serde::Serialize;

use crate::{Files, Result, reading::Reading, test_data::Table};
use tree::Node;
pub(crate) use trials::Trials;

/// Examples are for people to look at.
const LONGEST_EXAMPLE: usize = 6000;
/// A file without line breaks cannot be cited.
const FEWEST_LINES: usize = 3;
/// Fields that the app gets at once. Files with more are opened call by call.
const MOST_SHOWN: usize = 6000;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Api {
    /// For example `OpenAPI 3.0.3`.
    pub form: String,
    pub title: String,
    pub version: String,
    pub about: String,
    pub servers: Vec<Named>,
    /// The ways to sign in.
    pub auth: Vec<Named>,
    pub groups: Vec<Named>,
    pub calls: Vec<Call>,
    pub variables: Vec<Named>,
    /// Other files that parts of it are in. They were not read.
    pub elsewhere: BTreeSet<String>,
    /// Parts that are referred to, but are not there.
    pub missing: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Named {
    pub name: String,
    pub about: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Call {
    pub method: String,
    pub path: String,
    pub name: String,
    /// The name for programs.
    pub id: String,
    pub about: String,
    pub group: String,
    pub deprecated: bool,
    /// The ways to sign in that are accepted. None of them is needed when it is empty.
    pub auth: Vec<String>,
    pub inputs: Vec<Field>,
    /// The same content in one or several formats.
    pub body: Vec<Content>,
    pub answers: Vec<Answer>,
    /// What the scripts of Postman check.
    pub checks: Vec<String>,
    /// Whether only what is above `inputs` is known, because the file is so large.
    pub partial: bool,
    /// The file that the lines are in, when it is another one.
    pub file: String,
    pub first: usize,
    pub last: usize,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// A number, a group such as `4XX`, or `default`.
    pub status: String,
    pub about: String,
    pub headers: Vec<Field>,
    pub content: Vec<Content>,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Content {
    /// For example `application/json`.
    pub form: String,
    pub about: String,
    pub required: Option<bool>,
    /// What it is as a whole, for example `array of Book`.
    pub kind: String,
    pub fields: Vec<Field>,
    /// Whether fields that lie deeper were left out.
    pub cut: bool,
    pub example: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Path,
    Query,
    Header,
    Cookie,
    #[default]
    Body,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub place: Place,
    /// With the way to it, for example `items[].price`.
    pub name: String,
    pub kind: String,
    pub about: String,
    /// Nothing when the file does not say it.
    pub required: Option<bool>,
    pub rules: Rules,
    pub example: String,
    /// The variant that it belongs to, when there are several.
    pub only: String,
    /// Only in answers.
    pub read_only: bool,
    /// Only in requests.
    pub write_only: bool,
    pub deprecated: bool,
    pub file: String,
    pub line: usize,
}

/// Limits as they are written in the file. What is empty is not limited.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub min: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub max: String,
    /// The value has to be greater than this.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub above: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub below: String,
    /// Characters.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shortest: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub longest: String,
    /// Items of a list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fewest: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub most: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub step: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub default: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// Whether `null` is accepted.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nullable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
}

/// Where a call stands. Together with the method, this is different for all of them.
pub type CallPlace = (String, usize, String);

/// What is read about calls in all detail. Of the others, only their names are.
enum Wanted<'a> {
    Some(&'a [CallPlace]),
    /// Until there are so many fields.
    Most(usize),
}

impl Call {
    fn place(&self) -> CallPlace {
        (self.file.clone(), self.first, self.method.clone())
    }
}

/// A file about an API before it is known what is needed of it.
struct Source {
    postman: bool,
    root: Node,
    others: openapi::Others,
}

/// Whether a file with this name may describe an API.
fn fits(name: &str) -> bool {
    let end = Path::new(name).extension().unwrap_or_default();
    let end = end.to_string_lossy().to_lowercase();
    ["json", "yaml", "yml"].contains(&&end[..])
}

fn of_postman(text: &str) -> bool {
    let marks = [
        "schema.getpostman.com",
        "schema.postman.com",
        "_postman_id",
        "_postman_variable_scope",
        "_postman_exported_at",
    ];
    marks.iter().any(|mark| text.contains(mark))
}

fn of_openapi(text: &str) -> bool {
    // Both stand at the top, or after the description in files that programs have sorted.
    ["openapi", "swagger"]
        .iter()
        .any(|mark| text.contains(mark))
}

/// The text of a file as it can be read and cited: without the secrets of Postman, and with lines when it has none.
/// Nothing if the file is broken and might have secrets.
pub(crate) fn readable<'a>(name: &str, text: &'a str) -> Option<Cow<'a, str>> {
    let postman = fits(name) && of_postman(text);
    let flat = text.trim_end().lines().take(FEWEST_LINES + 1).count() <= FEWEST_LINES;
    if !postman && !(fits(name) && flat && of_openapi(text)) {
        return Some(text.into());
    }
    let Some(root) = tree::json(text) else {
        return (!postman).then(|| text.into());
    };
    let clean = match postman {
        true => Cow::Owned(secrets::without(text, &root)),
        false => text.into(),
    };
    if flat {
        return Some(tree::json(&clean)?.pretty().into());
    }
    Some(clean)
}

impl Source {
    /// From a text that is [`readable`]. Nothing if it is about something else.
    fn new(text: &str, path: &str, load: &dyn Fn(&str) -> Option<Node>) -> Option<Self> {
        let postman = of_postman(text);
        if !postman && !of_openapi(text) {
            return None;
        }
        let mut root = match postman {
            true => tree::json(text)?,
            false => tree::parse(text)?,
        };
        let others = match postman || !openapi::is(&root) {
            true => openapi::Others::default(),
            false => openapi::others(&mut root, path, load),
        };
        Some(Self {
            postman,
            root,
            others,
        })
    }

    fn api(&self, wanted: &Wanted) -> Option<Api> {
        let api = match self.postman {
            true => postman::read(&self.root),
            false => openapi::read(&self.root, &self.others, wanted),
        };
        api.map(Api::sorted)
    }

    /// The calls that the agent names, with everything about them. All of them when it names none.
    fn about(&self, wanted: &[String]) -> Result<Option<Api>> {
        let Some(mut api) = self.api(&Wanted::Most(0)) else {
            return Ok(None);
        };
        let places: Vec<CallPlace> = api.chosen(wanted)?.into_iter().map(Call::place).collect();
        if !places.is_empty() && !self.postman {
            let whole = self.api(&Wanted::Some(&places));
            api = whole.expect("it has been read before");
        }
        if !places.is_empty() {
            api.calls.retain(|call| places.contains(&call.place()));
            // In the order in which the agent has named them.
            let place = |call: &Call| places.iter().position(|place| *place == call.place());
            api.calls.sort_by_key(place);
        }
        Ok(Some(api))
    }
}

impl Api {
    /// Calls stand in the order of their groups.
    fn sorted(mut self) -> Self {
        for call in &self.calls {
            if !self.groups.iter().any(|group| group.name == call.group) {
                self.groups.push(Named {
                    name: call.group.clone(),
                    ..Named::default()
                });
            }
        }
        let calls = &self.calls;
        self.groups
            .retain(|group| calls.iter().any(|call| call.group == group.name));
        let place = |call: &Call| {
            self.groups
                .iter()
                .position(|group| group.name == call.group)
        };
        self.calls.sort_by_key(place);
        self
    }

    /// Calls by method and path, path, name, ID or group.
    fn chosen(&self, wanted: &[String]) -> Result<Vec<&Call>> {
        let same = |text: &str| {
            let text = crate::files::fold(text.trim());
            // Postman writes `:id` and OpenAPI `{id}`.
            let parts = text.split('/').map(|part| match part.strip_prefix(':') {
                Some(name) => format!("{{{name}}}"),
                None => part.into(),
            });
            parts.collect::<Vec<_>>().join("/")
        };
        let mut chosen: Vec<&Call> = Vec::new();
        for one in wanted.iter().filter(|one| !one.trim().is_empty()) {
            let name = same(one);
            let names = |call: &Call| {
                let whole = format!("{} {}", call.method, call.path);
                let names = [&whole, &call.path, &call.name, &call.id];
                names.iter().any(|known| same(known) == name)
            };
            let mut found: Vec<&Call> = self.calls.iter().filter(|call| names(call)).collect();
            if found.is_empty() {
                let in_group = |call: &&Call| same(&call.group) == name;
                found = self.calls.iter().filter(in_group).collect();
            }
            if found.is_empty() {
                return Err(format!(
                    "There is no operation or group “{}”. Call read_api without operations to see all of them.",
                    one.trim()
                ));
            }
            for call in found {
                if !chosen.iter().any(|known| std::ptr::eq(*known, call)) {
                    chosen.push(call);
                }
            }
        }
        Ok(chosen)
    }
}

impl Files {
    fn api_source(&self, path: &str) -> Result<Option<Source>> {
        if !fits(path) {
            return Ok(None);
        }
        // What was read has no secrets any more, and its lines are the ones that are cited.
        let text = text_of(&*self.read(path)?);
        let load = |path: &str| tree::parse(&text_of(&*self.read(path).ok()?));
        Ok(Source::new(&text, path, &load))
    }

    /// The API that a file describes. Nothing if it is a file of another kind. Of very large ones, not all calls have
    /// their details.
    pub fn api(&self, path: &str) -> Result<Option<Api>> {
        let source = self.api_source(path)?;
        Ok(source.and_then(|source| source.api(&Wanted::Most(MOST_SHOWN))))
    }

    /// Everything about one call.
    pub fn api_call(&self, path: &str, place: CallPlace) -> Result<Call> {
        let source = self.api_source(path)?;
        let api = source.and_then(|source| source.api(&Wanted::Some(std::slice::from_ref(&place))));
        let calls = api.map(|api| api.calls).unwrap_or_default();
        let call = calls.into_iter().find(|call| call.place() == place);
        call.ok_or_else(|| "File đã đổi từ lúc mở. Hãy mở lại.".into())
    }

    /// An API as the agent sees it: all operations, or everything about some of them.
    pub fn describe_api(&self, path: &str, wanted: &[String], start: usize) -> Result<String> {
        let all = wanted.iter().all(|one| one.trim().is_empty());
        let api = self.known_api(path, wanted)?;
        Ok(tell::describe(path, &api, all, start))
    }

    fn known_api(&self, path: &str, wanted: &[String]) -> Result<Api> {
        let source = self.api_source(path)?;
        let api = source.map_or(Ok(None), |source| source.about(wanted))?;
        api.ok_or_else(|| {
            format!("“{path}” is no OpenAPI, Swagger or Postman file. Read it with read_file.")
        })
    }

    pub(crate) fn api_tests(&self, trials: &Trials, known: &str) -> Result<Table> {
        let api = self.known_api(&trials.path, &trials.operations)?;
        let all = trials.operations.iter().all(|one| one.trim().is_empty());
        if !all {
            return trials::tests(&api, trials, known);
        }
        let names: Vec<String> = api.calls.iter().map(tell::title).collect();
        trials::few(names.len())?;
        trials::tests(&self.known_api(&trials.path, &names)?, trials, known)
    }
}

fn text_of(reading: &Reading) -> String {
    let lines: Vec<&str> = reading.passages.iter().map(|one| &one.text[..]).collect();
    lines.join("\n")
}

/// The first example, short enough for people.
fn example(node: &Node) -> String {
    let text = match node.said() {
        Some(text) => text.into(),
        None if node.is_null() => return String::new(),
        None => node.pretty(),
    };
    shortened(text)
}

fn shortened(text: String) -> String {
    match text.char_indices().nth(LONGEST_EXAMPLE) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<Api> {
        Source::new(text, "api.yaml", &|_| None)?.api(&Wanted::Most(MOST_SHOWN))
    }

    fn fixtures() -> Files {
        Files::open(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures"
        )))
        .unwrap()
    }

    const OPENAPI: &str = "library-openapi.yaml";
    const POSTMAN: &str = "library.postman_collection.json";

    fn call<'a>(api: &'a Api, id: &str) -> &'a Call {
        let found = api
            .calls
            .iter()
            .find(|call| call.id == id || call.name == id);
        found.unwrap()
    }

    #[test]
    fn openapi_is_read_with_what_it_refers_to() {
        let api = fixtures().api(OPENAPI).unwrap().unwrap();
        assert_eq!(api.form, "OpenAPI 3.0.3");
        assert_eq!(
            api.servers[0].name,
            "https://staging.thu-vien.example.com/v1"
        );
        assert_eq!(api.auth[0].about, "Bearer JWT");
        let titles: Vec<String> = api.calls.iter().map(tell::title).collect();
        let all = [
            "GET /books",
            "POST /books",
            "GET /books/{bookId}",
            "POST /loans",
        ];
        assert_eq!(titles, all);
        assert!(api.missing.is_empty() && api.elsewhere.is_empty());

        let search = call(&api, "searchBooks");
        assert!(search.auth.is_empty());
        assert_eq!(search.inputs[1].name, "page");
        assert_eq!(search.inputs[1].rules.min, "1");
        let content = &search.answers[0].content[0];
        let names: Vec<&str> = content.fields.iter().map(|field| &field.name[..]).collect();
        assert_eq!(
            names[..4],
            ["total", "items", "items[].id", "items[].title"]
        );
        assert_eq!(content.fields[1].kind, "array of Book");

        let create = call(&api, "createBook");
        assert_eq!(create.auth, ["bearerAuth"]);
        let body = &create.body[0];
        assert_eq!((&body.kind[..], body.required), ("NewBook", Some(true)));
        let title = &body.fields[0];
        assert_eq!((&title.name[..], title.required), ("title", Some(true)));
        assert_eq!(title.rules.longest, "200");
        assert_eq!(body.fields[2].rules.values.len(), 3);
        let statuses: Vec<&str> = create.answers.iter().map(|one| &one.status[..]).collect();
        assert_eq!(statuses, ["201", "400", "403", "409"]);

        // The lines are those of the file.
        let text = fixtures().read(OPENAPI).unwrap();
        let line = |number: usize| text.passages[number - 1].text.trim();
        assert_eq!(line(create.first), "post:");
        assert!(line(create.last).contains("ISBN"));
        assert_eq!(line(title.line), "title:");
        assert_eq!(line(create.answers[0].line), "'201':");
    }

    #[test]
    fn swagger_is_read_too() {
        let api = parse(
            r##"{ "swagger": "2.0", "info": { "title": "Kho", "version": "1" },
  "host": "kho.example.com", "basePath": "/api", "schemes": ["https"], "consumes": ["application/json"],
  "securityDefinitions": { "key": { "type": "apiKey", "in": "header", "name": "X-Key" } },
  "paths": { "/items": { "post": {
    "security": [{ "key": [] }],
    "parameters": [
      { "in": "query", "name": "dry", "type": "boolean", "default": false },
      { "in": "body", "name": "item", "required": true, "schema": { "$ref": "#/definitions/Item" } } ],
    "responses": { "default": { "description": "Lỗi", "schema": { "type": "array", "items": { "type": "string" } },
      "examples": { "application/json": ["a"] } } } } } },
  "definitions": { "Item": { "required": ["amount"], "properties": {
    "amount": { "type": "number", "minimum": 0, "exclusiveMinimum": true },
    "part": { "$ref": "#/definitions/Item" },
    "labels": { "type": "object", "additionalProperties": { "type": "string" } },
    "gone": { "$ref": "#/definitions/Gone" },
    "far": { "$ref": "common.json#/Far" } } } } }"##,
        )
        .unwrap();
        assert_eq!(api.form, "Swagger 2.0");
        assert_eq!(api.servers[0].name, "https://kho.example.com/api");
        assert_eq!(api.auth[0].about, "API key in header X-Key");
        let call = &api.calls[0];
        assert_eq!(call.inputs[0].rules.default, "false");
        let fields = &call.body[0].fields;
        // What holds itself has an end.
        let names: Vec<&str> = fields.iter().map(|field| &field.name[..]).collect();
        assert_eq!(names, ["amount", "part", "labels", "gone", "far"]);
        assert_eq!(
            (&fields[0].rules.min[..], &fields[0].rules.above[..]),
            ("", "0")
        );
        assert_eq!(fields[2].kind, "map of string");
        assert_eq!(call.answers[0].content[0].example, "[\n  \"a\"\n]");
        assert!(api.missing.contains("#/definitions/Gone"));
        assert!(api.elsewhere.contains("common.json"));
    }

    #[test]
    fn newer_files_and_variants_are_read() {
        let api = parse(
            "openapi: 3.1.0
info: { title: Trả tiền, version: '2' }
paths:
  /pay:
    post:
      requestBody:
        content:
          application/json:
            schema:
              type: object
              properties:
                amount: { type: integer, exclusiveMinimum: 0 }
                note: { type: [string, 'null'] }
                by:
                  oneOf:
                    - $ref: '#/components/schemas/Card'
                    - $ref: '#/components/schemas/Cash'
                until:
                  anyOf: [{ type: string, format: date }, { type: 'null' }]
      callbacks:
        done:
          '{$request.body#/url}':
            post: { summary: Báo xong, responses: { '204': { description: OK } } }
      responses: {}
webhooks:
  refund:
    post: { responses: {} }
components:
  schemas:
    Card: { type: object, required: [number], properties: { number: { type: string } } }
    Cash: { type: object, properties: { desk: { type: string } } }
",
        )
        .unwrap();
        let groups: Vec<&str> = api.groups.iter().map(|group| &group.name[..]).collect();
        assert_eq!(groups, ["", "Callback", "Webhook"]);
        let fields = &api.calls[0].body[0].fields;
        let shown = |field: &Field| (field.name.clone(), field.kind.clone(), field.only.clone());
        let shown: Vec<_> = fields.iter().map(shown).collect();
        let expected = [
            ("amount", "integer", ""),
            ("note", "string", ""),
            ("by", "Card | Cash", ""),
            ("by.number", "string", "Card"),
            ("by.desk", "string", "Cash"),
            ("until", "string (date)", ""),
        ];
        assert_eq!(
            shown,
            expected.map(|(a, b, c)| (a.into(), b.into(), c.into()))
        );
        assert_eq!(fields[0].rules.above, "0");
        assert!(fields[1].rules.nullable && fields[5].rules.nullable);
    }

    #[test]
    fn collections_are_read_without_their_secrets() {
        let files = fixtures();
        let api = files.api(POSTMAN).unwrap().unwrap();
        let shown = serde_json::to_string(&api).unwrap();
        let text = files.page(POSTMAN, 1).unwrap();
        let told = files
            .describe_api(POSTMAN, &["POST /login".into()], 0)
            .unwrap();
        for text in [&shown, &text, &told] {
            assert!(!text.contains("not-a-real"), "{text}");
        }
        assert_eq!(files.search("not-a-real").unwrap().1, 0);
        assert!(text.contains("thuthu@example.com"));

        assert_eq!(api.servers[0].name, "{{baseUrl}}");
        assert_eq!(
            api.servers[0].about,
            "https://staging.thu-vien.example.com/v1"
        );
        let login = call(&api, "Lấy token");
        assert!(login.auth.is_empty());
        assert_eq!(login.checks, ["Có token"]);
        assert_eq!(login.answers[0].status, "200");
        let change = call(&api, "Sửa giá");
        assert_eq!(
            (&change.path[..], &change.group[..]),
            ("/books/{bookId}", "Sách")
        );
        assert_eq!(change.auth, ["Bearer"]);
        let names: Vec<&str> = change.inputs.iter().map(|one| &one.name[..]).collect();
        assert_eq!(names, ["bookId", "notify", "draft", "X-Branch"]);
        assert_eq!(change.inputs[2].required, Some(false));
        let fields = change.body[0].fields.iter();
        let fields: Vec<_> = fields.map(|one| (&one.name[..], &one.kind[..])).collect();
        let expected = [
            ("price", "string"),
            ("tags", "array of string"),
            ("author", "object"),
            ("author.name", "string"),
        ];
        assert_eq!(fields, expected);
        assert_eq!(change.answers[1].about, "Không có sách này");
    }

    #[test]
    fn a_file_without_lines_gets_some() {
        let text =
            r#"{"openapi":"3.0.0","info":{"title":"a"},"paths":{"/a":{"get":{"responses":{}}}}}"#;
        let clean = readable("a.json", text).unwrap();
        assert!(clean.lines().count() > 8);
        assert!(parse(&clean).unwrap().calls[0].first > 5);
        // Nothing else is touched.
        for (name, text) in [("a.txt", text), ("a.json", r#"{"a":1}"#)] {
            assert_eq!(readable(name, text).unwrap(), text);
        }
        // What may have secrets is not shown when they cannot be found.
        assert!(readable("a.json", r#"{"info":{"_postman_id":"1"},"#).is_none());
        let environment = r#"{"name":"Staging","values":[{"key":"url","value":"https://a.example.com"},
{"key":"apiKey","value":"abc","type":"secret"}],
"_postman_variable_scope":"environment"}"#;
        let api = parse(&readable("a.json", environment).unwrap()).unwrap();
        assert_eq!(api.variables[1].about, secrets::HIDDEN);
        for other in ["swagger: nothing", "{\"a\": \"openapi\"}", "- openapi"] {
            assert!(parse(other).is_none(), "{other}");
        }
    }

    #[test]
    fn the_agent_gets_a_list_and_then_details() {
        let files = fixtures();
        let list = files.describe_api(OPENAPI, &[], 0).unwrap();
        assert!(list.contains("## Sách\n"), "{list}");
        assert!(list.contains("| POST /books — Thêm sách"));
        let one = |name: &str| files.describe_api(OPENAPI, &[name.into()], 0);
        let detail = one("post /books").unwrap();
        for part in [
            "title: string, required, fewest characters 1, most characters 200",
            "one of thieu-nhi, van-hoc, khoa-hoc",
            "409 ISBN đã có trong danh mục",
            "Sign-in: bearerAuth",
        ] {
            assert!(detail.contains(part), "{part}: {detail}");
        }
        assert!(
            one("/books/:bookId")
                .unwrap()
                .contains("GET /books/{bookId}")
        );
        assert!(one("sach").unwrap().contains("Tìm sách"));
        assert!(one("DELETE /books").unwrap_err().contains("no operation"));
        assert!(files.describe_api("README.md", &[], 0).is_err());
    }

    fn trials(path: &str, operations: &[&str]) -> Trials {
        Trials {
            path: path.into(),
            operations: operations.iter().map(ToString::to_string).collect(),
            code: "TC_API".into(),
            requirement: String::new(),
            before: String::new(),
        }
    }

    #[test]
    fn tests_cover_what_the_file_says() {
        let files = fixtures();
        let trials = trials(OPENAPI, &["POST /books", "POST /loans"]);
        let Table { table, notes, .. } = files.api_tests(&trials, "TC_API_007").unwrap();
        for part in [
            "| # POST /books: Thêm sách |",
            "| TC_API_008 | Dữ liệu hợp lệ | Đã đăng nhập (Bearer JWT) |",
            "`  \"title\": \"Dế Mèn phiêu lưu ký\",`",
            "| ### title (body) |",
            "Thiếu trường bắt buộc",
            "Ngay trên mức lớn nhất: 201 ký tự",
            "HTTP 400: Dữ liệu không hợp lệ<br>Nội dung trả về có `code`, `field`",
            r"Không đúng mẫu `^[0-9]{13}$`",
            "| ### author.name (body) |",
            "HTTP 401 (Giả định, cần xác nhận)",
            "HTTP 403: Không phải thủ thư",
            "HTTP 409: ISBN đã có trong danh mục",
            "Nhiều hơn số phần tử lớn nhất | Đã đăng nhập (Bearer JWT) |",
            "HTTP 422 (Giả định, cần xác nhận)",
            "| Trả về 422 |",
            "HTTP 422: Thẻ hết hạn",
        ] {
            assert!(table.contains(part), "{part}\n{table}");
        }
        assert!(!table.contains("Yêu cầu"));
        assert!(notes.iter().all(|note| !note.contains("states no errors")));
        let columns: Vec<usize> = table
            .lines()
            .filter(|line| !line.starts_with("| #"))
            .map(|line| line.matches(" | ").count())
            .collect();
        assert!(columns.iter().all(|count| *count == columns[0]), "{table}");
    }

    #[test]
    fn tests_from_examples_make_no_rules_up() {
        let trials = trials(POSTMAN, &["Sửa giá"]);
        let Table { table, notes, .. } = fixtures().api_tests(&trials, "").unwrap();
        assert!(!table.contains("## Validate"), "{table}");
        assert!(!table.contains("bắt buộc") && !table.contains("draft"));
        assert!(table.contains("HTTP 404: Không có sách này"));
        assert!(table.contains("`bookId` = `42`"));
        assert!(notes.iter().any(|note| note.contains("only examples")));
    }

    #[test]
    fn a_description_can_be_divided_into_files() {
        let folder = tempfile::tempdir().unwrap();
        let put = |path: &str, text: &str| {
            let path = folder.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put(
            "api/main.yaml",
            "openapi: 3.0.0
info: { title: Kho }
paths:
  /items:
    $ref: paths/items.yaml
  /stock:
    get:
      $ref: './paths/stock.yaml'
",
        );
        put(
            "api/paths/items.yaml",
            "post:
  summary: Nhập kho
  requestBody:
    content:
      application/json:
        schema: { $ref: '../schemas.yaml#/Item' }
  responses:
    '400': { $ref: '../main.yaml#/nowhere' }
    '500': { $ref: 'https://example.com/errors.yaml' }
",
        );
        put("api/paths/stock.yaml", "summary: Xem tồn\nresponses: {}\n");
        put(
            "api/schemas.yaml",
            "Item:
  type: object
  properties:
    code: { type: string }
    of: { $ref: '#/Item' }
    unit: { $ref: '../../outside.yaml#/Unit' }
    lost: { $ref: 'lost.yaml' }
",
        );
        let files = Files::open(folder.path()).unwrap();
        let api = files.api("api/main.yaml").unwrap().unwrap();
        let heads = api.calls.iter().map(|call| (&call.name[..], call.place()));
        let expected = [
            (
                "Nhập kho",
                ("api/paths/items.yaml".into(), 1, "POST".into()),
            ),
            ("Xem tồn", ("api/paths/stock.yaml".into(), 1, "GET".into())),
        ];
        assert_eq!(heads.collect::<Vec<_>>(), expected);
        let body = &api.calls[0].body[0];
        assert_eq!(body.kind, "Item");
        let code = &body.fields[0];
        assert_eq!((&code.file[..], code.line), ("api/schemas.yaml", 4));
        // Neither the web nor anything outside of the project is opened.
        let elsewhere: Vec<&str> = api.elsewhere.iter().map(|one| &one[..]).collect();
        let expected = [
            "../../outside.yaml",
            "api/lost.yaml",
            "https://example.com/errors.yaml",
        ];
        assert_eq!(elsewhere, expected);
        assert!(api.missing.contains("#/nowhere"));
        let told = files
            .describe_api("api/main.yaml", &["/items".into()], 0)
            .unwrap();
        assert!(
            told.contains("api/schemas.yaml:4|   code: string"),
            "{told}"
        );
    }

    #[test]
    fn very_large_schemas_are_read_from_the_top() {
        let mut text = String::from(
            "openapi: 3.0.0
info: { title: a }
paths:
  /a:
    get: { responses: { '200': { description: a, content: { application/json: { schema: { $ref: '#/S0' } } } } } }
  /b:
    get: { responses: {} }
",
        );
        // Each of them holds the next one ten times.
        for at in 0..8 {
            text += &format!("S{at}:\n  type: object\n  properties:\n");
            for field in 0..10 {
                text += &format!("    f{field}: {{ $ref: '#/S{}' }}\n", at + 1);
            }
        }
        text += "S8: { type: string }\n";
        let api = parse(&text).unwrap();
        let content = &api.calls[0].answers[0].content[0];
        assert!(content.cut);
        assert_eq!(content.fields.len(), 110);
        let source = Source::new(&text, "a.yaml", &|_| None).unwrap();
        let api = source.api(&Wanted::Most(50)).unwrap();
        assert!(!api.calls[0].partial && api.calls[1].partial);
        let all = source.api(&Wanted::Some(&[api.calls[1].place()])).unwrap();
        assert!(all.calls[0].partial && !all.calls[1].partial);
    }
}
