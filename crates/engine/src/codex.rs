use std::{fs, path::PathBuf};

use serde_json::{Value, json};

use crate::{
    Engine, EngineError, News, Options, PROVIDER_KEY, Result, Said, TOOL_TOKEN, Usage,
    process::Process,
    tools::{SERVER, ToolServer},
};

/// Seconds. Longer than a service may take to answer.
const TOOL_TIMEOUT: u32 = 150;
const ENGINE: Engine = Engine::Codex;
const PROVIDER: &str = "fuku-custom";
/// Side tools that could act outside Fuku. The read-only sandbox is the second line of defence.
const DISABLED_FEATURES: [&str; 8] = [
    "shell_tool",
    // Would write all environment variables, and with them the user's key, to a file.
    "shell_snapshot",
    "unified_exec",
    "multi_agent",
    "goals",
    "apps",
    "image_generation",
    "view_image",
];

/// Codex in its scripting mode: one process for each request, which continues the same conversation.
pub(crate) struct Codex {
    home: PathBuf,
    conversation: Option<String>,
    pub usage: Usage,
}

impl Codex {
    pub fn new(options: &Options) -> Result<Self> {
        // Codex gets a home of its own, so nothing from the user's own setup applies. The user signs in there once.
        let home = options.state_dir.join(".codex");
        fs::create_dir_all(&home).map_err(|error| options.failed(error))?;
        // Earlier versions of Fuku may have left some, see `DISABLED_FEATURES`.
        let _ = fs::remove_dir_all(home.join("shell_snapshots"));
        Ok(Self {
            home,
            conversation: None,
            usage: Usage::default(),
        })
    }

    pub async fn ask(
        &mut self,
        text: &str,
        options: &Options,
        tools: &ToolServer,
        said: &mut Said<'_>,
    ) -> Result<String> {
        self.usage = Usage::default();
        let mut command = options.isolated_command();
        command
            .env("CODEX_HOME", &self.home)
            .env(TOOL_TOKEN, &tools.token);
        command.args([
            "exec",
            "--json",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
        ]);
        let server = format!("mcp_servers.{SERVER}");
        let mut settings = vec![
            ("web_search".into(), json!("disabled")),
            ("approval_policy".into(), json!("never")),
            (format!("{server}.url"), json!(tools.url)),
            (format!("{server}.bearer_token_env_var"), json!(TOOL_TOKEN)),
            (format!("{server}.enabled_tools"), json!(tools.names)),
            (
                format!("{server}.default_tools_approval_mode"),
                json!("approve"),
            ),
            (format!("{server}.required"), json!(true)),
            // Other services take longer than files.
            (format!("{server}.tool_timeout_sec"), json!(TOOL_TIMEOUT)),
        ];
        settings
            .extend(DISABLED_FEATURES.map(|feature| (format!("features.{feature}"), json!(false))));
        if let Some(effort) = options.effort {
            settings.push(("model_reasoning_effort".into(), json!(effort.name())));
        }
        if let Some(provider) = &options.provider {
            command.env(PROVIDER_KEY, &provider.api_key);
            // Someone who chose their own server does not expect Codex to report to OpenAI.
            settings.push(("analytics.enabled".into(), json!(false)));
            let custom = format!("model_providers.{PROVIDER}");
            settings.extend([
                ("model".into(), json!(provider.model)),
                ("model_provider".into(), json!(PROVIDER)),
                (format!("{custom}.name"), json!("Custom provider")),
                (format!("{custom}.base_url"), json!(provider.base_url())),
                (format!("{custom}.env_key"), json!(PROVIDER_KEY)),
                (format!("{custom}.wire_api"), json!("responses")),
            ]);
        }
        for (key, value) in settings {
            // Values are TOML, which writes these strings, booleans and lists the same way as JSON.
            command.arg("--config").arg(format!("{key}={value}"));
        }
        if let Some(conversation) = &self.conversation {
            command.args(["resume", conversation]);
        }
        command.arg("-");

        let mut process = Process::start(ENGINE, command)?;
        process.send(text).await;
        process.end_input();
        let mut answer = String::new();
        loop {
            let event = process.next().await?;
            match event["type"].as_str() {
                Some("error") => {
                    process.retrying(EngineError::explain(ENGINE, &text_of(&event["message"])))
                }
                Some("thread.started") => {
                    self.conversation = event["thread_id"].as_str().map(Into::into)
                }
                Some("item.started" | "item.completed") if event["item"]["type"] != "error" => {
                    process.answered();
                    if event["item"]["type"] == "agent_message" {
                        answer = text_of(&event["item"]["text"]);
                        if event["type"] == "item.completed" {
                            said(News::Text(&answer));
                        }
                    }
                }
                Some("turn.failed") => {
                    return Err(EngineError::explain(
                        ENGINE,
                        &text_of(&event["error"]["message"]),
                    ));
                }
                Some("turn.completed") => {
                    let count = |name| event["usage"][name].as_u64().unwrap_or_default();
                    self.usage.input = count("input_tokens");
                    self.usage.cached = count("cached_input_tokens");
                    self.usage.output = count("output_tokens");
                    break;
                }
                _ => {}
            }
        }
        // The next request can only continue the conversation once this process has saved it.
        process.close().await;
        Ok(answer)
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}
