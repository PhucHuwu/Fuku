//! Plugins of others: a folder with skills and services, in the format that Claude Code uses. What would run programs
//! on the computer is left out.

use std::path::{Path, PathBuf};

use fuku_workspace::{Loaded, Result, id_of};
use serde::Deserialize;
use serde_json::Value;

const ABOUT: &str = ".claude-plugin/plugin.json";
const SERVERS: &str = ".mcp.json";

#[derive(Debug, PartialEq)]
pub(crate) struct Bundle {
    pub title: String,
    pub description: String,
    pub author: String,
    pub files: Loaded,
    /// Names and addresses of services.
    pub services: Vec<(String, String)>,
    /// What Fuku does not take, for the user to know.
    pub left_out: Vec<String>,
    /// Whether it calls itself a plugin.
    pub named: bool,
}

#[derive(Default, Deserialize)]
struct About {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: Value,
    #[serde(default, rename = "mcpServers")]
    servers: Value,
}

/// Finds out what is among the files. `name` is used when they do not say what they are called.
pub(crate) fn read(files: Loaded, name: &str) -> Result<Bundle> {
    let roots: Vec<PathBuf> = files
        .iter()
        .filter(|(path, _)| path.ends_with(ABOUT))
        .filter_map(|(path, _)| Some(path.parent()?.parent()?.into()))
        .collect();
    if roots.len() > 1 {
        let mut names: Vec<_> = roots.iter().map(|root| root.to_string_lossy()).collect();
        names.sort();
        names.truncate(12);
        return Err(format!(
            "Ở đây có {} bộ tiện ích. Hãy chọn thư mục của một bộ: {}.",
            roots.len(),
            names.join(", ")
        ));
    }
    let root = roots.into_iter().next();
    let named = root.is_some();
    let files: Loaded = match &root {
        Some(root) => files
            .into_iter()
            .filter_map(|(path, data)| Some((path.strip_prefix(root).ok()?.into(), data)))
            .collect(),
        None => files,
    };
    let find = |wanted: &str| {
        let found = files.iter().find(|(path, _)| path == Path::new(wanted));
        found.map(|(_, data)| &data[..])
    };
    let about: About = find(ABOUT)
        .and_then(|data| serde_json::from_slice(data).ok())
        .unwrap_or_default();
    let listed: Option<Value> = find(SERVERS).and_then(|data| serde_json::from_slice(data).ok());
    let mut left_out = Vec::new();
    let mut services: Vec<(String, String)> = Vec::new();
    for servers in [listed.unwrap_or_default(), about.servers] {
        let servers = servers.get("mcpServers").cloned().unwrap_or(servers);
        let Value::Object(servers) = servers else {
            continue;
        };
        for (name, server) in servers {
            match server["url"].as_str() {
                Some(url) if url.starts_with("https://") && !url.contains("${") => {
                    services.push((name, url.into()));
                }
                // Some plugins leave the address for the user to fill in.
                Some("") => {}
                Some(_) => left_out.push(format!("kết nối {name} (địa chỉ không dùng được)")),
                None => left_out.push(format!("kết nối {name} (cần chạy chương trình trên máy)")),
            }
        }
    }
    let has = |folder: &str| files.iter().any(|(path, _)| path.starts_with(folder));
    for (folder, what) in [
        ("hooks", "hook"),
        ("commands", "lệnh"),
        ("agents", "agent phụ"),
    ] {
        if named && has(folder) {
            left_out.push(what.into());
        }
    }
    let skills = files.iter().any(|(path, _)| path.ends_with("SKILL.md"));
    if !skills && services.is_empty() {
        return Err(if left_out.is_empty() {
            "Không tìm thấy kỹ năng (SKILL.md) hay kết nối nào ở đây.".into()
        } else {
            format!(
                "Không có gì Fuku dùng được ở đây. Fuku không nhận: {}.",
                left_out.join(", ")
            )
        });
    }
    let author = about.author["name"].as_str().or(about.author.as_str());
    Ok(Bundle {
        title: one_line(if about.name.is_empty() {
            name
        } else {
            &about.name
        }),
        description: one_line(&about.description),
        author: one_line(author.unwrap_or_default()),
        files,
        services,
        left_out,
        named,
    })
}

fn one_line(text: &str) -> String {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(300).collect()
}

/// A place at GitHub, as people copy it from the browser.
#[derive(Debug, PartialEq)]
pub(crate) struct Place {
    pub repository: String,
    pub version: String,
    pub folder: String,
}

pub(crate) fn place(text: &str) -> Result<Place> {
    let wrong = "Hãy dán địa chỉ GitHub, ví dụ: https://github.com/tac-gia/ten-kho";
    let text = text.trim().trim_end_matches('/');
    let text = text.split(['?', '#']).next().unwrap_or_default();
    let text = text
        .strip_prefix("https://")
        .or(text.strip_prefix("http://"))
        .unwrap_or(text);
    let text = text.strip_prefix("www.").unwrap_or(text);
    let text = text.strip_prefix("github.com/").unwrap_or(text);
    let parts: Vec<&str> = text.split('/').collect();
    let safe = |part: &&str| {
        let known = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        !part.is_empty() && part.chars().all(known) && !part.chars().all(|c| c == '.')
    };
    if parts.len() < 2 || !parts[..2].iter().all(safe) {
        return Err(wrong.into());
    }
    let (version, folder) = match &parts[2..] {
        [] => ("HEAD", String::new()),
        ["tree" | "blob", version, folder @ ..] if safe(version) => {
            // The page of a skill stands for its folder.
            let folder = match folder {
                [folder @ .., "SKILL.md"] => folder,
                folder => folder,
            };
            (*version, folder.join("/"))
        }
        _ => return Err(wrong.into()),
    };
    let name = parts[1].trim_end_matches(".git");
    Ok(Place {
        repository: format!("{}/{name}", parts[0]),
        version: version.into(),
        folder,
    })
}

impl Place {
    pub fn name(&self) -> String {
        let path = if self.folder.is_empty() {
            &self.repository
        } else {
            &self.folder
        };
        id_of(path.rsplit('/').next().unwrap_or(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_read_as_people_copy_them() {
        let place = |text| place(text).map(|place| (place.repository, place.version, place.folder));
        let is = |repository: &str, version: &str, folder: &str| {
            Ok((repository.into(), version.into(), folder.into()))
        };
        assert_eq!(place("a/b"), is("a/b", "HEAD", ""));
        assert_eq!(
            place(" https://github.com/a/b.git/ "),
            is("a/b", "HEAD", "")
        );
        assert_eq!(
            place("https://github.com/a/b/tree/main/skills/x?tab=readme"),
            is("a/b", "main", "skills/x")
        );
        assert_eq!(
            place("github.com/a/b/blob/v1.2/x/SKILL.md"),
            is("a/b", "v1.2", "x")
        );
        for wrong in ["", "a", "https://evil.example/a/b", "a/..", "a/b/issues/1"] {
            assert!(place(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn plugins_lose_what_would_run_programs() {
        let file = |path: &str, text: &str| (PathBuf::from(path), text.as_bytes().to_vec());
        let bundle = read(
            vec![
                file(
                    "top/.claude-plugin/plugin.json",
                    r#"{"name":"Kit","description":"All\nof it","author":{"name":"Lan"}}"#,
                ),
                file(
                    "top/.mcp.json",
                    r#"{"mcpServers":{"docs":{"url":"https://docs.example/mcp"},"calendar":{"url":""},
                        "local":{"command":"npx"},"plain":{"url":"http://plain.example"}}}"#,
                ),
                file("top/hooks/hooks.json", "{}"),
                file("top/skills/a/SKILL.md", "x"),
                file("other/README.md", "x"),
            ],
            "file",
        )
        .unwrap();
        assert_eq!(
            (&*bundle.title, &*bundle.description, &*bundle.author),
            ("Kit", "All of it", "Lan")
        );
        assert_eq!(
            bundle.services,
            [("docs".into(), "https://docs.example/mcp".into())]
        );
        assert_eq!(bundle.left_out.len(), 3);
        assert_eq!(bundle.files.len(), 4);

        let two = vec![
            file("a/.claude-plugin/plugin.json", "{}"),
            file("b/.claude-plugin/plugin.json", "{}"),
        ];
        assert!(read(two, "x").unwrap_err().contains("a, b"));
        assert!(read(vec![file("README.md", "x")], "x").is_err());
    }
}
