use std::{path::absolute, time::Duration};

use serde_json::{Value, json};
use tokio::time::timeout;

use crate::{
    Engine, EngineError, Options, PROVIDER_KEY, Protocol, Provider, Result, Said, Usage,
    process::Process,
    tools::{SERVER, ToolServer},
};

const ENGINE: Engine = Engine::OpenCode;
const PROVIDER: &str = "fuku-custom";
const DELETE_TIMEOUT: Duration = Duration::from_secs(5);
const START_TIMEOUT: Duration = Duration::from_secs(60);

/// OpenCode as an ACP agent: JSON-RPC over the process's input and output.
pub(crate) struct OpenCode {
    process: Process,
    session: String,
    last_id: u64,
    /// What the agent has said since its last tool call.
    answer: String,
    pub usage: Usage,
}

impl OpenCode {
    pub async fn start(options: &Options, tools: &ToolServer) -> Result<Self> {
        let mut command = options.isolated_command();
        command.arg("acp");
        command.env(
            "OPENCODE_CONFIG_CONTENT",
            config(options.provider.as_ref(), tools).to_string(),
        );
        // Ignore settings in folders above the work folder, and those of Claude Code.
        command
            .env("OPENCODE_CONFIG_PROJECT_DISABLE", "1")
            .env("OPENCODE_DISABLE_CLAUDE_CODE", "1");
        // Never fall back to free models, whose providers may keep what they are sent.
        command.env("OPENCODE_DISABLE_FREE_MODELS", "1");
        if let Some(provider) = &options.provider {
            // There is no account to remember, so conversations need not touch the disk either.
            command.env("OPENCODE_DB", ":memory:");
            command
                .env(PROVIDER_KEY, &provider.api_key)
                .env("OPENCODE_DISABLE_MODELS_FETCH", "1");
        }

        let mut opencode = Self {
            process: Process::start(ENGINE, command)?,
            session: String::new(),
            last_id: 0,
            answer: String::new(),
            usage: Usage::default(),
        };
        let work_dir = absolute(&options.work_dir).map_err(|error| options.failed(error))?;
        let authorization =
            json!({ "name": "Authorization", "value": format!("Bearer {}", tools.token) });
        let server =
            json!({ "type": "http", "name": SERVER, "url": tools.url, "headers": [authorization] });
        let connect = async {
            let client = json!({ "name": "fuku", "version": env!("CARGO_PKG_VERSION") });
            opencode
                .request(
                    "initialize",
                    json!({ "protocolVersion": 1, "clientInfo": client, "clientCapabilities": {} }),
                )
                .await?;
            if options.provider.is_none() {
                opencode.forget_conversations().await;
            }
            opencode
                .request(
                    "session/new",
                    json!({ "cwd": work_dir.to_string_lossy(), "mcpServers": [server] }),
                )
                .await
        };
        let session = timeout(START_TIMEOUT, connect)
            .await
            .map_err(|_| options.failed("quá thời gian chờ khởi động"))??;
        // Should a later version read the configuration differently, documents must still not go to anyone else.
        if options.provider.is_some()
            && !choices(&session, "model").all(|model| model.starts_with(&format!("{PROVIDER}/")))
        {
            return Err(options.failed("có model ngoài máy chủ đã chọn"));
        }
        opencode.session = session["sessionId"].as_str().unwrap_or_default().into();
        if let Some(effort) = options.effort.map(|effort| effort.name())
            && choices(&session, "effort").any(|choice| choice == effort)
        {
            let setting =
                json!({ "sessionId": opencode.session, "configId": "effort", "value": effort });
            opencode
                .request("session/set_config_option", setting)
                .await?;
        }
        Ok(opencode)
    }

    pub async fn ask(&mut self, text: &str, said: &mut Said<'_>) -> Result<String> {
        self.answer.clear();
        self.usage = Usage::default();
        let prompt =
            json!({ "sessionId": self.session, "prompt": [{ "type": "text", "text": text }] });
        let result = self
            .request_and_listen("session/prompt", prompt, said)
            .await?;
        let count = |name| result["usage"][name].as_u64().unwrap_or_default();
        self.usage.input =
            count("inputTokens") + count("cachedReadTokens") + count("cachedWriteTokens");
        self.usage.output = count("outputTokens") + count("thoughtTokens");
        match result["stopReason"].as_str() {
            Some("end_turn") => Ok(std::mem::take(&mut self.answer)),
            reason => Err(EngineError::Failed {
                engine: ENGINE,
                detail: format!("dừng giữa chừng ({})", reason.unwrap_or("?")),
            }),
        }
    }

    pub async fn close(mut self) {
        if !self.session.is_empty() {
            let session = json!({ "sessionId": self.session });
            let _ = timeout(DELETE_TIMEOUT, self.request("session/delete", session)).await;
        }
        self.process.close().await;
    }

    /// Conversations contain the user's documents. Those that were interrupted are still there.
    async fn forget_conversations(&mut self) {
        let Ok(list) = self.request("session/list", json!({})).await else {
            return;
        };
        for session in list["sessions"].as_array().into_iter().flatten() {
            let session = json!({ "sessionId": session["sessionId"] });
            let _ = self.request("session/delete", session).await;
        }
    }

    async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.request_and_listen(method, params, &mut |_| {}).await
    }

    async fn request_and_listen(
        &mut self,
        method: &str,
        params: Value,
        said: &mut Said<'_>,
    ) -> Result<Value> {
        self.last_id += 1;
        self.send(
            json!({ "jsonrpc": "2.0", "id": self.last_id, "method": method, "params": params }),
        )
        .await;
        loop {
            let mut message = self.process.next().await?;
            match message["method"].as_str() {
                None if message["id"] == self.last_id => {
                    let error = &message["error"];
                    return if error.is_null() {
                        Ok(message["result"].take())
                    } else {
                        Err(EngineError::explain(ENGINE, &describe(error)))
                    };
                }
                None => {}
                Some("session/update") => self.listen(&message["params"]["update"], said),
                Some(method) if !message["id"].is_null() => {
                    // Fuku's tools need no approval, so a request for permission is for something out of bounds.
                    let reply = match method {
                        "session/request_permission" => {
                            json!({ "jsonrpc": "2.0", "id": message["id"], "result": { "outcome": refusal(&message["params"]) } })
                        }
                        _ => {
                            json!({ "jsonrpc": "2.0", "id": message["id"], "error": { "code": -32601, "message": "Method not found" } })
                        }
                    };
                    self.send(reply).await;
                }
                Some(_) => {}
            }
        }
    }

    async fn send(&mut self, message: Value) {
        self.process.send(&message.to_string()).await;
    }

    fn listen(&mut self, update: &Value, said: &mut Said<'_>) {
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                self.process.answered();
                let text = update["content"]["text"].as_str().unwrap_or_default();
                self.answer += text;
                said(text);
            }
            Some("tool_call") => {
                self.process.answered();
                self.answer.clear();
            }
            Some("session_info_update") => {
                let error = &update["_meta"]["opencode/retry"]["error"];
                if !error.is_null() {
                    let status = error["status"].as_u64().and_then(EngineError::from_status);
                    self.process.retrying(status.unwrap_or_else(|| {
                        EngineError::explain(ENGINE, error["message"].as_str().unwrap_or_default())
                    }));
                }
            }
            _ => {}
        }
    }
}

fn config(provider: Option<&Provider>, tools: &ToolServer) -> Value {
    // The last matching rule wins: deny everything, then allow Fuku's tools.
    let mut permissions = vec![json!({ "action": "*", "resource": "*", "effect": "deny" })];
    permissions.extend(tools.names.iter().map(
        |name| json!({ "action": format!("{SERVER}_{name}"), "resource": "*", "effect": "allow" }),
    ));
    let mut config = json!({ "update": "disable", "snapshots": false, "permissions": permissions });
    if let Some(provider) = provider {
        let package = match provider.protocol {
            Protocol::OpenAiChat => "@opencode/ai/providers/openai-compatible",
            Protocol::OpenAiResponses => "@opencode/ai/providers/openai-compatible/responses",
            Protocol::Anthropic => "@opencode/ai/providers/anthropic-compatible",
        };
        config["model"] = json!(format!("{PROVIDER}/{}", provider.model));
        config["providers"][PROVIDER] = json!({
            "name": "Custom provider",
            "package": package,
            "settings": { "baseURL": provider.base_url(), "apiKey": format!("{{env:{PROVIDER_KEY}}}") },
            "models": { &provider.model: { "name": provider.model } },
        });
        // Documents may only be sent to the server the user chose.
        config["policies"] = json!([
            { "action": "provider.use", "resource": "*", "effect": "deny" },
            { "action": "provider.use", "resource": PROVIDER, "effect": "allow" },
        ]);
    }
    config
}

/// What a new session offers for one of its settings.
fn choices<'a>(session: &'a Value, wanted: &'a str) -> impl Iterator<Item = &'a str> {
    let settings = session["configOptions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |setting| setting["id"] == wanted);
    settings
        .flat_map(|setting| setting["options"].as_array().into_iter().flatten())
        .filter_map(|option| option["value"].as_str())
}

fn refusal(params: &Value) -> Value {
    let options = params["options"].as_array().map_or(&[][..], Vec::as_slice);
    let find = |kind: &str| options.iter().find(|option| option["kind"] == kind);
    match find("reject_once").or_else(|| find("reject_always")) {
        Some(option) => json!({ "outcome": "selected", "optionId": option["optionId"] }),
        None => json!({ "outcome": "cancelled" }),
    }
}

/// Engines put the useful part of an error in its data.
fn describe(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or_default();
    match &error["data"] {
        Value::Null => message.into(),
        data => format!("{message}: {data}"),
    }
}
