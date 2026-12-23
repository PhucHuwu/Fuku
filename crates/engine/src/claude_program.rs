//! Getting Claude Code onto the machine. Fuku runs the official installer and opens Claude Code in a window of its
//! own. Signing in happens there, in Anthropic's own program, and Fuku only asks whether it is done.

use std::{io, path::Path, time::Duration};

use serde::Serialize;
use tokio::{process::Command, time::timeout};

use crate::{
    Engine, EngineError, Options, Result, environment::base_environment, process::Process,
};

const ASK_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClaudeState {
    Missing,
    SignedOut,
    Ready,
}

/// Asks Claude Code whether someone has signed in there.
pub async fn claude_state(options: &Options) -> ClaudeState {
    let ask = async {
        std::fs::create_dir_all(&options.work_dir).ok()?;
        let mut command = options.command();
        command.args(["auth", "status", "--json"]);
        let process = Process::start(Engine::Claude, command).ok()?;
        let text = process.read_all().await;
        let status: serde_json::Value = serde_json::from_str(&text).ok()?;
        status["loggedIn"].as_bool()
    };
    match timeout(ASK_TIMEOUT, ask).await {
        Ok(Some(false)) => ClaudeState::SignedOut,
        // An older version cannot tell. Trying it out will.
        _ => ClaudeState::Ready,
    }
}

/// Runs Anthropic's installer, which needs no administrator. Dropping it stops the installer. Tests give another home
/// folder than the user's.
pub async fn install_claude(home: Option<&Path>) -> Result<()> {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("powershell.exe");
        command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"]);
        command.arg("irm https://claude.ai/install.ps1 | iex");
        command
    } else {
        let mut command = Command::new("bash");
        command.args(["-o", "pipefail", "-c"]);
        command.arg("curl -fsSL https://claude.ai/install.sh | bash");
        command
    };
    command
        .env_clear()
        .envs(base_environment(std::env::vars_os()))
        // Set by PowerShell 7 when Fuku was started from there. The one that comes with Windows then misses commands.
        .env_remove("PSModulePath");
    if let Some(home) = home {
        command.env("HOME", home).env("USERPROFILE", home);
    }
    let engine = Engine::Claude;
    let done = Process::start(engine, command)?.finish().await;
    done.map_err(|detail| EngineError::NotInstallable { engine, detail })
}

/// Opens Claude Code in a window of its own, where it asks the user to sign in.
pub fn open_claude(options: &Options) -> Result<()> {
    let failed = |error: io::Error| options.failed(error);
    std::fs::create_dir_all(&options.work_dir).map_err(failed)?;
    let mut command = in_window(options);
    command
        .env_clear()
        .envs(base_environment(std::env::vars_os()))
        .current_dir(&options.work_dir);
    match command.spawn() {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(EngineError::NotInstalled(Engine::Claude))
        }
        Err(error) => Err(failed(error)),
    }
}

#[cfg(windows)]
fn in_window(options: &Options) -> std::process::Command {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    let mut command = std::process::Command::new(&options.program);
    command.creation_flags(CREATE_NEW_CONSOLE);
    command
}

#[cfg(not(windows))]
fn in_window(options: &Options) -> std::process::Command {
    let (program, before) = if cfg!(target_os = "macos") {
        ("open", ["-a", "Terminal"].as_slice())
    } else {
        ("x-terminal-emulator", ["-e"].as_slice())
    };
    let mut command = std::process::Command::new(program);
    command.args(before).arg(&options.program);
    command
}
