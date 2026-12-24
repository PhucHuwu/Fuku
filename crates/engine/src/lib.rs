//! Runs AI agents through the command line programs that users already know, locked down so that an
//! agent can only act through the tools Fuku gives it.

mod claude;
mod claude_program;
mod codex;
mod engine;
mod environment;
mod error;
mod locate;
mod models;
mod opencode;
mod process;
mod session;
mod sign_in;
mod tools;
mod usage;

pub use claude_program::{ClaudeState, claude_state, install_claude, open_claude};
pub use engine::{Engine, ModelLimits, Protocol, Provider};
pub use error::{EngineError, Result};
pub use locate::find_engine;
pub use models::{LocalServer, Model, list_models, local_servers};
pub(crate) use session::Said;
pub use session::{News, Options, Session, check_connection};
pub use sign_in::{ChatGpt, free_models};
pub use tools::{Answer, Picture, Tool};
pub use usage::{Context, Effort, Limit, Period, Usage};

// Secrets only travel through the environment and are never written to a file.
const PROVIDER_KEY: &str = "FUKU_PROVIDER_KEY";
const TOOL_TOKEN: &str = "FUKU_TOOL_TOKEN";
