//! What the agent may do without asking. The user chooses it, and Fuku holds back every call that goes further.

use std::sync::{Arc, Mutex, PoisonError};

use fuku_engine::{Answer, Tool};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Entry, Event, Project, Result, conversation::Verdict};

/// Nothing at any level lets the agent run commands or change the files of the project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// It reads and answers.
    #[default]
    Propose,
    /// What it writes waits for the user.
    Ask,
    /// It writes documents. Changes in outside services wait for the user.
    Auto,
    Full,
}

/// Something that the user has allowed the agent to do, exactly as it wanted to.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub tool: String,
    pub input: Value,
}

/// What a call changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Nothing,
    /// Remarks beside a document.
    Beside,
    /// The text of a document, which can wait as a proposal.
    Document,
    /// Something else that Fuku keeps.
    Kept,
    /// Something in an outside service.
    Outside,
}

enum Ruling {
    Go,
    Wait,
    Refuse,
}

const REFUSED: &str = "The user only wants proposals now, so this was not done. Put the proposal into your answer instead: which place would change, and the new text. Tell them that they can choose another permission in the message box if you should write it yourself.";
const WAITS: &str = "NOT done yet. The user now sees a card with exactly this call and decides. Do not repeat the call, and do not say that it is done. Do what does not depend on it, then end with one short sentence that asks them to allow it with the card. If they agree, Fuku carries out this very call and tells you the result with their next message.";

impl Access {
    fn rule(self, reach: Reach) -> Ruling {
        match (self, reach) {
            (_, Reach::Nothing) | (Self::Full, _) => Ruling::Go,
            (Self::Propose, _) => Ruling::Refuse,
            (_, Reach::Outside) | (Self::Ask, Reach::Kept) => Ruling::Wait,
            _ => Ruling::Go,
        }
    }

    /// What the agent has to know about its work from now on.
    pub(crate) fn told(self) -> &'static str {
        match self {
            Self::Propose => {
                "(The user only wants proposals from now on. Read, search and answer, but nothing can be written or changed. Say in your answer what you would change.)\n"
            }
            Self::Ask => {
                "(The user wants to decide about every change from now on. Use your tools as usual: what you write into a document is kept as a proposal, and the user accepts or rejects it with a click when you have finished. Do not ask for permission in addition. Say briefly what you propose, and never that it is saved.)\n"
            }
            Self::Auto => {
                "(From now on you may write documents without asking. Changes in outside services wait for the permission of the user.)\n"
            }
            Self::Full => {
                "(From now on nothing that you do waits for permission, not even changes in outside services. Do only what the user has asked for.)\n"
            }
        }
    }
}

/// Decides about every call of a conversation.
pub(crate) struct Gate {
    access: Mutex<Access>,
    project: Arc<Project>,
    proposing: Arc<Project>,
}

impl Gate {
    /// Nothing can be changed until the user has sent a message, which says how far the agent may go.
    pub fn new(project: Arc<Project>) -> Self {
        Self {
            access: Mutex::default(),
            proposing: project.proposing(),
            project,
        }
    }

    pub fn set(&self, access: Access) {
        *self.access.lock().unwrap_or_else(PoisonError::into_inner) = access;
    }

    pub fn access(&self) -> Access {
        *self.access.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The project as the agent sees and changes it.
    pub fn project(&self) -> Arc<Project> {
        Arc::clone(match self.access() {
            Access::Ask => &self.proposing,
            _ => &self.project,
        })
    }

    /// `about` tells what is done to what, for the user.
    pub fn guard(
        self: &Arc<Self>,
        tool: Tool,
        reach: impl Fn(&Project, &Value) -> Reach + Send + Sync + 'static,
        about: impl Fn(&Value) -> (String, String) + Send + Sync + 'static,
        report: Arc<dyn Fn(Event) + Send + Sync>,
    ) -> Tool {
        let (gate, name) = (Arc::clone(self), tool.name().to_string());
        tool.guarded(
            move |input| match gate.access().rule(reach(&gate.project, input)) {
                Ruling::Go => None,
                Ruling::Refuse => Some(Err(REFUSED.into())),
                Ruling::Wait => {
                    let (action, target) = about(input);
                    report(Event::Entry {
                        entry: Entry::Approval {
                            tool: name.clone(),
                            action,
                            target,
                            input: input.clone(),
                            state: Verdict::Waiting,
                        },
                    });
                    Some(Ok(Answer::from(WAITS.to_string())))
                }
            },
        )
    }
}

fn text<'a>(input: &'a Value, field: &str) -> &'a str {
    input[field].as_str().unwrap_or_default().trim()
}

/// What one of Fuku's own tools changes. Whatever is not known to be harmless counts as a change.
pub(crate) fn reach(tool: &str, project: &Project, input: &Value) -> Reach {
    match tool {
        "ask_user"
        | "propose_outline"
        | "suggest_service"
        | "show_plan"
        | "list_files"
        | "search"
        | "read_file"
        | "read_api"
        | "read_feedback"
        | "read_questions"
        | "read_contradictions"
        | "read_test_runs"
        | "tests_to_repeat"
        | "impact_of_change"
        | "read_document"
        | "check_document"
        | "check_readiness"
        | "trace_coverage"
        | "trace_project"
        | "list_changes"
        | "use_skill" => Reach::Nothing,
        "boundary_values" | "screen_tests" | "api_tests" | "combine_conditions" => {
            match text(input, "document") {
                "" => Reach::Nothing,
                _ => Reach::Document,
            }
        }
        "write_document" | "add_to_document" | "edit_document" => Reach::Document,
        "comment_document" | "save_contradictions" => Reach::Beside,
        // The look of a document that nobody has yet is part of what is proposed.
        "follow_sample"
            if project
                .documents
                .load(text(input, "document"), None)
                .is_err() =>
        {
            Reach::Document
        }
        _ => Reach::Kept,
    }
}

/// The action and what it is about, as in the list of what the agent has done.
pub(crate) fn about(tool: &str, input: &Value) -> (String, String) {
    let all = |list: &str, field: &str| {
        let items = input[list].as_array().into_iter().flatten();
        let names: Vec<&str> = items.map(|item| text(item, field)).collect();
        names.join(", ")
    };
    let (action, target) = match tool {
        "follow_sample" => (
            "follow",
            format!("{} ← {}", text(input, "document"), text(input, "sample")),
        ),
        "confirm_sources" => ("confirm", text(input, "name").into()),
        "confirm_links" => ("fits", all("links", "id")),
        "save_terms" => ("terms", all("terms", "name")),
        "save_skill" => ("learn", text(input, "title").into()),
        "create_test_run" => ("newrun", text(input, "run").into()),
        other => (other, String::new()),
    };
    (action.into(), target)
}

/// Does what the user has allowed, and tells the agent how it went.
pub(crate) async fn carry_out(tools: &[Tool], calls: &[Call]) -> String {
    let mut told = String::new();
    for Call { tool, input } in calls {
        let known = tools.iter().find(|one| one.name() == tool).cloned();
        let given = input.clone();
        let result: Result<Answer> = match known {
            // Tools block while they wait for a service.
            Some(tool) => tokio::task::spawn_blocking(move || tool.run(given))
                .await
                .unwrap_or_else(|_| Err("It broke off.".into())),
            None => Err("The service is not connected any more.".into()),
        };
        let (word, text) = match result {
            Ok(answer) => ("done", answer.text),
            Err(problem) => ("NOT done, it failed", problem),
        };
        told += &format!("- {tool} {input}\n  {word}: {}\n", text.trim());
    }
    if told.is_empty() {
        return told;
    }
    format!(
        "(The user has allowed these calls, and Fuku has just made them. Do not make them again:\n{told})\n"
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_level_stops_what_it_does_not_allow() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        project
            .documents
            .save("a.docx", "một", &project.files)
            .unwrap();
        let gate = Arc::new(Gate::new(Arc::clone(&project)));
        let (asked, made) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(0)));
        // How often a tool was run and the user was asked, at each level.
        let outcome = |name: &'static str, input: Value, outside: Option<bool>| {
            [Access::Propose, Access::Ask, Access::Auto, Access::Full].map(|access| {
                gate.set(access);
                let (asked, made) = (Arc::clone(&asked), Arc::clone(&made));
                let before = (*made.lock().unwrap(), *asked.lock().unwrap());
                let counter = Arc::clone(&made);
                let tool = Tool::declared(
                    name.into(),
                    String::new(),
                    serde_json::Map::new(),
                    move |_| {
                        *counter.lock().unwrap() += 1;
                        Ok(Answer::default())
                    },
                );
                let cards = Arc::clone(&asked);
                let tool = gate.guard(
                    tool,
                    move |project, input| match outside {
                        Some(true) => Reach::Outside,
                        _ => reach(name, project, input),
                    },
                    move |input| about(name, input),
                    Arc::new(move |_| *cards.lock().unwrap() += 1),
                );
                let _ = tool.run(input.clone());
                match (
                    *made.lock().unwrap() - before.0,
                    *asked.lock().unwrap() - before.1,
                ) {
                    (1, 0) => "done",
                    (0, 1) => "asked",
                    (0, 0) => "refused",
                    other => panic!("{other:?}"),
                }
            })
        };
        let all = ["done"; 4];
        assert_eq!(outcome("read_file", json!({}), None), all);
        assert_eq!(outcome("read_api", json!({}), None), all);
        assert_eq!(outcome("screen_tests", json!({}), None), all);
        assert_eq!(outcome("api_tests", json!({}), None), all);
        assert_eq!(outcome("tests_to_repeat", json!({}), None), all);
        assert_eq!(outcome("impact_of_change", json!({}), None), all);
        let kept = ["refused", "asked", "done", "done"];
        assert_eq!(outcome("create_test_run", json!({}), None), kept);
        let writes = ["refused", "done", "done", "done"];
        let table = json!({ "document": "b.xlsx" });
        assert_eq!(outcome("screen_tests", table, None), writes);
        assert_eq!(outcome("write_document", json!({}), None), writes);
        assert_eq!(outcome("comment_document", json!({}), None), writes);
        assert_eq!(outcome("save_contradictions", json!({}), None), writes);
        let new = json!({ "document": "b.docx", "sample": "c.docx" });
        assert_eq!(outcome("follow_sample", new, None), writes);
        let keeps = ["refused", "asked", "done", "done"];
        let old = json!({ "document": "a.docx", "sample": "c.docx" });
        assert_eq!(outcome("follow_sample", old, None), keeps);
        assert_eq!(outcome("save_terms", json!({}), None), keeps);
        assert_eq!(outcome("a_new_tool", json!({}), None), keeps);
        let outside = ["refused", "asked", "asked", "done"];
        assert_eq!(outcome("service_x", json!({}), Some(true)), outside);
        // Until the user has sent something, nothing can change.
        assert_eq!(Gate::new(project).access(), Access::Propose);
    }

    #[tokio::test]
    async fn only_what_was_allowed_is_carried_out() {
        let tool = Tool::declared(
            "service_create".into(),
            String::new(),
            serde_json::Map::new(),
            |input| match input["text"].as_str() {
                Some("lỗi") => Err("no".into()),
                text => Ok(format!("AT-1 {}", text.unwrap_or_default()).into()),
            },
        );
        let call = |tool: &str, text: &str| Call {
            tool: tool.into(),
            input: json!({ "text": text }),
        };
        let calls = [
            call("service_create", "Đổi lịch"),
            call("service_create", "lỗi"),
            call("service_gone", "x"),
        ];
        assert_eq!(carry_out(std::slice::from_ref(&tool), &[]).await, "");
        let told = carry_out(&[tool], &calls).await;
        assert!(told.contains("done: AT-1 Đổi lịch"));
        assert_eq!(told.matches("NOT done").count(), 2);
    }
}
