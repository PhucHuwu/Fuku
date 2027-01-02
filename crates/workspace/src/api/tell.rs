//! An API in words for the agent.

use std::fmt::Write as _;

use super::{Api, Call, Content, Field, Named, Place};

/// Characters that the agent gets at once.
const PAGE: usize = 24_000;
/// Examples of answers can be very long.
const LONGEST_EXAMPLE: usize = 1500;
const LONGEST_TEXT: usize = 600;

/// `all` tells that no calls were asked for, so that only their names are listed.
pub(super) fn describe(path: &str, api: &Api, all: bool, start: usize) -> String {
    let mut out = format!("{path}: {}", api.form);
    if all {
        let _ = writeln!(out, ", {} operations", api.calls.len());
        if start <= 1 {
            general(api, &mut out);
        }
        list(api, start.max(1), &mut out);
        return out;
    }
    out.push_str(". Numbers in front are lines of this file, or of the file that is named with them, to cite them as [[path:line]].\n");
    for (at, call) in api.calls.iter().enumerate() {
        let before = out.len();
        detail(call, &mut out);
        // The first one is shown in any case.
        if out.len() > PAGE && at > 0 {
            out.truncate(before);
            let left: Vec<String> = api.calls[at..].iter().map(title).collect();
            let _ = writeln!(
                out,
                "\nNot shown, as it is too much at once. Ask for these in another call: {}",
                left.join("; ")
            );
            break;
        }
    }
    out
}

fn at(file: &str, line: usize) -> String {
    match file {
        "" => line.to_string(),
        file => format!("{file}:{line}"),
    }
}

pub(super) fn title(call: &Call) -> String {
    format!("{} {}", call.method, call.path)
}

/// On one line, as it goes into a list.
fn line(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    cut(&text, LONGEST_TEXT)
}

fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.into(),
    }
}

fn general(api: &Api, out: &mut String) {
    let mut say = |name: &str, text: &str| {
        if !text.trim().is_empty() {
            let _ = writeln!(out, "{name}: {}", cut(text.trim(), 3000));
        }
    };
    say("Title", &api.title);
    say("Version", &api.version);
    say("About", &api.about);
    let named = |all: &[Named]| {
        let all = all.iter().map(|one| match &line(&one.about)[..] {
            "" => one.name.clone(),
            about => format!("{} ({about})", one.name),
        });
        all.collect::<Vec<_>>().join("; ")
    };
    say("Servers", &named(&api.servers));
    say("Ways to sign in", &named(&api.auth));
    say("Variables", &named(&api.variables));
    let about = api.groups.iter().filter(|group| !group.about.is_empty());
    say("Groups", &named(&about.cloned().collect::<Vec<_>>()));
    let all = |all: &std::collections::BTreeSet<String>| {
        all.iter().cloned().collect::<Vec<_>>().join("; ")
    };
    say(
        "Kept in other files, which were not read. Tell the user what is missing because of that",
        &all(&api.elsewhere),
    );
    say("Referred to, but not in the file", &all(&api.missing));
    if api.form.starts_with("Postman") {
        out.push_str("Fuku has replaced passwords, keys and tokens with •••. A collection only has examples: it does not say which fields are required or what their limits are, so never write that as a fact.\n");
    }
}

fn list(api: &Api, start: usize, out: &mut String) {
    let mut group = None;
    for (index, call) in api.calls.iter().enumerate().skip(start - 1) {
        if out.len() > PAGE {
            let _ = writeln!(out, "There are more. Go on with start = {}.", index + 1);
            return;
        }
        if group != Some(&call.group) {
            group = Some(&call.group);
            let name = match &call.group[..] {
                "" => "Without a group",
                name => name,
            };
            let _ = writeln!(out, "\n## {name}");
        }
        let _ = write!(out, "{}| {}", at(&call.file, call.first), title(call));
        for more in [
            &call.name[..],
            if call.deprecated { "deprecated" } else { "" },
        ] {
            if !more.is_empty() {
                let _ = write!(out, " — {}", line(more));
            }
        }
        out.push('\n');
    }
    if !api.calls.is_empty() {
        out.push_str("\nCall read_api again with operations to get parameters, bodies, answers and errors of the ones that you need.\n");
    }
}

fn detail(call: &Call, out: &mut String) {
    let of = match &call.file[..] {
        "" => String::new(),
        file => format!(" of {file}"),
    };
    let _ = writeln!(
        out,
        "\n## {} (lines {}-{}{of})",
        title(call),
        call.first,
        call.last
    );
    let mut say = |name: &str, text: &str| {
        if !text.trim().is_empty() {
            let _ = writeln!(out, "{name}: {}", cut(text.trim(), 3000));
        }
    };
    say("Name", &call.name);
    say("ID", &call.id);
    say("Group", &call.group);
    say("About", &call.about);
    say("Deprecated", if call.deprecated { "yes" } else { "" });
    let auth = match call.auth.is_empty() {
        true => "none is stated".into(),
        false => call.auth.join(" or "),
    };
    say("Sign-in", &auth);
    say("Checked by scripts", &call.checks.join("; "));
    if !call.inputs.is_empty() {
        out.push_str("Parameters:\n");
        call.inputs.iter().for_each(|one| field(one, out));
    }
    let mut known = Vec::new();
    for body in &call.body {
        content("Body", body, &mut known, out);
    }
    if !call.answers.is_empty() {
        out.push_str("Answers:\n");
    }
    for answer in &call.answers {
        let _ = writeln!(
            out,
            "{}| {} {}",
            at(&answer.file, answer.line),
            answer.status,
            line(&answer.about)
        );
        answer.headers.iter().for_each(|one| field(one, out));
        for one in &answer.content {
            content("  Body", one, &mut known, out);
        }
    }
}

/// Errors often have all the same content. `known` is what was told before.
fn content<'a>(what: &str, content: &'a Content, known: &mut Vec<&'a Content>, out: &mut String) {
    let Content {
        form,
        about,
        required,
        kind,
        fields,
        cut: more,
        example,
    } = content;
    let _ = write!(out, "{what} {form}");
    if !kind.is_empty() {
        let _ = write!(out, ", {kind}");
    }
    if *required == Some(true) {
        out.push_str(", required");
    }
    if !about.is_empty() {
        let _ = write!(out, ": {}", line(about));
    }
    let places = |content: &Content| -> Vec<(String, usize, String)> {
        let fields = content.fields.iter();
        let place = |one: &Field| (one.file.clone(), one.line, one.name.clone());
        fields.map(place).collect()
    };
    let same = |one: &&&Content| one.kind == *kind && places(one) == places(content);
    if !fields.is_empty() && !kind.is_empty() && known.iter().any(|one| same(&one)) {
        out.push_str(", as above\n");
        return;
    }
    known.push(content);
    out.push('\n');
    fields.iter().for_each(|one| field(one, out));
    if *more {
        out.push_str("  Deeper fields are left out. Read the lines of a field with read_file to see what it has.\n");
    }
    if !example.is_empty() {
        let _ = writeln!(out, "  Example:\n{}", cut(example, LONGEST_EXAMPLE));
    }
}

fn field(field: &Field, out: &mut String) {
    let place = match field.place {
        Place::Path => "path ",
        Place::Query => "query ",
        Place::Header => "header ",
        Place::Cookie => "cookie ",
        Place::Body => "",
    };
    let _ = write!(
        out,
        "{}|   {place}{}: {}",
        at(&field.file, field.line),
        field.name,
        field.kind
    );
    if let Some(required) = field.required {
        out.push_str(if required { ", required" } else { ", optional" });
    }
    let rules = &field.rules;
    let limits = [
        ("at least", &rules.min),
        ("at most", &rules.max),
        ("greater than", &rules.above),
        ("less than", &rules.below),
        ("fewest characters", &rules.shortest),
        ("most characters", &rules.longest),
        ("fewest items", &rules.fewest),
        ("most items", &rules.most),
        ("multiple of", &rules.step),
        ("pattern", &rules.pattern),
        ("default", &rules.default),
    ];
    for (name, value) in limits {
        if !value.is_empty() {
            let _ = write!(out, ", {name} {}", line(value));
        }
    }
    if !rules.values.is_empty() {
        let _ = write!(out, ", one of {}", line(&rules.values.join(", ")));
    }
    let facts = [
        (rules.nullable, "may be null"),
        (rules.unique, "without duplicates"),
        (field.deprecated, "deprecated"),
    ];
    for (_, name) in facts.iter().filter(|(is, _)| *is) {
        let _ = write!(out, ", {name}");
    }
    if !field.only.is_empty() {
        let _ = write!(out, ", only for {}", field.only);
    }
    if !field.about.is_empty() {
        let _ = write!(out, ". {}", line(&field.about));
    }
    if !field.example.is_empty() {
        let _ = write!(out, " (example: {})", cut(&line(&field.example), 200));
    }
    out.push('\n');
}
