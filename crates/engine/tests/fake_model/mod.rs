//! A scripted model server that speaks all three API formats. It lets tests run the real engines without an account.

use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::{Bytes, to_bytes},
    extract::Request,
    http::{HeaderMap, StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
};
use fuku_engine::{ModelLimits, Protocol, Provider};
use serde_json::{Value, json};
use tokio::net::TcpListener;

pub const KEY: &str = "user-secret-key";
const MODEL: &str = "fake-model";

/// What the model does when it is called.
#[derive(Clone)]
pub enum Step {
    Call(&'static str, Value),
    Say(&'static str),
    Fail(u16),
    Hang,
}

/// One request from an engine.
pub struct Call {
    pub protocol: Protocol,
    /// Tools the engine offered to the model.
    pub tools: Vec<String>,
    pub key: String,
    /// Results of earlier tool calls, in order.
    pub results: Vec<String>,
    pub body: String,
}

pub struct FakeModel {
    url: String,
    history: Arc<Mutex<History>>,
}

#[derive(Default)]
struct History {
    steps_played: usize,
    new_calls: Vec<Call>,
    names_asked: usize,
}

impl FakeModel {
    /// Plays the script one step for each call, and repeats the last step.
    pub async fn start(script: Vec<Step>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let history = Arc::<Mutex<History>>::default();
        let shared = Arc::clone(&history);
        let app = Router::new()
            .fallback(move |request: Request| answer(request, script.clone(), Arc::clone(&shared)));
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { url, history }
    }

    pub fn provider(&self, protocol: Protocol) -> Provider {
        Provider {
            protocol,
            base_url: self.url.clone(),
            api_key: KEY.into(),
            model: MODEL.into(),
            limits: ModelLimits::default(),
        }
    }

    /// The calls since the last time this was asked.
    pub fn new_calls(&self) -> Vec<Call> {
        std::mem::take(&mut self.history.lock().unwrap().new_calls)
    }

    /// How often an engine wanted a name for the conversation.
    pub fn names_asked(&self) -> usize {
        self.history.lock().unwrap().names_asked
    }
}

async fn answer(request: Request, script: Vec<Step>, history: Arc<Mutex<History>>) -> Response {
    let path = request.uri().path().to_owned();
    if path.ends_with("/models") {
        if key_of(request.headers()) != KEY {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        return as_json(
            &json!({ "object": "list", "data": [{ "id": MODEL, "object": "model", "type": "model", "display_name": "Fake model" }] }),
        );
    }
    let format = match path.rsplit('/').next() {
        Some("completions") => Format {
            protocol: Protocol::OpenAiChat,
            read: chat::read,
            write: chat::write,
        },
        Some("messages") => Format {
            protocol: Protocol::Anthropic,
            read: messages::read,
            write: messages::write,
        },
        Some("responses") => Format {
            protocol: Protocol::OpenAiResponses,
            read: responses::read,
            write: responses::write,
        },
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let key = key_of(request.headers());
    let body: Bytes = to_bytes(request.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&body).expect("engines send plain JSON");
    let Seen { tools, results } = (format.read)(&body);

    // Some engines also call the model to name the conversation. Those calls carry no tools.
    let (index, step) = if tools.is_empty() {
        history.lock().unwrap().names_asked += 1;
        (0, Step::Say("Test session"))
    } else {
        let mut history = history.lock().unwrap();
        let index = history.steps_played;
        history.steps_played += 1;
        history.new_calls.push(Call {
            protocol: format.protocol,
            tools: tools.clone(),
            key,
            results,
            body: body.to_string(),
        });
        (index, script[index.min(script.len() - 1)].clone())
    };
    let action = match step {
        // Each engine adds its own prefix to the names of Fuku's tools.
        Step::Call(tool, input) => {
            let name = tools.iter().find(|name| *name == tool).or_else(|| {
                tools
                    .iter()
                    .find(|name| name.ends_with(&format!("_{tool}")))
            });
            Action::Call(name.map_or(tool.into(), Clone::clone), input)
        }
        Step::Say(text) => Action::Say(text),
        Step::Fail(status) => {
            let error = json!({ "type": "error", "error": { "type": "api_error", "message": "the fake model refuses" } });
            return (StatusCode::from_u16(status).unwrap(), as_json(&error)).into_response();
        }
        Step::Hang => std::future::pending().await,
    };
    if body["stream"] == true {
        (
            [(CONTENT_TYPE, "text/event-stream")],
            (format.write)(&body, index, &action),
        )
            .into_response()
    } else {
        panic!("engines stream every answer")
    }
}

struct Format {
    protocol: Protocol,
    read: fn(&Value) -> Seen,
    write: fn(&Value, usize, &Action) -> String,
}

struct Seen {
    tools: Vec<String>,
    results: Vec<String>,
}

enum Action {
    Call(String, Value),
    Say(&'static str),
}

mod chat {
    use super::*;

    pub fn read(body: &Value) -> Seen {
        Seen {
            tools: list(&body["tools"])
                .map(|tool| text(&tool["function"]["name"]))
                .collect(),
            results: list(&body["messages"])
                .filter(|message| message["role"] == "tool")
                .map(|message| text(&message["content"]))
                .collect(),
        }
    }

    pub fn write(body: &Value, index: usize, action: &Action) -> String {
        let (delta, reason) = match action {
            Action::Call(name, input) => {
                let call = json!({ "index": 0, "id": format!("call_{index}"), "type": "function", "function": { "name": name, "arguments": input.to_string() } });
                (
                    json!({ "role": "assistant", "tool_calls": [call] }),
                    "tool_calls",
                )
            }
            Action::Say(text) => (json!({ "role": "assistant", "content": text }), "stop"),
        };
        let chunk = |choice: Value| json!({ "id": "c", "object": "chat.completion.chunk", "created": 1, "model": body["model"], "choices": [choice] });
        let mut last = chunk(json!({ "index": 0, "delta": {}, "finish_reason": reason }));
        last["usage"] = json!({ "prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15 });
        format!(
            "data: {}\n\ndata: {last}\n\ndata: [DONE]\n\n",
            chunk(json!({ "index": 0, "delta": delta, "finish_reason": null }))
        )
    }
}

mod messages {
    use super::*;

    pub fn read(body: &Value) -> Seen {
        let blocks = list(&body["messages"]).flat_map(|message| list(&message["content"]));
        Seen {
            tools: list(&body["tools"])
                .map(|tool| text(&tool["name"]))
                .collect(),
            results: blocks
                .filter(|block| block["type"] == "tool_result")
                .map(|block| text(&block["content"]))
                .collect(),
        }
    }

    pub fn write(body: &Value, index: usize, action: &Action) -> String {
        let (start, delta, reason) = match action {
            Action::Call(name, input) => (
                json!({ "type": "tool_use", "id": format!("toolu_{index}"), "name": name, "input": {} }),
                json!({ "type": "input_json_delta", "partial_json": input.to_string() }),
                "tool_use",
            ),
            Action::Say(text) => (
                json!({ "type": "text", "text": "" }),
                json!({ "type": "text_delta", "text": text }),
                "end_turn",
            ),
        };
        let usage = json!({ "input_tokens": 10, "output_tokens": 1 });
        let message = json!({
            "id": format!("msg_{index}"), "type": "message", "role": "assistant", "model": body["model"],
            "content": [], "stop_reason": null, "stop_sequence": null, "usage": usage,
        });
        events([
            json!({ "type": "message_start", "message": message }),
            json!({ "type": "content_block_start", "index": 0, "content_block": start }),
            json!({ "type": "content_block_delta", "index": 0, "delta": delta }),
            json!({ "type": "content_block_stop", "index": 0 }),
            json!({ "type": "message_delta", "delta": { "stop_reason": reason, "stop_sequence": null }, "usage": { "output_tokens": 5 } }),
            json!({ "type": "message_stop" }),
        ])
    }
}

mod responses {
    use super::*;

    /// Codex groups Fuku's tools in a namespace, which has to be sent back with each call.
    fn tools(body: &Value) -> Vec<(String, Option<String>)> {
        let mut tools = vec![];
        for tool in list(&body["tools"]) {
            if tool["type"] == "namespace" {
                tools.extend(
                    list(&tool["tools"])
                        .map(|inner| (text(&inner["name"]), Some(text(&tool["name"])))),
                );
            } else {
                tools.push((
                    text(if tool["name"].is_null() {
                        &tool["type"]
                    } else {
                        &tool["name"]
                    }),
                    None,
                ));
            }
        }
        tools
    }

    pub fn read(body: &Value) -> Seen {
        let results = list(&body["input"]).filter(|item| {
            item["type"]
                .as_str()
                .is_some_and(|kind| kind.ends_with("_call_output"))
        });
        Seen {
            tools: tools(body).into_iter().map(|(name, _)| name).collect(),
            results: results.map(|item| text(&item["output"])).collect(),
        }
    }

    pub fn write(body: &Value, index: usize, action: &Action) -> String {
        let item = match action {
            Action::Call(name, input) => {
                let mut item = json!({
                    "type": "function_call", "id": format!("fc_{index}"), "call_id": format!("call_{index}"),
                    "name": name, "arguments": input.to_string(), "status": "completed",
                });
                if let Some((_, Some(namespace))) =
                    tools(body).into_iter().find(|(tool, _)| tool == name)
                {
                    item["namespace"] = json!(namespace);
                }
                item
            }
            Action::Say(text) => json!({
                "type": "message", "id": format!("msg_{index}"), "role": "assistant", "status": "completed",
                "content": [{ "type": "output_text", "text": text, "annotations": [] }],
            }),
        };
        let mut response = json!({ "id": format!("r_{index}"), "object": "response", "created_at": 1, "model": body["model"], "status": "in_progress", "output": [] });
        let created = json!({ "type": "response.created", "response": response });
        let place = json!({ "item_id": item["id"], "output_index": 0 });
        let with = |fields: Value| {
            let mut event = place.clone();
            event
                .as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            event
        };
        let mut started = item.clone();
        started["status"] = json!("in_progress");
        let middle = match action {
            Action::Call(..) => {
                started["arguments"] = json!("");
                vec![
                    with(
                        json!({ "type": "response.function_call_arguments.delta", "delta": item["arguments"] }),
                    ),
                    with(
                        json!({ "type": "response.function_call_arguments.done", "arguments": item["arguments"] }),
                    ),
                ]
            }
            Action::Say(text) => {
                started["content"] = json!([]);
                let empty = json!({ "type": "output_text", "text": "", "annotations": [] });
                vec![
                    with(
                        json!({ "type": "response.content_part.added", "content_index": 0, "part": empty }),
                    ),
                    with(
                        json!({ "type": "response.output_text.delta", "content_index": 0, "delta": text }),
                    ),
                    with(
                        json!({ "type": "response.output_text.done", "content_index": 0, "text": text }),
                    ),
                    with(
                        json!({ "type": "response.content_part.done", "content_index": 0, "part": item["content"][0] }),
                    ),
                ]
            }
        };
        response["status"] = json!("completed");
        response["output"] = json!([item]);
        response["usage"] = json!({
            "input_tokens": 10, "output_tokens": 5, "total_tokens": 15,
            "input_tokens_details": { "cached_tokens": 0 }, "output_tokens_details": { "reasoning_tokens": 0 },
        });
        let added =
            json!({ "type": "response.output_item.added", "output_index": 0, "item": started });
        let done = json!({ "type": "response.output_item.done", "output_index": 0, "item": item });
        events([created, added].into_iter().chain(middle).chain([
            done,
            json!({ "type": "response.completed", "response": response }),
        ]))
    }
}

fn events(events: impl IntoIterator<Item = Value>) -> String {
    events
        .into_iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect()
}

fn key_of(headers: &HeaderMap) -> String {
    let read = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    read("authorization")
        .map(|value| value.trim_start_matches("Bearer "))
        .or_else(|| read("x-api-key"))
        .unwrap_or_default()
        .into()
}

fn as_json(value: &Value) -> Response {
    ([(CONTENT_TYPE, "application/json")], value.to_string()).into_response()
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .map(|part| part["text"].as_str().unwrap_or_default())
            .collect(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}
