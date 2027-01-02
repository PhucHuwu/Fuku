//! Passwords, keys and tokens in the files of Postman. People save requests with them, and neither the AI nor a
//! document may get to see them.

use std::{ops::Range, sync::LazyLock};

use regex::{Captures, Regex};

use super::tree::{Node, Value, quote};

/// Stands in place of what is hidden.
pub(crate) const HIDDEN: &str = "•••";

/// Settings of a way to sign in that are no secret, in small letters.
const HARMLESS: [&str; 24] = [
    "in",
    "key",
    "type",
    "algorithm",
    "realm",
    "region",
    "service",
    "scope",
    "state",
    "version",
    "addtokento",
    "headerprefix",
    "tokenname",
    "tokentype",
    "grant_type",
    "signaturemethod",
    "accesstokenurl",
    "authurl",
    "refreshtokenurl",
    "redirect_uri",
    "client_authentication",
    "usebrowser",
    "disableretryrequest",
    "usetokentype",
];

macro_rules! pattern {
    ($name:ident, $text:literal) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($text).expect("the pattern is valid"));
    };
}

// A name and its value in JSON, in scripts, in XML, and in addresses and forms.
pattern!(
    MEMBER,
    r#"(["'])([\w\-. ]{2,60})(["']\s*[:,]\s*)(?:"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|(-?[0-9][0-9.]*))"#
);
pattern!(TAG, r"<([\w\-.:]{2,60})(\s[^<>]*)?>([^<>]+)</");
pattern!(
    PARAMETER,
    r#"(^|[?&\s;])([\w\-.\[\]]{2,60})=([^&\s"'<>;]+)"#
);
pattern!(
    SIGNED_IN,
    r"(?i)\b(bearer|basic|digest|token)\s+([\w\-.~+/]{8,}=*)"
);
pattern!(USER, r"(://)([^/\s:@{}]+):([^/\s@{}]+)@");
// What tokens and keys of well-known services look like.
pattern!(
    KNOWN,
    r"\b(eyJ[\w\-]{8,}\.[\w\-]+(\.[\w\-]*)?|(sk|pk|rk)[-_](live|test|proj|ant)[\w\-]{10,}|sk-[\w\-]{20,}|gh[pousr]_\w{20,}|github_pat_\w{20,}|glpat-[\w\-]{16,}|xox[abprs]-[\w\-]{10,}|AKIA[0-9A-Z]{12,}|AIza[\w\-]{30,}|PMAK-[\w\-]{20,})"
);
pattern!(
    PRIVATE_KEY,
    r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|$)"
);

/// Whether something with this name is usually secret.
fn secret(name: &str) -> bool {
    let name = crate::files::fold(name);
    let name: String = name.chars().filter(|char| char.is_alphanumeric()).collect();
    const TELLING: [&str; 18] = [
        "password",
        "passwd",
        "passphrase",
        "pwd",
        "matkhau",
        "secret",
        "token",
        "apikey",
        "accesskey",
        "authkey",
        "privatekey",
        "subscriptionkey",
        "authorization",
        "credential",
        "cookie",
        "sessionid",
        "signature",
        "otp",
    ];
    // About a token, and not the token itself.
    const ABOUT: [&str; 9] = [
        "type",
        "url",
        "uri",
        "name",
        "expiresin",
        "expiresat",
        "expiry",
        "length",
        "policy",
    ];
    !ABOUT.iter().any(|end| name.ends_with(end)) && TELLING.iter().any(|part| name.contains(part))
}

/// Hides a value. What only names a variable says nothing, and the kind of a token does not either.
fn hide(value: &str) -> String {
    let value = value.trim();
    let variable =
        value.starts_with("{{") && value.ends_with("}}") && value.matches("{{").count() == 1;
    if value.is_empty() || variable || value.starts_with("<") && value.ends_with('>') {
        return value.into();
    }
    match value.split_once(' ') {
        Some((kind, rest))
            if ["bearer", "basic", "digest", "token"].contains(&&kind.to_lowercase()[..]) =>
        {
            format!("{kind} {}", hide(rest))
        }
        _ => HIDDEN.into(),
    }
}

/// Hides secrets inside of a text, such as the body of a request or a script.
fn clean(text: &str) -> String {
    let text = PRIVATE_KEY.replace_all(text, HIDDEN);
    let text = KNOWN.replace_all(&text, HIDDEN);
    let text = MEMBER.replace_all(&text, |found: &Captures| {
        let value = found.get(4).or(found.get(5)).or(found.get(6));
        let (whole, value) = (&found[0], value.map_or("", |value| value.as_str()));
        if !secret(&found[2]) || value.is_empty() {
            return whole.to_string();
        }
        let sign = if found.get(5).is_some() { "'" } else { "\"" };
        format!(
            "{0}{1}{2}{sign}{3}{sign}",
            &found[1],
            &found[2],
            &found[3],
            hide(value)
        )
    });
    let text = TAG.replace_all(&text, |found: &Captures| {
        if !secret(&found[1]) {
            return found[0].to_string();
        }
        let more = found.get(2).map_or("", |more| more.as_str());
        format!("<{}{more}>{}</", &found[1], hide(&found[3]))
    });
    let text = PARAMETER.replace_all(&text, |found: &Captures| {
        if !secret(&found[2]) {
            return found[0].to_string();
        }
        format!("{}{}={}", &found[1], &found[2], hide(&found[3]))
    });
    let text = USER.replace_all(&text, |found: &Captures| {
        format!("{0}{HIDDEN}:{HIDDEN}@", &found[1])
    });
    let text = SIGNED_IN.replace_all(&text, |found: &Captures| {
        // Words such as "token authentication" are no secret.
        let word = found[2].chars().all(|char| char.is_ascii_lowercase());
        if word {
            return found[0].to_string();
        }
        format!("{} {HIDDEN}", &found[1])
    });
    text.into_owned()
}

/// What has to be written instead at which places of the text.
#[derive(Default)]
struct Changes(Vec<(Range<usize>, String)>);

impl Changes {
    fn set(&mut self, node: &Node, text: &str) {
        if node.said().is_some_and(|known| known != text) {
            self.0.push((node.at.clone(), quote(text)));
        }
    }

    fn walk(&mut self, node: &Node) {
        match &node.value {
            Value::Word { text, quoted } => {
                if *quoted {
                    self.set(node, &clean(text));
                }
            }
            Value::List(items) => items.iter().for_each(|item| self.walk(item)),
            Value::Map(entries) => {
                let named = node.get("key").and_then(Node::said).unwrap_or_default();
                let marked = node.text("type") == "secret" || secret(named);
                for entry in entries {
                    let value = &entry.node;
                    let whole = (marked && entry.key == "value") || secret(&entry.key);
                    match value.said() {
                        _ if entry.key == "auth" => self.sign_in(value),
                        Some(text) if whole => self.set(value, &hide(text)),
                        _ => self.walk(value),
                    }
                }
            }
        }
    }

    /// `{"type": "bearer", "bearer": [{"key": "token", "value": "…"}]}`, or with an object in older files.
    fn sign_in(&mut self, auth: &Node) {
        let harmless = |name: &str| HARMLESS.contains(&&name.to_lowercase()[..]);
        for entry in auth.entries() {
            for item in entry.node.items() {
                if harmless(&item.text("key")) {
                    continue;
                }
                if let Some(value) = item.get("value") {
                    self.all(value);
                }
            }
            for inner in entry.node.entries() {
                if !harmless(&inner.key) {
                    self.all(&inner.node);
                }
            }
        }
    }

    fn all(&mut self, node: &Node) {
        match node.said() {
            Some("true" | "false") => {}
            Some(text) => self.set(node, &hide(text)),
            None => {
                node.items().iter().for_each(|item| self.all(item));
                node.entries().iter().for_each(|one| self.all(&one.node));
            }
        }
    }
}

/// The text of a file of Postman without the secrets in it. All lines stay where they are.
pub(super) fn without(text: &str, root: &Node) -> String {
    let mut changes = Changes::default();
    changes.walk(root);
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (place, instead) in changes.0 {
        out.push_str(&text[done..place.start]);
        out.push_str(&instead);
        done = place.end;
    }
    out.push_str(&text[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::tree;

    fn hidden(text: &str) -> String {
        without(text, &tree::json(text).unwrap())
    }

    #[test]
    fn nothing_secret_is_left() {
        let text = r#"{
  "auth": { "type": "apikey", "apikey": [
    { "key": "key", "value": "X-Api-Key" }, { "key": "value", "value": "S3CR3T-a" }, { "key": "in", "value": "header" } ] },
  "old": { "auth": { "type": "basic", "basic": { "username": "S3CR3T-b", "password": "S3CR3T-c", "showPassword": false } } },
  "variable": [
    { "key": "baseUrl", "value": "https://api.example.com" },
    { "key": "accessToken", "value": "S3CR3T-d" },
    { "key": "ma_bi_mat", "value": "S3CR3T-e", "type": "secret" },
    { "key": "pin", "value": "{{pin}}", "type": "secret" } ],
  "item": [ { "request": {
    "header": [
      { "key": "Authorization", "value": "Bearer S3CR3T-fffffff" },
      { "key": "X-Trace", "value": "Basic UzNDUjNULWc6eA==" },
      { "key": "Cookie", "value": "{{session}}" } ],
    "body": { "mode": "raw", "raw": "{\n  \"email\": \"an@example.com\",\n  \"password\": \"S3CR3T\\\"-g\", 'pwd': 'S3CR3T-h', \"otp\": 583123\n}" },
    "url": { "raw": "https://S3CR3T-i:S3CR3T-j@example.com/a?api_key=S3CR3T-k&page=2",
      "query": [ { "key": "api_key", "value": "S3CR3T-k" }, { "key": "page", "value": "2" } ] } },
    "event": [ { "script": { "exec": [ "pm.environment.set(\"refresh_token\", \"S3CR3T-l\");", "// token expires soon" ] } } ],
    "response": [ { "body": "<login><matKhau>S3CR3T-m</matKhau><ten>An</ten></login>" },
      { "body": "{\"token_type\":\"Bearer\",\"expires_in\":3600,\"id\":\"eyJhbGciOiJIUzI1NiJ9.eyJTM0NSM1QiOjF9.c2ln\"}" } ] } ]
}"#;
        let clean = hidden(text);
        assert!(!clean.contains("S3CR3T"), "{clean}");
        assert!(!clean.contains("583123") && !clean.contains("eyJ") && !clean.contains("UzND"));
        for kept in [
            "X-Api-Key",
            "https://api.example.com",
            "{{pin}}",
            "{{session}}",
            "\"Bearer •••\"",
            "an@example.com",
            "page=2",
            "// token expires soon",
            "<ten>An</ten>",
            r#"\"token_type\":\"Bearer\",\"expires_in\":3600"#,
        ] {
            assert!(clean.contains(kept), "{kept}: {clean}");
        }
        // It is still the same file, line by line.
        assert_eq!(clean.lines().count(), text.lines().count());
        assert!(tree::json(&clean).is_some());
        assert_eq!(hidden(&clean), clean);
    }
}
