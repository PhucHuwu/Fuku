use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use rand::RngExt;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::process::Command;

use crate::{
    Effort, Engine, EngineError, Provider, Result, Tool, Usage, claude::Claude, codex::Codex,
    environment::base_environment, opencode::OpenCode, tools::ToolServer,
};

/// What there is to tell while the agent answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News<'a> {
    /// The next words.
    Text(&'a str),
    /// What the answer has taken until now, each time the model stops to use a tool and at the end.
    Usage(&'a Usage),
}

pub(crate) type Said<'a> = dyn FnMut(News) + Send + 'a;

/// How to start an engine.
#[derive(Clone, Debug)]
pub struct Options {
    pub engine: Engine,
    /// The engine's program file.
    pub program: PathBuf,
    /// Where the agent works. Always a folder owned by Fuku, never the user's documents.
    pub work_dir: PathBuf,
    /// Where Fuku keeps the engine's own files, separate from the user's personal ones.
    pub state_dir: PathBuf,
    /// Model of the signed in account, such as `opus`. When missing, the engine chooses.
    pub model: Option<String>,
    /// When missing, the engine chooses.
    pub effort: Option<Effort>,
    /// When missing, the account signed in to the engine is used.
    pub provider: Option<Provider>,
    /// Use the models that OpenCode gives away without an account, whose providers may keep what they are sent.
    pub free: bool,
}

impl Options {
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .env_clear()
            .envs(base_environment(std::env::vars_os()))
            .current_dir(&self.work_dir);
        command
    }

    /// Like `command`, for an engine that does not need the user's home folder, where personal settings live.
    pub(crate) fn isolated_command(&self) -> Command {
        let mut command = self.command();
        command
            .env("HOME", &self.state_dir)
            .env("USERPROFILE", &self.state_dir);
        command
    }

    /// The engine's own sign-in, to be run in a terminal. None for Claude Code: Fuku uses the account that the user
    /// signed in to there, and never handles that sign-in itself.
    pub fn sign_in(&self) -> Result<Option<std::process::Command>> {
        for folder in [&self.work_dir, &self.state_dir.join(".codex")] {
            fs::create_dir_all(folder).map_err(|error| self.failed(error))?;
        }
        let mut command = self.isolated_command();
        match self.engine {
            Engine::Claude => return Ok(None),
            Engine::Codex => command
                .env("CODEX_HOME", self.state_dir.join(".codex"))
                .arg("login"),
            Engine::OpenCode => command.args(["auth", "login"]),
        };
        Ok(Some(command.into_std()))
    }

    /// With a server of the user's own there is nothing to sign in to. The problem is the key.
    fn clarify(&self, error: EngineError) -> EngineError {
        if self.provider.is_some() && matches!(error, EngineError::NotSignedIn(_)) {
            EngineError::Rejected
        } else if self.free && error == EngineError::LimitReached {
            // The gateway calls it a limit, but it turns away every program except OpenCode itself.
            // See https://opencode.ai/docs/zen: "Free-tier chat models require OpenCode".
            EngineError::FreeRefused
        } else {
            error
        }
    }

    pub(crate) fn failed(&self, error: impl ToString) -> EngineError {
        EngineError::Failed {
            engine: self.engine,
            detail: error.to_string(),
        }
    }
}

/// A conversation with an agent that can only act through the given tools. Dropping it stops the engine.
pub struct Session {
    driver: Driver,
    tools: ToolServer,
    options: Options,
}

enum Driver {
    OpenCode(OpenCode),
    Claude(Claude),
    Codex(Codex),
}

impl Session {
    pub async fn open(options: Options, tools: Vec<Tool>) -> Result<Self> {
        if let Some(provider) = &options.provider {
            provider.check(options.engine)?;
        }
        for folder in [&options.work_dir, &options.state_dir] {
            fs::create_dir_all(folder).map_err(|error| options.failed(error))?;
        }
        let tools = ToolServer::start(tools)
            .await
            .map_err(|error| options.failed(error))?;
        let driver = match options.engine {
            Engine::OpenCode => Driver::OpenCode(
                OpenCode::start(&options, &tools)
                    .await
                    .map_err(|error| options.clarify(error))?,
            ),
            Engine::Claude => Driver::Claude(Claude::start(&options, &tools)?),
            Engine::Codex => Driver::Codex(Codex::new(&options)?),
        };
        Ok(Self {
            driver,
            tools,
            options,
        })
    }

    /// Sends a request and waits for the agent to finish. Returns its closing message.
    /// To cancel, drop the session. After an error, start a new one.
    pub async fn ask(&mut self, text: &str) -> Result<String> {
        self.chat(text, |_| {}).await
    }

    /// Like `ask`, and tells what happens while the agent answers.
    pub async fn chat(&mut self, text: &str, mut said: impl FnMut(News) + Send) -> Result<String> {
        let said = &mut said;
        let answer = match &mut self.driver {
            Driver::OpenCode(engine) => engine.ask(text, said).await,
            Driver::Claude(engine) => engine.ask(text, said).await,
            Driver::Codex(engine) => engine.ask(text, &self.options, &self.tools, said).await,
        }
        .map_err(|error| self.options.clarify(error))?;
        // Without its tools the agent can only claim to have done the work.
        if !self.tools.offered() {
            return Err(self
                .options
                .failed("không kết nối được với công cụ của Fuku"));
        }
        Ok(answer)
    }

    /// What the last answer took. Nothing after an answer that failed.
    pub fn usage(&self) -> &Usage {
        match &self.driver {
            Driver::OpenCode(engine) => &engine.usage,
            Driver::Claude(engine) => &engine.usage,
            Driver::Codex(engine) => &engine.usage,
        }
    }

    pub async fn close(self) {
        match self.driver {
            Driver::OpenCode(engine) => engine.close().await,
            Driver::Claude(engine) => engine.close().await,
            Driver::Codex(_) => {}
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct Code {
    code: String,
}

/// Makes sure that the account works and that the model can use tools. Costs one very small request.
pub async fn check_connection(options: Options) -> Result<()> {
    let code = rand::rng().random_range(1000..10_000).to_string();
    let request = format!("Call the tool check with the code \"{code}\", then answer: OK.");
    let received = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&received);
    let check = Tool::new("check", "Check the connection", move |input: Code| {
        if input.code.trim() != code {
            return Err("This is not the code.".into());
        }
        seen.store(true, Ordering::Relaxed);
        Ok("This is the code.".into())
    });
    let mut session = Session::open(options, vec![check]).await?;
    session.ask(&request).await?;
    session.close().await;
    if received.load(Ordering::Relaxed) {
        Ok(())
    } else {
        Err(EngineError::NoTools)
    }
}
