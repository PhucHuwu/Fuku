//! Tests of an API from its description. Like the tests of a screen, the usual ones are computed, so that none of them
//! is forgotten.

use std::{fmt::Write as _, sync::LazyLock};

use regex::Regex;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{
    Answer, Api, Call, Content, Field, Place, tell,
    tree::{self, Node},
};
use crate::{
    Result,
    screen_tests::{CHECKS, HEAD, NEEDED, SAFETY, following},
    test_data::{self, Kind, LETTERS, Table, around, long, row},
};

const MOST_CALLS: usize = 20;
/// Of one call. Nobody runs the tests of more.
const MOST_FIELDS: usize = 60;
const MOST_VALUES: usize = 8;
const WORKS: (&str, &str) = ("Cao", "Chức năng");
const OTHER: (&str, &str) = ("Trung bình", "Chức năng");
const ASSUMED: &str = "(Giả định, cần xác nhận)";

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub(crate) struct Trials {
    /// Path of the OpenAPI, Swagger or Postman file in the project
    pub path: String,
    /// Operations as read_api lists them, for example "POST /books", or names of groups. At most 20 operations at a time. Empty for all of a small API
    #[serde(default)]
    pub operations: Vec<String>,
    /// Start of the test IDs, for example TC_API_SACH. Fuku adds numbers that continue those in the file
    pub code: String,
    /// ID of the requirement that the operations belong to, for example UC01. Empty if there is none
    #[serde(default)]
    pub requirement: String,
    /// Precondition of all tests, for example "Môi trường staging, đã có 3 quyển sách". Empty if there is none
    #[serde(default)]
    pub before: String,
}

struct Writer<'a> {
    api: &'a Api,
    trials: &'a Trials,
    call: &'a Call,
    table: String,
    next: usize,
    total: usize,
    /// The test with data that are right, which the others start from.
    right: String,
    /// Statuses that have a test.
    seen: Vec<String>,
}

pub(super) fn few(calls: usize) -> Result<()> {
    if calls > MOST_CALLS {
        return Err(format!(
            "These are {calls} operations. Give at most {MOST_CALLS} at a time, for example one group."
        ));
    }
    Ok(())
}

/// Of all calls that the API has here.
pub(super) fn tests(api: &Api, trials: &Trials, known: &str) -> Result<Table> {
    let code = trials.code.trim();
    if code.is_empty() || code.contains(|char: char| char.is_whitespace() || char == '|') {
        return Err("Give the start of the test IDs, without spaces.".into());
    }
    let calls: Vec<&Call> = api.calls.iter().collect();
    if calls.is_empty() {
        return Err("The file has no operations.".into());
    }
    few(calls.len())?;
    let mut out = Writer {
        api,
        trials,
        call: calls[0],
        table: String::new(),
        next: following(known, code),
        total: 0,
        right: String::new(),
        seen: Vec::new(),
    };
    out.row(HEAD);
    out.row(["---"; HEAD.len()]);
    let mut written = String::new();
    for call in &calls {
        let before = out.total;
        (out.call, out.right) = (call, String::new());
        out.seen.clear();
        one(&mut out)?;
        let _ = writeln!(written, "- {}: {}", tell::title(call), out.total - before);
    }
    Ok(Table {
        table: out.table,
        notes: notes(api, &calls),
        written: format!("Đã lập {} test:\n{written}", out.total),
    })
}

impl Writer<'_> {
    fn group(&mut self, depth: usize, name: &str) {
        let name = name.replace('|', "/").replace('\n', " ");
        let _ = writeln!(self.table, "| {} {name} |", "#".repeat(depth));
    }

    /// Without the column for requirements when there are none.
    fn row(&mut self, cells: [&str; HEAD.len()]) {
        let hidden = self.trials.requirement.trim().is_empty();
        let cells = cells.into_iter().zip(HEAD);
        let cells = cells.filter(|(_, name)| !(hidden && *name == "Yêu cầu"));
        let cells: Vec<&str> = cells.map(|(cell, _)| cell).collect();
        row(&mut self.table, &cells);
    }

    fn test(&mut self, title: &str, step: &str, data: &str, expected: &str, how: (&str, &str)) {
        let id = format!("{}_{:03}", self.trials.code.trim(), self.next);
        self.next += 1;
        self.total += 1;
        let mut before: Vec<String> = Vec::new();
        before
            .extend(Some(self.trials.before.trim().into()).filter(|one: &String| !one.is_empty()));
        if !self.call.auth.is_empty() && how.1 != SAFETY.1 {
            before.push(format!("Đã đăng nhập ({})", self.ways_in()));
        }
        let steps = format!("1. {step}\n2. Xem mã HTTP và nội dung trả về");
        let cells = [
            &id,
            self.trials.requirement.trim(),
            title,
            &before.join("\n"),
            &steps,
            data,
            expected,
            how.0,
            how.1,
        ];
        self.row(cells.map(|cell| if cell.is_empty() { "Không có" } else { cell }));
    }

    /// How to sign in, without the names that programs have for it.
    fn ways_in(&self) -> String {
        let ways = self.call.auth.iter().flat_map(|way| way.split(" + "));
        let ways = ways.map(|way| {
            let known = self.api.auth.iter().find(|one| one.name == way);
            let about = known.and_then(|one| one.about.split(". ").next());
            about.filter(|about| !about.is_empty()).unwrap_or(way)
        });
        ways.collect::<Vec<_>>().join(", ")
    }

    /// The status that the file states, or the usual one as an assumption.
    fn refused(&mut self, usual: &str) -> String {
        let stated = self.call.answers.iter().find(|one| one.status == usual);
        let Some(answer) = stated else {
            return format!("HTTP {usual} {ASSUMED}");
        };
        if !self.seen.contains(&answer.status) {
            self.seen.push(answer.status.clone());
        }
        shown(answer)
    }

    /// What comes back for data of a wrong form. An answer that is about one certain situation is none for all of them.
    fn invalid(&mut self) -> String {
        let answers = self.call.answers.iter();
        let mut stated = answers.filter(|one| ["400", "422"].contains(&&one.status[..]));
        let first = stated.clone().next().map(|one| one.status.clone());
        match stated.find(|one| one.about.is_empty() || GENERAL.is_match(&one.about)) {
            Some(answer) => self.refused(&answer.status.clone()),
            None => format!("HTTP {} {ASSUMED}", first.unwrap_or("400".into())),
        }
    }

    /// A call like the right one, with one thing changed.
    fn changed(&self, what: &str) -> String {
        format!(
            "Gọi {} như {}, chỉ đổi {what}",
            code(&tell::title(self.call)),
            self.right
        )
    }
}

fn code(text: &str) -> String {
    format!("`{}`", text.replace('`', "'"))
}

/// An answer that can be compared with what comes back.
fn shown(answer: &Answer) -> String {
    let mut text = format!("HTTP {}", answer.status);
    if !answer.about.trim().is_empty() {
        let about = answer.about.split_whitespace().collect::<Vec<_>>();
        let _ = write!(text, ": {}", about.join(" "));
    }
    let fields = answer.content.first().map(|one| &one.fields[..]);
    let fields = fields.unwrap_or_default().iter();
    let top = fields.filter(|field| !field.name.trim_start_matches("[].").contains(['.', '[']));
    let names: Vec<String> = top.take(15).map(|field| code(&field.name)).collect();
    if !names.is_empty() {
        let _ = write!(text, "\nNội dung trả về có {}", names.join(", "));
    }
    text
}

fn one(out: &mut Writer) -> Result<()> {
    let call = out.call;
    let title = tell::title(call);
    let name = match &call.name[..] {
        "" => title.clone(),
        name => format!("{title}: {name}"),
    };
    out.group(1, &name);
    let gone = |field: &&Field| !field.deprecated || field.required == Some(true);
    let inputs: Vec<&Field> = call.inputs.iter().filter(gone).collect();
    // The first variant is enough to see that the call works.
    let body = call.body.first();
    let only = body.and_then(|body| body.fields.iter().find(|one| !one.only.is_empty()));
    let only = only.map_or("", |field| &field.only[..]);
    let fields = body.map(|body| &body.fields[..]).unwrap_or_default().iter();
    let fields: Vec<&Field> = fields
        .filter(|field| field.only.is_empty() || field.only == only)
        .filter(gone)
        .collect();

    out.group(2, "Luồng đúng");
    let good = call.answers.iter().find(|one| one.status.starts_with('2'));
    let expected = match good {
        Some(answer) => {
            out.seen.push(answer.status.clone());
            shown(answer)
        }
        None => format!("HTTP 200 {ASSUMED}"),
    };
    let step = format!("Gọi {}", code(&title));
    out.right = format!("{}_{:03}", out.trials.code.trim(), out.next);
    let mut everything = inputs.iter().chain(&fields);
    // Examples do not say what is needed, and have what was switched off.
    let examples = everything.any(|field| field.required.is_none());
    let all = data(&inputs, body, &fields, examples);
    out.test("Dữ liệu hợp lệ", &step, &all, &expected, WORKS);
    let few = data(&inputs, body, &fields, true);
    if !examples
        && few != all
        && (inputs.iter().chain(&fields)).any(|field| field.required == Some(false))
    {
        out.test("Chỉ gửi các trường bắt buộc", &step, &few, &expected, WORKS);
    }

    let checked: Vec<&Field> = inputs.iter().chain(&fields).copied().collect();
    let mut begun = false;
    for field in checked.into_iter().take(MOST_FIELDS) {
        let tests = tests_of(field)?;
        if tests.is_empty() {
            continue;
        }
        if !begun {
            out.group(2, "Validate dữ liệu gửi lên");
            begun = true;
        }
        out.group(3, &named(field));
        for Trial { title, value, good } in tests {
            let (what, how) = match value.is_empty() {
                true => ("(không gửi)".into(), NEEDED),
                false => (value, CHECKS),
            };
            let result = match good {
                true => format!("Được chấp nhận, như {}", out.right),
                false => out.invalid(),
            };
            let step = out.changed(&code(&field.name));
            let data = format!("{} = {what}", code(&field.name));
            out.test(&title, &step, &data, &result, how);
        }
    }
    others(out, &inputs, body);
    Ok(())
}

/// Signing in, what does not exist, and everything else that the file says can come back.
fn others(out: &mut Writer, inputs: &[&Field], body: Option<&Content>) {
    let call = out.call;
    let whole = format!("Gọi {} như {}", code(&tell::title(call)), out.right);
    if !call.auth.is_empty() {
        out.group(2, "Đăng nhập và phân quyền");
        let result = out.refused("401");
        let step = format!("{whole}, nhưng bỏ thông tin đăng nhập");
        out.test("Chưa đăng nhập", &step, "", &result, SAFETY);
        let step = format!("{whole}, nhưng dùng thông tin đăng nhập sai hoặc đã hết hạn");
        out.test(
            "Thông tin đăng nhập không còn đúng",
            &step,
            "",
            &result,
            SAFETY,
        );
        if call.answers.iter().any(|one| one.status == "403") {
            let result = out.refused("403");
            let step = format!("{whole}, bằng tài khoản không có quyền");
            out.test("Không có quyền", &step, "", &result, SAFETY);
        }
    }
    out.group(2, "Lỗi khác");
    let before = out.total;
    for field in inputs.iter().filter(|field| field.place == Place::Path) {
        let number = field.kind.starts_with("integer") || field.kind.starts_with("number");
        let value = match field.kind.contains("uuid") {
            true => "00000000-0000-4000-8000-000000000000",
            _ if number || field.example.parse::<u64>().is_ok() => "999999999",
            _ => "khong-ton-tai",
        };
        let result = out.refused("404");
        let step = out.changed(&code(&field.name));
        let data = format!("{} = {}", code(&field.name), code(value));
        let title = format!("{} không tồn tại", code(&field.name));
        out.test(&title, &step, &data, &result, OTHER);
    }
    if body.is_some_and(|body| body.form.contains("json")) {
        let result = out.invalid();
        let step = format!("{whole}, nhưng gửi nội dung không phải JSON");
        out.test("Nội dung bị hỏng", &step, "`{\"a\": `", &result, CHECKS);
    }
    for answer in &call.answers {
        // Nobody can bring about the errors of a server.
        let status = &answer.status;
        if out.seen.contains(status) || status.starts_with('5') || status == "default" {
            continue;
        }
        let about = answer
            .about
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let what = if about.is_empty() { status } else { &about };
        let title = format!("Trả về {status}");
        let step = format!("Gọi {} trong tình huống: {what}", code(&tell::title(call)));
        let data = format!("Tự chuẩn bị dữ liệu cho tình huống này {ASSUMED}");
        out.test(&title, &step, &data, &shown(answer), OTHER);
    }
    if out.total == before {
        // A group without tests says nothing.
        let end = out.table.trim_end().rfind('\n').map_or(0, |at| at + 1);
        out.table.truncate(end);
    }
}

fn named(field: &Field) -> String {
    let place = match field.place {
        Place::Path => "path",
        Place::Query => "query",
        Place::Header => "header",
        Place::Cookie => "cookie",
        Place::Body => "body",
    };
    format!("{} ({place})", field.name)
}

struct Trial {
    title: String,
    /// Empty when the field is not sent at all.
    value: String,
    good: bool,
}

fn tests_of(field: &Field) -> Result<Vec<Trial>> {
    let mut tests = Vec::new();
    let mut add = |title: &str, value: &str, good: bool| {
        tests.push(Trial {
            title: title.into(),
            value: value.into(),
            good,
        });
    };
    let rules = &field.rules;
    let (kind, format) = match field.kind.split_once(" (") {
        Some((kind, format)) => (kind, format.trim_end_matches(')')),
        None => (&field.kind[..], ""),
    };
    let needed = field.required == Some(true);
    // Without it, the address would be that of another call.
    if needed && field.place != Place::Path {
        add("Thiếu trường bắt buộc", "", false);
        if field.place == Place::Body && !rules.nullable {
            add("Giá trị null", "null", false);
        }
    }
    // What is only known from an example has no rules.
    if field.required.is_none() {
        return Ok(tests);
    }
    if !rules.values.is_empty() {
        for value in rules.values.iter().take(MOST_VALUES) {
            add(&format!("Giá trị {value}"), &code(value), true);
        }
        add(
            "Giá trị ngoài danh sách",
            "`KHONG_CO_TRONG_DANH_SACH`",
            false,
        );
        return Ok(tests);
    }
    let whole = kind == "integer";
    match kind {
        "integer" | "number" => {
            add("Không phải số", "`abc`", false);
            if whole {
                add("Có phần thập phân", "1.5", false);
            }
        }
        "boolean" => add("Không phải true hoặc false", "`abc`", false),
        "string" => match format {
            "date" => {
                add("Ngày không có thật", "2026-02-30", false);
                add(
                    "Sai dạng ngày (phải là năm-tháng-ngày)",
                    "15/01/2026",
                    false,
                );
            }
            "date-time" => {
                add("Giờ không có thật", "2026-01-15T25:00:00Z", false);
                add("Sai dạng ngày giờ", "15/01/2026 08:00", false);
            }
            "email" => {
                add("Sai dạng email", "an.nguyen", false);
                add("Thiếu tên trước @", "@example.com", false);
            }
            "uuid" => add("Sai dạng UUID", "123", false),
            "uri" | "url" => add("Sai dạng địa chỉ", "khong phai dia chi", false),
            _ => {}
        },
        _ if kind.starts_with("array") => {
            let count = |text: &str| text.parse::<u64>().ok();
            if let Some(fewest) = count(&rules.fewest).filter(|count| *count > 0) {
                let value = format!("Danh sách có {} phần tử", fewest - 1);
                add("Ít hơn số phần tử nhỏ nhất", &value, false);
            }
            if let Some(most) = count(&rules.most) {
                let value = format!("Danh sách có {} phần tử", most.saturating_add(1));
                add("Nhiều hơn số phần tử lớn nhất", &value, false);
            }
            if rules.unique {
                add(
                    "Có phần tử trùng nhau",
                    "Danh sách có 2 phần tử giống nhau",
                    false,
                );
            }
        }
        _ => {}
    }
    for (limit, sign) in [(&rules.above, "lớn hơn"), (&rules.below, "nhỏ hơn")] {
        if !limit.is_empty() {
            add(
                &format!("Bằng giới hạn (phải {sign} {limit})"),
                limit,
                false,
            );
        }
    }
    if let Ok(step) = rules.step.parse::<u64>()
        && step > 1
    {
        let title = format!("Không phải bội số của {step}");
        add(&title, &(step + 1).to_string(), false);
    }
    if !rules.pattern.is_empty() {
        let value = mismatch(&rules.pattern);
        add(
            &format!("Không đúng mẫu {}", code(&rules.pattern)),
            &value,
            false,
        );
    }
    let limits = match kind {
        "integer" | "number" => Some((Kind::Number, &rules.min, &rules.max)),
        // Any text of the right length would not fit a format or a pattern.
        "string" if rules.pattern.is_empty() && format.is_empty() => {
            Some((Kind::Text, &rules.shortest, &rules.longest))
        }
        _ => None,
    };
    if let Some((kind, min, max)) = limits {
        // One character is no less than nothing.
        let min = if kind == Kind::Text && min == "0" {
            ""
        } else {
            min
        };
        let limits = test_data::Field {
            name: field.name.clone(),
            kind,
            min: min.into(),
            max: max.into(),
            step: rules.step.clone(),
            required: needed,
        };
        // Limits such as 1e9 are left to people.
        for case in around(&limits).unwrap_or_default() {
            add(&case.what, &case.value, case.valid);
        }
        if kind == Kind::Text && !min.is_empty() {
            add("Chuỗi rỗng", "\"\"", false);
        }
    }
    Ok(tests)
}

/// A value that a pattern does not accept.
fn mismatch(pattern: &str) -> String {
    let values = ["###", "abc", "123", " "];
    let pattern = Regex::new(pattern).ok();
    let value = pattern.and_then(|pattern| {
        let mut values = values.into_iter();
        values.find(|value| !pattern.is_match(value))
    });
    value.map_or("Một giá trị không đúng mẫu".into(), code)
}

/// A value that the field accepts, as far as the file says.
fn right(field: &Field) -> Node {
    let rules = &field.rules;
    let kind = field.kind.split(" (").next().unwrap_or_default();
    let text = ["integer", "number", "boolean"]
        .iter()
        .all(|plain| !kind.ends_with(plain));
    let word = |value: &str| Node::word(value, text);
    for known in [
        Some(&field.example),
        rules.values.first(),
        Some(&rules.default),
    ] {
        if let Some(known) = known.filter(|known| !known.is_empty() && !known.contains('\n')) {
            return word(known);
        }
    }
    let number = |text: &str| text.parse::<i64>().ok();
    match kind.trim_start_matches("array of ") {
        "boolean" => word("true"),
        "integer" | "number" => {
            let above = number(&rules.above).map(|above| above + 1);
            let least = number(&rules.min).or(above);
            let most = number(&rules.max).or(number(&rules.below).map(|below| below - 1));
            let value = least.unwrap_or(1).max(1).min(most.unwrap_or(i64::MAX));
            word(&value.to_string())
        }
        "string" => {
            let format = field.kind.split_once('(').map_or("", |(_, format)| format);
            match format.trim_end_matches(')') {
                "date" => word("2026-01-15"),
                "date-time" => word("2026-01-15T08:00:00Z"),
                "email" => word("an.nguyen@example.com"),
                "uuid" => word("3f2b8c1e-5d4a-4f6b-9c7d-1a2b3c4d5e6f"),
                "uri" | "url" => word("https://example.com"),
                _ if !rules.pattern.is_empty() => word("(giá trị đúng mẫu)"),
                _ => {
                    let least = rules.shortest.parse().unwrap_or(0);
                    let most = rules.longest.parse().unwrap_or(usize::MAX);
                    let usual = 10.clamp(least, most.max(least));
                    word(&long(LETTERS, usual.clamp(1, 300)))
                }
            }
        }
        "object" | "any" => Node::map(Vec::new()),
        kind if kind.starts_with("map of") => Node::map(Vec::new()),
        // What has a name of its own is an object.
        _ => Node::map(Vec::new()),
    }
}

/// The fields right inside of `way`, as JSON.
fn inside(fields: &[&Field], way: &str) -> Node {
    let mut entries: Vec<(String, Node)> = Vec::new();
    for field in fields {
        let Some(name) = field.name.strip_prefix(way) else {
            continue;
        };
        let name = name.strip_prefix('.').unwrap_or(name);
        let known = entries.iter().any(|(known, _)| known == name);
        if name.is_empty() || name.contains(['.', '[', '*']) || known {
            continue;
        }
        let holds = |way: &str| {
            let way = format!("{way}.");
            fields.iter().any(|other| other.name.starts_with(&way))
        };
        let list = format!("{}[]", field.name);
        let node = match () {
            () if holds(&list) => Node::list(vec![inside(fields, &list)]),
            () if holds(&field.name) => inside(fields, &field.name),
            () if field.kind.starts_with("array") => Node::list(vec![right(field)]),
            () => right(field),
        };
        entries.push((name.into(), node));
    }
    Node::map(entries)
}

/// What is sent, in words that can be copied.
fn data(inputs: &[&Field], body: Option<&Content>, fields: &[&Field], few: bool) -> String {
    let wanted = |field: &&&Field| !few || field.required != Some(false);
    let mut lines: Vec<String> = Vec::new();
    for field in inputs.iter().filter(wanted) {
        let value = right(field);
        let value = match value.said() {
            Some(value) => value.to_string(),
            None => value.pretty().split_whitespace().collect(),
        };
        lines.push(format!("{} = {}", code(&field.name), code(&value)));
    }
    let Some(body) = body else {
        return lines.join("\n");
    };
    // Without a field that holds others, these are not sent either.
    let mut left_out: Vec<String> = Vec::new();
    let sent = fields.iter().filter(|field| {
        let inside = |way: &String| {
            let rest = field.name.strip_prefix(&way[..]);
            rest.is_some_and(|rest| rest.starts_with(['.', '[']))
        };
        let out = !wanted(field) || left_out.iter().any(inside);
        if out {
            left_out.push(field.name.clone());
        }
        !out
    });
    let sent: Vec<&Field> = sent.copied().collect();
    if !body.form.contains("json") {
        let fields = sent.iter().map(|field| {
            let value = right(field);
            let value = match &field.kind[..] {
                "file" | "string (binary)" => "(chọn một file)".into(),
                _ => code(value.said().unwrap_or_default()),
            };
            format!("{} = {value}", code(&field.name))
        });
        lines.extend(fields);
        if sent.is_empty() && !body.example.is_empty() {
            lines.extend(body.example.lines().map(code));
        }
        return lines.join("\n");
    }
    let example = (!few && !body.example.is_empty()).then(|| body.example.clone());
    let text = example.unwrap_or_else(|| {
        let list = sent
            .first()
            .is_some_and(|field| field.name.starts_with("[]"));
        match list {
            true => Node::list(vec![inside(&sent, "[]")]).pretty(),
            false => inside(&sent, "").pretty(),
        }
    });
    // An example on one line is hard to read.
    let text = match tree::json(&text) {
        Some(node) => node.pretty(),
        None => text,
    };
    lines.extend(text.lines().map(code));
    lines.join("\n")
}

static GENERAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)valid|bad request|unprocessable|không hợp lệ|sai dữ liệu|dữ liệu sai")
        .expect("the pattern is valid")
});
static NUMBERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[1-5][0-9X]{2}$").expect("the pattern is valid"));

/// What the agent has to find out.
fn notes(api: &Api, calls: &[&Call]) -> Vec<String> {
    let list = |fits: &dyn Fn(&Call) -> bool| {
        let fitting = calls.iter().filter(|call| fits(call));
        let names: Vec<String> = fitting.map(|call| tell::title(call)).collect();
        (!names.is_empty()).then(|| names.join("; "))
    };
    let errors = |call: &Call| {
        let mut statuses = call.answers.iter().map(|one| &one.status);
        statuses.any(|status| NUMBERS.is_match(status) && status.starts_with('4'))
    };
    let mut notes = vec![
        "These tests come from the description of the API alone. Add what it does not say, from the requirements and the source code: rules between fields, what is stored, the order of calls, calls that are sent twice, paging. Replace each “(Giả định, cần xác nhận)” for which a source gives the answer.".to_string(),
    ];
    if let Some(names) = list(&|call| !errors(call)) {
        notes.push(format!(
            "The file states no errors for: {names}. The statuses there are assumptions."
        ));
    }
    if api.form.starts_with("Postman") {
        notes.push("A Postman collection has only examples. It does not say which fields are required or what their limits are, so there are no tests for that. Look for it in the requirements or the source code, or ask the user, and take boundary values from boundary_values.".into());
    }
    if let Some(names) = list(&|call| call.checks.iter().any(|check| !check.is_empty())) {
        notes.push(format!(
            "The collection has its own checks for: {names}. Read them with read_api, and cover what they check."
        ));
    }
    notes
}
