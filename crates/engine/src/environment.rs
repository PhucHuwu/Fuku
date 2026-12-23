use std::ffi::OsString;

/// The user's environment minus anything that could change how an engine behaves or leak a secret.
/// The rest stays, because engines need PATH, Windows system variables and company proxy settings.
pub(crate) fn base_environment(
    source: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    const PREFIXES: [&str; 7] = [
        "ANTHROPIC",
        "CLAUDE",
        "OPENAI",
        "CODEX",
        "OPENCODE",
        "XDG",
        "FUKU",
    ];
    const SECRETS: [&str; 6] = [
        "KEY",
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "CREDENTIAL",
        "CREDENTIALS",
    ];

    let mut no_proxy = OsString::new();
    let mut kept: Vec<_> = source
        .into_iter()
        .filter(|(name, value)| {
            let name = name.to_string_lossy().to_uppercase();
            if name == "NO_PROXY" {
                no_proxy.push(value);
                no_proxy.push(",");
                return false;
            }
            !PREFIXES.iter().any(|prefix| name.starts_with(prefix))
                && !SECRETS.iter().any(|end| name.ends_with(end))
        })
        .collect();

    // The tool server runs on this machine and must not go through a company proxy.
    no_proxy.push("127.0.0.1,localhost");
    kept.push(("NO_PROXY".into(), no_proxy.clone()));
    // Names are case-insensitive on Windows, where this would be the same variable.
    if !cfg!(windows) {
        kept.push(("no_proxy".into(), no_proxy));
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_system_settings_and_drops_secrets() {
        let source = [
            ("PATH", "/bin"),
            ("HTTPS_PROXY", "http://proxy:8080"),
            ("no_proxy", "intranet"),
            ("ANTHROPIC_BASE_URL", "x"),
            ("Claude_Config_Dir", "x"),
            ("OPENAI_API_KEY", "x"),
            ("GITHUB_TOKEN", "x"),
            ("aws_secret_access_key", "x"),
            ("GOOGLE_APPLICATION_CREDENTIALS", "x"),
        ];
        let kept = base_environment(source.map(|(name, value)| (name.into(), value.into())));
        let names: Vec<_> = kept
            .iter()
            .map(|(name, _)| name.to_str().unwrap())
            .filter(|name| *name != "no_proxy")
            .collect();
        assert_eq!(names, ["PATH", "HTTPS_PROXY", "NO_PROXY"]);
        assert!(kept.contains(&("NO_PROXY".into(), "intranet,127.0.0.1,localhost".into())));
    }
}
