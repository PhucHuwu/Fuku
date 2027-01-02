//! What the model has in mind, and where it comes from. Servers only tell the sum, so the parts are estimated.

use std::sync::{Mutex, MutexGuard, PoisonError};

use fuku_engine::{Answer, Context};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Names shown for each part, the largest ones.
const NAMED: usize = 8;
/// What a picture takes, whatever is on it.
const PICTURE: f64 = 1500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// How Fuku wants the agent to work.
    Guide,
    /// What the tools are for, and what the smaller ones have returned.
    Tools,
    Skills,
    /// What the user has told about themselves and the project.
    Rules,
    /// Names of files, and what was found in them.
    Project,
    Files,
    Documents,
    Messages,
    Answers,
    /// What the model thought, and what the engine adds.
    Other,
}

/// How full the model's memory is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    #[serde(flatten)]
    pub context: Context,
    /// The largest first. Together they are as much as `context.used`.
    #[serde(default)]
    pub parts: Vec<Portion>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Portion {
    pub part: Part,
    pub tokens: u64,
    /// Files, documents or skills with what each of them takes.
    pub names: Vec<(String, u64)>,
}

/// Counts what goes into the model's memory during a session.
#[derive(Default)]
pub struct Mind(Mutex<Vec<(Part, String, f64)>>);

impl Mind {
    pub(crate) fn add(&self, part: Part, name: &str, text: &str) {
        self.count(part, name, estimate(text));
    }

    fn count(&self, part: Part, name: &str, tokens: f64) {
        let mut known = self.lock();
        match known
            .iter_mut()
            .find(|(other, its, _)| *other == part && its == name)
        {
            Some((_, _, sum)) => *sum += tokens,
            None => known.push((part, name.into(), tokens)),
        }
    }

    /// The agent has used a tool. Both what it wrote and what it got back stay in its mind.
    pub(crate) fn tool(&self, tool: &str, input: &Value, result: &Result<Answer, String>) {
        let named = |name: &str| input[name].as_str().unwrap_or_default().to_string();
        let (part, name) = match tool {
            "read_file" | "read_api" => (Part::Files, named("path")),
            "list_files" | "search" => (Part::Project, String::new()),
            "use_skill" => (Part::Skills, named("name")),
            _ if input["name"].is_string() => (Part::Documents, named("name")),
            _ => (Part::Tools, String::new()),
        };
        self.exchange(part, &name, input, result);
    }

    /// The agent has used another service.
    pub(crate) fn service(&self, title: &str, input: &Value, result: &Result<Answer, String>) {
        self.exchange(Part::Tools, title, input, result);
    }

    fn exchange(&self, part: Part, name: &str, input: &Value, result: &Result<Answer, String>) {
        let (text, pictures) = match result {
            Ok(answer) => (&answer.text, answer.pictures.len()),
            Err(text) => (text, 0),
        };
        let tokens = estimate(&input.to_string()) + estimate(text) + PICTURE * pictures as f64;
        self.count(part, name, tokens);
    }

    /// Divides what the server has counted.
    pub fn view(&self, context: Context) -> Memory {
        let known = self.lock();
        let sum: f64 = known.iter().map(|(_, _, tokens)| tokens).sum();
        // The engine may have dropped something, and every model counts in its own way.
        let scale = (context.used as f64 / sum.max(1.0)).min(1.0);
        let mut parts: Vec<Portion> = Vec::new();
        for (part, name, tokens) in known.iter() {
            let tokens = (tokens * scale) as u64;
            let at = parts.iter().position(|portion| portion.part == *part);
            let at = at.unwrap_or_else(|| {
                parts.push(Portion {
                    part: *part,
                    tokens: 0,
                    names: Vec::new(),
                });
                parts.len() - 1
            });
            parts[at].tokens += tokens;
            if !name.is_empty() {
                parts[at].names.push((name.clone(), tokens));
            }
        }
        for portion in &mut parts {
            portion.names.sort_by_key(|(_, tokens)| u64::MAX - tokens);
            portion.names.truncate(NAMED);
        }
        let told: u64 = parts.iter().map(|portion| portion.tokens).sum();
        parts.push(Portion {
            part: Part::Other,
            tokens: context.used.saturating_sub(told),
            names: Vec::new(),
        });
        parts.retain(|portion| portion.tokens > 0);
        parts.sort_by_key(|portion| u64::MAX - portion.tokens);
        Memory { context, parts }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<(Part, String, f64)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Weights measured with Claude on Vietnamese and English text, code, LaTeX and tables. They were at most 7% off.
fn estimate(text: &str) -> f64 {
    text.chars()
        .map(|char| match char {
            _ if char.is_whitespace() => 0.0,
            _ if char.is_ascii_alphabetic() => 0.36,
            _ if char.is_ascii_digit() => 1.14,
            _ if char.is_ascii() => 0.94,
            _ => 1.6,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parts_add_up_to_what_the_server_counted() {
        let mind = Mind::default();
        mind.add(Part::Guide, "", &"Làm việc cẩn thận. ".repeat(100));
        let read = |path: &str, text: &str| {
            let answer = Answer::from(text.to_string());
            mind.tool("read_file", &json!({ "path": path }), &Ok(answer));
        };
        read("a.txt", &"nội dung ".repeat(50));
        read("b.txt", &"nội dung ".repeat(500));
        read("a.txt", "thêm");
        mind.tool(
            "write_document",
            &json!({ "name": "SRS.docx", "content": "# SRS" }),
            &Ok("Đã lưu.".to_string().into()),
        );
        for used in [40, 1000, 100_000] {
            let context = Context { used, size: None };
            let parts = mind.view(context).parts;
            assert_eq!(parts.iter().map(|part| part.tokens).sum::<u64>(), used);
            assert!(parts.is_sorted_by_key(|part| u64::MAX - part.tokens));
        }
        let context = Context {
            used: 100_000,
            size: None,
        };
        let memory = mind.view(context);
        assert_eq!(memory.parts[0].part, Part::Other);
        let files = memory.parts.iter().find(|one| one.part == Part::Files);
        let names = files.unwrap().names.iter().map(|(name, _)| &name[..]);
        assert_eq!(names.collect::<Vec<_>>(), ["b.txt", "a.txt"]);
        let kept = serde_json::to_value(&memory).unwrap();
        assert_eq!(kept["used"], 100_000);
        assert_eq!(serde_json::from_value::<Memory>(kept).unwrap(), memory);
        // Kept by an earlier version.
        let old: Memory = serde_json::from_value(json!({ "used": 5, "size": null })).unwrap();
        assert_eq!(old.parts, []);
    }
}
