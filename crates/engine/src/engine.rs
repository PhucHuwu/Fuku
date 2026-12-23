use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Effort, EngineError, Result};

/// A command line program that runs the AI agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Engine {
    OpenCode,
    Claude,
    Codex,
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OpenCode => "OpenCode",
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        })
    }
}

impl Engine {
    /// API formats this engine can use with a server chosen by the user.
    pub fn protocols(self) -> &'static [Protocol] {
        match self {
            Self::OpenCode => &[
                Protocol::OpenAiChat,
                Protocol::OpenAiResponses,
                Protocol::Anthropic,
            ],
            Self::Claude => &[Protocol::Anthropic],
            Self::Codex => &[Protocol::OpenAiResponses],
        }
    }
}

/// API format spoken by a model server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Protocol {
    OpenAiChat,
    OpenAiResponses,
    Anthropic,
}

impl Protocol {
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenAiChat => "OpenAI Chat Completions",
            Self::OpenAiResponses => "OpenAI Responses",
            Self::Anthropic => "Anthropic Messages",
        }
    }
}

/// A model server configured by the user, used instead of the account signed in to the engine.
#[derive(Clone)]
pub struct Provider {
    pub protocol: Protocol,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    /// What the server has told about the model. Without it, the engine has to guess.
    pub limits: ModelLimits,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelLimits {
    /// How many tokens the model can have in mind.
    pub context: Option<u64>,
    /// How many tokens one answer can have.
    pub output: Option<u64>,
    /// How hard the model can think. Empty when it cannot be told to.
    pub efforts: Option<Vec<Effort>>,
}

impl fmt::Debug for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The key must never end up in a log.
        f.debug_struct("Provider")
            .field("protocol", &self.protocol)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl Provider {
    pub(crate) fn check(&self, engine: Engine) -> Result<()> {
        if engine.protocols().contains(&self.protocol) {
            return Ok(());
        }
        let usable = engine
            .protocols()
            .iter()
            .map(|protocol| protocol.name())
            .collect::<Vec<_>>()
            .join(" hoặc ");
        Err(EngineError::WrongProtocol {
            engine,
            protocol: self.protocol.name(),
            usable,
        })
    }

    pub(crate) fn base_url(&self) -> &str {
        self.base_url.trim_end_matches('/')
    }
}
