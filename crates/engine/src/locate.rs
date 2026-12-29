use std::{
    env,
    env::consts::{ARCH, EXE_SUFFIX, OS},
    path::{Path, PathBuf},
};

use crate::Engine;

/// Finds an engine on this machine: first the copy that Fuku downloaded, then the user's own.
pub fn find_engine(engine: Engine, downloads: &Path) -> Option<PathBuf> {
    let name = match engine {
        Engine::OpenCode => "opencode",
        Engine::Claude => "claude",
        Engine::Codex => "codex",
    };
    let own = downloads.join(name);
    let mut candidates = match engine {
        Engine::OpenCode => vec![own.join(format!("opencode{EXE_SUFFIX}"))],
        Engine::Claude | Engine::Codex => vec![in_npm_folder(engine, &own.join("node_modules"))],
    };

    let program = format!("{name}{EXE_SUFFIX}");
    candidates.extend(
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(&program)),
    );
    if let Some(home) = env::home_dir() {
        candidates.push(home.join(".local").join("bin").join(&program));
    }
    // Programs that are opened from the Dock do not know the folders of Homebrew.
    if cfg!(target_os = "macos") {
        let folders = ["/opt/homebrew/bin", "/usr/local/bin"].map(Path::new);
        candidates.extend(folders.map(|folder| folder.join(&program)));
    }
    // On Windows, npm puts a script on the PATH. The program itself is in this folder.
    if let Some(folder) = env::var_os("APPDATA") {
        let modules = PathBuf::from(folder).join("npm").join("node_modules");
        candidates.push(in_npm_folder(engine, &modules));
        candidates.push(in_npm_folder(
            engine,
            &modules.join("@openai").join("codex").join("node_modules"),
        ));
    }
    candidates.into_iter().find(|file| file.is_file())
}

fn in_npm_folder(engine: Engine, modules: &Path) -> PathBuf {
    if engine == Engine::Claude {
        // The package uses this name on every platform.
        return modules.join("@anthropic-ai/claude-code/bin/claude.exe");
    }
    let (platform, target) = match OS {
        "windows" => ("win32", "pc-windows-msvc"),
        "macos" => ("darwin", "apple-darwin"),
        _ => ("linux", "unknown-linux-musl"),
    };
    let short = if ARCH == "aarch64" { "arm64" } else { "x64" };
    modules.join(format!(
        "@openai/codex-{platform}-{short}/vendor/{ARCH}-{target}/bin/codex{EXE_SUFFIX}"
    ))
}
