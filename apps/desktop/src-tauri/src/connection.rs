//! Which AI the user has chosen. The key is kept by the operating system, never in a file.

use std::{fs, io::ErrorKind, path::Path};

use fuku_engine::{Engine, Options, Protocol, Provider, find_engine};
use serde::{Deserialize, Serialize};

const FILE: &str = "connection.json";
const SERVICE: &str = "Fuku";
/// Names that Claude Code knows for the newest model of each size.
const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Connection {
    /// The account the user signed in to inside Claude Code.
    Claude {
        /// Such as `opus`. Nothing leaves the choice to Claude Code.
        #[serde(default)]
        model: Option<String>,
    },
    /// A ChatGPT plan, signed in to through OpenCode.
    ChatGpt,
    /// A server with an API key.
    Server {
        api: Api,
        url: String,
        model: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Api {
    OpenaiChat,
    OpenaiResponses,
    Anthropic,
}

impl Connection {
    pub fn load(folder: &Path) -> Result<Option<Self>, String> {
        match fs::read(folder.join(FILE)) {
            Ok(data) => Ok(serde_json::from_slice(&data).ok()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("Không đọc được cài đặt: {error}")),
        }
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(folder.join(FILE), data))
            .map_err(|error| format!("Không lưu được cài đặt: {error}"))
    }

    pub fn check(&self) -> Result<(), String> {
        let (url, model) = match self {
            Self::Server { url, model, .. } => (url, model),
            Self::Claude { model: Some(model) } if !MODELS.contains(&&**model) => {
                return Err("Không có model này.".into());
            }
            _ => return Ok(()),
        };
        // Documents and the key must not travel in the clear, except on this machine.
        let address = tauri::Url::parse(url)
            .map_err(|_| "Địa chỉ máy chủ chưa đúng. Ví dụ: https://ai.congty.vn/v1")?;
        let local = matches!(address.host_str(), Some("localhost" | "127.0.0.1"));
        if address.scheme() != "https" && !(address.scheme() == "http" && local) {
            return Err("Địa chỉ máy chủ phải bắt đầu bằng https://.".into());
        }
        if model.trim().is_empty() {
            return Err("Hãy nhập tên model.".into());
        }
        Ok(())
    }

    fn engine(&self) -> Engine {
        match self {
            Self::Claude { .. } => Engine::Claude,
            Self::ChatGpt | Self::Server { .. } => Engine::OpenCode,
        }
    }

    /// How to start the engine for this connection.
    pub fn options(&self, data: &Path, engines: &Path) -> Result<Options, String> {
        let engine = self.engine();
        let program = find_engine(engine, engines).ok_or_else(|| match engine {
            Engine::Claude => "Chưa tìm thấy Claude Code trên máy này. Hãy cài Claude Code và đăng nhập trong đó, rồi thử lại.".to_string(),
            _ => "Thiếu thành phần đi kèm của Fuku. Hãy cài lại Fuku.".to_string(),
        })?;
        let provider = match self {
            Self::Server { api, url, model } => Some(Provider {
                protocol: match api {
                    Api::OpenaiChat => Protocol::OpenAiChat,
                    Api::OpenaiResponses => Protocol::OpenAiResponses,
                    Api::Anthropic => Protocol::Anthropic,
                },
                base_url: url.clone(),
                api_key: key(url)?.ok_or("Chưa có khóa API cho máy chủ này.")?,
                model: model.clone(),
            }),
            _ => None,
        };
        Ok(Options {
            engine,
            program,
            work_dir: data.join("work"),
            state_dir: data.join("engines"),
            model: match self {
                Self::Claude { model } => model.clone(),
                _ => None,
            },
            effort: None,
            provider,
        })
    }
}

pub fn has_claude(engines: &Path) -> bool {
    find_engine(Engine::Claude, engines).is_some()
}

/// Keys belong to a server, so that a key is never sent to another one by mistake.
fn entry(url: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, url).map_err(unavailable)
}

pub fn key(url: &str) -> Result<Option<String>, String> {
    match entry(url)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(unavailable(error)),
    }
}

pub fn save_key(url: &str, key: &str) -> Result<(), String> {
    entry(url)?.set_password(key).map_err(unavailable)
}

fn unavailable(error: keyring::Error) -> String {
    format!("Không dùng được kho khóa của hệ điều hành: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept_without_the_key() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Connection::load(folder.path()), Ok(None));
        let server = Connection::Server {
            api: Api::OpenaiChat,
            url: "https://ai.example.com/v1".into(),
            model: "m".into(),
        };
        server.save(folder.path()).unwrap();
        assert_eq!(Connection::load(folder.path()), Ok(Some(server)));
        // From before there was a choice of models.
        fs::write(folder.path().join(FILE), r#"{"kind":"claude"}"#).unwrap();
        let claude = Connection::Claude { model: None };
        assert_eq!(Connection::load(folder.path()), Ok(Some(claude)));
        let model = Some("--help".into());
        assert!(Connection::Claude { model }.check().is_err());
    }

    #[test]
    fn keys_are_not_sent_in_the_clear() {
        let check = |url: &str| {
            let (api, url, model) = (Api::OpenaiChat, url.into(), "m".into());
            Connection::Server { api, url, model }.check()
        };
        for url in [
            "http://ai.example.com/v1",
            "http://localhost.example.com/v1",
            "http://127.0.0.1@example.com/v1",
            "https://",
            "http://localhost:port",
        ] {
            assert!(check(url).is_err(), "{url}");
        }
        assert!(check("https://ai.example.com/v1").is_ok());
        assert!(check("http://localhost:11434/v1").is_ok());
    }
}
