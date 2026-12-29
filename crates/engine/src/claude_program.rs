//! Getting Claude Code onto the machine. Fuku runs the official installer and opens Claude Code in a window of its
//! own. Signing in happens there, in Anthropic's own program, and Fuku only asks whether it is done.

use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::Serialize;
use tokio::{
    process::Command,
    time::{sleep, timeout},
};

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

/// How long to wait before trying again when another program holds the installer's file. A scan by an antivirus program
/// takes seconds, an installation started elsewhere up to a few minutes.
const RETRIES: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

/// Runs Anthropic's installer, which needs no administrator. Dropping it stops the installer. Tests give another home
/// folder than the user's.
pub async fn install_claude(home: Option<&Path>) -> Result<()> {
    let own = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let downloads = home.map(Path::to_owned).or(own);
    let downloads = downloads.map(|home| home.join(".claude").join("downloads"));
    let mut waits = RETRIES.iter();
    loop {
        if cfg!(windows)
            && let Some(folder) = &downloads
        {
            remove_leftovers(folder);
        }
        let Err(detail) = run_installer(home).await? else {
            return Ok(());
        };
        let engine = Engine::Claude;
        if !is_held(&detail) {
            return Err(EngineError::NotInstallable { engine, detail });
        }
        let Some(wait) = waits.next() else {
            return Err(EngineError::InstallerHeld { engine, detail });
        };
        sleep(*wait).await;
    }
}

/// The inner result is what the installer says.
async fn run_installer(home: Option<&Path>) -> Result<Result<(), String>> {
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
    Ok(Process::start(Engine::Claude, command)?.finish().await)
}

/// Whether another program holds the file the installer downloads to. Windows says so in the language of the user, but
/// always names the file. Without the network, the message has no file.
fn is_held(detail: &str) -> bool {
    // PowerShell breaks long lines wherever it likes.
    let detail: String = detail.split_whitespace().collect();
    detail.contains("Failedtodownloadbinary") && detail.contains(r".claude\downloads\claude-")
}

/// Removes what an interrupted installation has left. A file that is in use stays.
fn remove_leftovers(folder: &Path) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("claude-") && name.ends_with(".exe") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Opens Claude Code in a window of its own, where it asks the user to sign in.
pub fn open_claude(options: &Options) -> Result<()> {
    let failed = |error: io::Error| options.failed(error);
    std::fs::create_dir_all(&options.work_dir).map_err(failed)?;
    let mut command = in_window(options).map_err(failed)?;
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
fn in_window(options: &Options) -> io::Result<std::process::Command> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    let mut command = std::process::Command::new(&options.program);
    command.creation_flags(CREATE_NEW_CONSOLE);
    Ok(command)
}

/// The terminal of macOS starts in the home folder and takes no arguments for a program, so it gets a script to run.
#[cfg(target_os = "macos")]
fn in_window(options: &Options) -> io::Result<std::process::Command> {
    use std::os::unix::fs::PermissionsExt as _;
    let script = options.work_dir.join("claude.command");
    std::fs::write(&script, start_script(&options.work_dir, &options.program))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700))?;
    let mut command = std::process::Command::new("open");
    command.args(["-a", "Terminal"]).arg(script);
    Ok(command)
}

#[cfg(any(target_os = "macos", all(test, unix)))]
fn start_script(folder: &Path, program: &Path) -> String {
    let quoted = |path: &Path| format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"));
    let (folder, program) = (quoted(folder), quoted(program));
    format!("#!/bin/sh\ncd {folder} && exec {program}\n")
}

#[cfg(not(any(windows, target_os = "macos")))]
fn in_window(options: &Options) -> io::Result<std::process::Command> {
    let mut command = std::process::Command::new("x-terminal-emulator");
    command.arg("-e").arg(&options.program);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_script_starts_programs_with_any_name() {
        let folder = tempfile::tempdir().unwrap();
        let odd = folder.path().join("Lan's $(folder)");
        std::fs::create_dir(&odd).unwrap();
        let script = start_script(&odd, Path::new("/bin/pwd"));
        let shell = std::process::Command::new("sh")
            .args(["-c", &script])
            .output();
        let output = String::from_utf8(shell.unwrap().stdout).unwrap();
        assert!(output.trim_end().ends_with("/Lan's $(folder)"), "{output}");
    }

    #[test]
    fn a_held_installer_is_no_problem_of_the_network() {
        assert!(is_held(
            "irm https://claude.ai/install.ps1 | iex : Failed to download binary: The process cannot access the file \n\
             'C:\\Users\\pc\\.claude\\downloads\\claude-2.1.358-win32-x64.exe' because it is being used by another process."
        ));
        assert!(is_held(
            "Failed to download binary: Tiến trình không truy cập được 'C:\\Users\\pc\\.claude\\downlo\nads\\claude-2.1.358-win32-x64.exe'"
        ));
        assert!(!is_held(
            "Failed to download binary: Unable to connect to the remote server"
        ));
    }

    #[test]
    fn only_leftovers_of_the_installer_are_removed() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| folder.path().join(name);
        for name in ["claude-2.1.358-win32-x64.exe", "notes.txt", "other.exe"] {
            std::fs::write(file(name), "x").unwrap();
        }
        remove_leftovers(folder.path());
        assert!(!file("claude-2.1.358-win32-x64.exe").exists());
        assert!(file("notes.txt").exists() && file("other.exe").exists());
        remove_leftovers(&file("missing"));
    }
}
