use serde_json::json;

use crate::{
    Engine, EngineError, Options, Result, Said, TOOL_TOKEN, Usage,
    process::Process,
    tools::{SERVER, ToolServer},
    usage::limits,
};

const ENGINE: Engine = Engine::Claude;

/// Claude Code in its scripting mode: one process that reads requests and writes events.
pub(crate) struct Claude {
    process: Process,
    pub usage: Usage,
}

impl Claude {
    pub fn start(options: &Options, tools: &ToolServer) -> Result<Self> {
        // The account signed in to Claude Code lives in the user's home folder.
        let mut command = if options.provider.is_some() {
            options.isolated_command()
        } else {
            options.command()
        };
        command.args([
            "--print",
            "--verbose",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--include-partial-messages",
            "--no-session-persistence",
        ]);
        // No built-in tools and nothing from the user's own setup: settings, hooks, skills, tool servers.
        command.args([
            "--tools",
            "",
            "--setting-sources",
            "",
            "--strict-mcp-config",
            "--disable-slash-commands",
        ]);
        // Fuku's tools need no approval. Everything else is denied without asking.
        command.args([
            "--permission-mode",
            "dontAsk",
            "--permission-prompts",
            "none",
        ]);
        let allowed: Vec<_> = tools
            .names
            .iter()
            .map(|name| format!("mcp__{SERVER}__{name}"))
            .collect();
        command.arg("--allowed-tools").arg(allowed.join(","));
        let server = json!({ "type": "http", "url": tools.url, "headers": { "Authorization": format!("Bearer ${{{TOOL_TOKEN}}}") } });
        command
            .arg("--mcp-config")
            .arg(json!({ "mcpServers": { SERVER: server } }).to_string());
        command.env(TOOL_TOKEN, &tools.token);

        if let Some(model) = &options.model {
            command.args(["--model", model]);
        }
        if let Some(effort) = options.effort {
            command.args(["--effort", effort.name()]);
        }
        if let Some(provider) = &options.provider {
            command
                .env("CLAUDE_CONFIG_DIR", options.state_dir.join(".claude"))
                // Claude Code adds /v1/messages itself.
                .env(
                    "ANTHROPIC_BASE_URL",
                    provider.base_url().trim_end_matches("/v1"),
                )
                .env("ANTHROPIC_API_KEY", &provider.api_key)
                .env("ANTHROPIC_MODEL", &provider.model)
                .env("ANTHROPIC_DEFAULT_HAIKU_MODEL", &provider.model)
                .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
        }
        Ok(Self {
            process: Process::start(ENGINE, command)?,
            usage: Usage::default(),
        })
    }

    pub async fn ask(&mut self, text: &str, said: &mut Said<'_>) -> Result<String> {
        self.usage = Usage::default();
        let message = json!({ "type": "user", "message": { "role": "user", "content": text } });
        self.process.send(&message.to_string()).await;
        loop {
            let event = self.process.next().await?;
            match (event["type"].as_str(), event["subtype"].as_str()) {
                (Some("system"), Some("api_retry")) => {
                    let error = match event["error_status"].as_u64() {
                        Some(status) => {
                            EngineError::from_status(status).unwrap_or(EngineError::Unavailable)
                        }
                        None => EngineError::Unreachable,
                    };
                    self.process.retrying(error);
                }
                (Some("stream_event"), _) => {
                    if let Some(text) = event["event"]["delta"]["text"].as_str() {
                        self.process.answered();
                        said(text);
                    }
                }
                (Some("assistant"), _) => self.process.answered(),
                (Some("rate_limit_event"), _) => {
                    self.usage.limits = limits(&event["rate_limit_info"]);
                }
                (Some("result"), _) => {
                    let count = |name| event["usage"][name].as_u64().unwrap_or_default();
                    self.usage.input = count("input_tokens")
                        + count("cache_creation_input_tokens")
                        + count("cache_read_input_tokens");
                    self.usage.output = count("output_tokens");
                    let text = event["result"].as_str().unwrap_or_default();
                    return if event["is_error"] == true {
                        Err(EngineError::explain(ENGINE, text))
                    } else {
                        Ok(text.into())
                    };
                }
                _ => {}
            }
        }
    }

    pub async fn close(self) {
        self.process.close().await;
    }
}
