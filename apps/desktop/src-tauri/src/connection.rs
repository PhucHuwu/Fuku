//! Which AIs the user has connected. The keys are kept by the operating system, never in a file.

use std::{fs, io::ErrorKind, path::Path, sync::Arc};

use fuku_engine::{
    ChatGpt, ClaudeState, Effort, Engine, Model, ModelLimits, Options, Protocol, Provider,
    claude_state, find_engine, list_models,
};
use fuku_extensions::Vault;
use serde::{Deserialize, Serialize};

const FILE: &str = "connection.json";
const SERVICE: &str = "Fuku";
/// Names that Claude Code knows for the newest model of each size.
const MODELS: [(&str, &str); 4] = [
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
    ("fable", "Fable"),
];
/// Servers on this machine often need no key, but the engine insists on one.
const NO_KEY: &str = "none";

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
    ChatGpt {
        /// Nothing leaves the choice to OpenCode.
        #[serde(default)]
        model: Option<String>,
        #[serde(default)]
        limits: ModelLimits,
    },
    /// Models that OpenCode gives away without an account. Their providers may keep what they are sent.
    Free {
        model: Option<String>,
        #[serde(default)]
        limits: ModelLimits,
    },
    /// A server, usually with an API key.
    Server {
        api: Api,
        url: String,
        model: String,
        #[serde(default)]
        limits: ModelLimits,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Api {
    OpenaiChat,
    OpenaiResponses,
    Anthropic,
}

impl From<Api> for Protocol {
    fn from(api: Api) -> Self {
        match api {
            Api::OpenaiChat => Self::OpenAiChat,
            Api::OpenaiResponses => Self::OpenAiResponses,
            Api::Anthropic => Self::Anthropic,
        }
    }
}

/// A well-known service, so that a key is all the user has to bring.
#[derive(Debug, Serialize)]
pub struct Service {
    pub name: &'static str,
    pub api: Api,
    pub url: &'static str,
    /// What its keys look like, as a regular expression. Empty when they look like any other.
    pub key: &'static str,
    /// Where the user makes a key.
    pub page: &'static str,
}

/// The first one whose keys look like it is taken.
pub const SERVICES: [Service; 8] = [
    Service {
        name: "Anthropic",
        api: Api::Anthropic,
        url: "https://api.anthropic.com/v1",
        key: "^sk-ant-",
        page: "https://platform.claude.com/settings/keys",
    },
    Service {
        name: "OpenRouter",
        api: Api::OpenaiChat,
        url: "https://openrouter.ai/api/v1",
        key: "^sk-or-",
        page: "https://openrouter.ai/settings/keys",
    },
    Service {
        name: "DeepSeek",
        api: Api::OpenaiChat,
        url: "https://api.deepseek.com/v1",
        key: "^sk-[0-9a-f]{32}$",
        page: "https://platform.deepseek.com/api_keys",
    },
    Service {
        name: "OpenAI",
        api: Api::OpenaiResponses,
        url: "https://api.openai.com/v1",
        key: "^sk-",
        page: "https://platform.openai.com/api-keys",
    },
    Service {
        name: "Google Gemini",
        api: Api::OpenaiChat,
        url: "https://generativelanguage.googleapis.com/v1beta/openai",
        key: "^AIza",
        page: "https://aistudio.google.com/apikey",
    },
    Service {
        name: "Groq",
        api: Api::OpenaiChat,
        url: "https://api.groq.com/openai/v1",
        key: "^gsk_",
        page: "https://console.groq.com/keys",
    },
    Service {
        name: "xAI",
        api: Api::OpenaiChat,
        url: "https://api.x.ai/v1",
        key: "^xai-",
        page: "https://console.x.ai",
    },
    Service {
        name: "Mistral",
        api: Api::OpenaiChat,
        url: "https://api.mistral.ai/v1",
        key: "",
        page: "https://console.mistral.ai/api-keys",
    },
];

/// The connections of the user. The first one is in use.
pub fn load(folder: &Path) -> Result<Vec<Connection>, String> {
    let data = match fs::read(folder.join(FILE)) {
        Ok(data) => data,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Không đọc được cài đặt: {error}")),
    };
    // There used to be only one.
    let one = || serde_json::from_slice(&data).map(|one| vec![one]);
    Ok(serde_json::from_slice(&data)
        .or_else(|_| one())
        .unwrap_or_default())
}

fn save(folder: &Path, connections: &[Connection]) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(connections).map_err(|error| error.to_string())?;
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(folder.join(FILE), data))
        .map_err(|error| format!("Không lưu được cài đặt: {error}"))
}

/// Takes a connection into use. It replaces an earlier one to the same account.
pub fn take(folder: &Path, connection: Connection) -> Result<(), String> {
    let mut connections = load(folder)?;
    connections.retain(|one| !one.is_same_account(&connection));
    connections.insert(0, connection);
    save(folder, &connections)
}

/// Forgets a connection and its key.
pub fn forget(folder: &Path, connection: &Connection) -> Result<(), String> {
    let mut connections = load(folder)?;
    connections.retain(|one| !one.is_same_account(connection));
    if let Connection::Server { url, .. } = connection {
        delete_key(url)?;
    }
    save(folder, &connections)
}

impl Connection {
    fn is_same_account(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Server { url, .. }, Self::Server { url: other, .. }) => url == other,
            (Self::Claude { .. }, Self::Claude { .. })
            | (Self::ChatGpt { .. }, Self::ChatGpt { .. })
            | (Self::Free { .. }, Self::Free { .. }) => true,
            _ => false,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        match self {
            Self::Server { url, model, .. } => {
                check_address(url)?;
                if model.trim().is_empty() {
                    return Err("Hãy chọn model.".into());
                }
            }
            Self::Claude { model: Some(model) }
                if !MODELS.iter().any(|(known, _)| known == model) =>
            {
                return Err("Không có model này.".into());
            }
            _ => {}
        }
        Ok(())
    }

    fn engine(&self) -> Engine {
        match self {
            Self::Claude { .. } => Engine::Claude,
            Self::ChatGpt { .. } | Self::Free { .. } | Self::Server { .. } => Engine::OpenCode,
        }
    }

    /// How to start the engine for this connection. `new_key` is one that is not saved yet.
    pub fn options(
        &self,
        data: &Path,
        engines: &Path,
        new_key: Option<&str>,
    ) -> Result<Options, String> {
        let engine = self.engine();
        let program = find_engine(engine, engines).ok_or(match engine {
            Engine::Claude => "Chưa tìm thấy Claude Code trên máy này. Hãy vào Kết nối AI để cài.",
            _ => "Thiếu thành phần đi kèm của Fuku. Hãy cài lại Fuku.",
        })?;
        let (model, provider) = match self {
            Self::Claude { model } | Self::ChatGpt { model, .. } | Self::Free { model, .. } => {
                (model.clone(), None)
            }
            Self::Server {
                api,
                url,
                model,
                limits,
            } => {
                let provider = Provider {
                    protocol: (*api).into(),
                    base_url: url.clone(),
                    api_key: key_for(url, new_key)?,
                    model: model.clone(),
                    limits: limits.clone(),
                };
                (None, Some(provider))
            }
        };
        Ok(Options {
            engine,
            program,
            work_dir: data.join("work"),
            state_dir: data.join("engines"),
            model,
            effort: None,
            provider,
            free: matches!(self, Self::Free { .. }),
        })
    }

    /// What the user can choose from. Empty when the server has no list.
    pub async fn models(
        &self,
        data: &Path,
        engines: &Path,
        new_key: Option<&str>,
    ) -> Result<Vec<Model>, String> {
        match self {
            Self::Claude { .. } => Ok(MODELS.map(claude_model).into()),
            Self::ChatGpt { .. } => {
                let options = self.options(data, engines, None)?;
                ChatGpt::models(&options)
                    .await
                    .map_err(|error| error.to_string())
            }
            Self::Free { .. } => {
                let options = self.options(data, engines, None)?;
                let models = fuku_engine::free_models(&options);
                models.await.map_err(|error| error.to_string())
            }
            Self::Server { api, url, .. } => {
                check_address(url)?;
                let key = key_for(url, new_key)?;
                let models = list_models((*api).into(), url, &key).await;
                models.map_err(|error| error.to_string())
            }
        }
    }
}

fn claude_model((id, name): (&str, &str)) -> Model {
    Model {
        id: id.into(),
        name: name.into(),
        context: None,
        output: None,
        efforts: Some(Effort::ALL.into()),
        suggested: false,
    }
}

fn is_local(address: &tauri::Url) -> bool {
    matches!(address.host_str(), Some("localhost" | "127.0.0.1"))
}

/// Documents and the key must not travel in the clear, except on this machine.
fn check_address(url: &str) -> Result<(), String> {
    let address = tauri::Url::parse(url)
        .map_err(|_| "Địa chỉ máy chủ chưa đúng. Ví dụ: https://ai.congty.vn/v1")?;
    if address.scheme() != "https" && !(address.scheme() == "http" && is_local(&address)) {
        return Err("Địa chỉ máy chủ phải bắt đầu bằng https://.".into());
    }
    Ok(())
}

pub async fn claude(data: &Path, engines: &Path) -> ClaudeState {
    match (Connection::Claude { model: None }).options(data, engines, None) {
        Ok(options) => claude_state(&options).await,
        Err(_) => ClaudeState::Missing,
    }
}

/// Keys belong to a server, so that a key is never sent to another one by mistake.
fn entry(url: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, url).map_err(unavailable)
}

fn key_for(url: &str, new: Option<&str>) -> Result<String, String> {
    if let Some(key) = new.map(str::trim).filter(|key| !key.is_empty()) {
        return Ok(key.into());
    }
    let local = tauri::Url::parse(url).is_ok_and(|address| is_local(&address));
    match key(url) {
        Ok(Some(key)) => Ok(key),
        _ if local => Ok(NO_KEY.into()),
        Ok(None) => Err("Chưa có khóa API cho máy chủ này.".into()),
        Err(error) => Err(error),
    }
}

fn key(url: &str) -> Result<Option<String>, String> {
    match entry(url)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(unavailable(error)),
    }
}

pub fn save_key(url: &str, key: &str) -> Result<(), String> {
    entry(url)?.set_password(key).map_err(unavailable)
}

fn delete_key(url: &str) -> Result<(), String> {
    match entry(url)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(unavailable(error)),
    }
}

/// Where the key or the sign-in of a service is kept.
pub fn vault(url: &str) -> Arc<dyn Vault> {
    Arc::new(Kept(format!("service {url}")))
}

struct Kept(String);

/// Windows keeps at most 1280 characters under one name, and what a service gives out can be longer.
const PIECE: usize = 1000;

impl Kept {
    fn piece(&self, index: usize) -> String {
        format!("{} {index}", self.0)
    }
}

impl Vault for Kept {
    fn load(&self) -> Result<Option<String>, String> {
        let mut secret = String::new();
        for index in 0.. {
            match key(&self.piece(index))? {
                Some(piece) => secret += &piece,
                None => break,
            }
        }
        Ok((!secret.is_empty()).then_some(secret))
    }

    fn save(&self, secret: &str) -> Result<(), String> {
        self.clear()?;
        let letters: Vec<char> = secret.chars().collect();
        // The first piece comes last. Without it there is nothing, so half a secret is never read.
        for (index, piece) in letters.chunks(PIECE).enumerate().rev() {
            save_key(&self.piece(index), &piece.iter().collect::<String>())?;
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        let mut index = 0;
        while key(&self.piece(index))?.is_some() {
            delete_key(&self.piece(index))?;
            index += 1;
        }
        Ok(())
    }
}

fn unavailable(error: keyring::Error) -> String {
    format!("Không dùng được kho khóa của hệ điều hành: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(url: &str) -> Connection {
        Connection::Server {
            api: Api::OpenaiChat,
            url: url.into(),
            model: "m".into(),
            limits: ModelLimits::default(),
        }
    }

    #[test]
    fn the_newest_connection_is_in_use() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        assert_eq!(load(folder), Ok(vec![]));
        let first = server("https://ai.example.com/v1");
        take(folder, first.clone()).unwrap();
        let model = Some("opus".into());
        let claude = Connection::Claude { model };
        take(folder, Connection::Claude { model: None }).unwrap();
        take(folder, claude.clone()).unwrap();
        assert_eq!(load(folder), Ok(vec![claude.clone(), first.clone()]));
        take(folder, first.clone()).unwrap();
        assert_eq!(load(folder), Ok(vec![first, claude.clone()]));
        assert!(
            !fs::read_to_string(folder.join(FILE))
                .unwrap()
                .contains("key")
        );
    }

    #[test]
    fn free_models_are_an_account_of_their_own() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let free = |model: Option<&str>| Connection::Free {
            model: model.map(Into::into),
            limits: ModelLimits::default(),
        };
        take(folder, free(None)).unwrap();
        take(folder, server("https://ai.example.com/v1")).unwrap();
        take(folder, free(Some("big-pickle"))).unwrap();
        let kept = load(folder).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0], free(Some("big-pickle")));
        let written = fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(written.contains(r#""free""#));
    }

    #[test]
    fn a_connection_from_before_there_were_several_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        for (old, expected) in [
            (r#"{"kind":"claude"}"#, Connection::Claude { model: None }),
            (
                r#"{"kind":"chatgpt"}"#,
                Connection::ChatGpt {
                    model: None,
                    limits: ModelLimits::default(),
                },
            ),
            (
                r#"{"kind":"server","api":"openai-chat","url":"https://a.vn/v1","model":"m"}"#,
                server("https://a.vn/v1"),
            ),
        ] {
            fs::write(folder.path().join(FILE), old).unwrap();
            assert_eq!(load(folder.path()), Ok(vec![expected]));
        }
        let model = Some("--help".into());
        assert!(Connection::Claude { model }.check().is_err());
    }

    #[test]
    fn keys_are_not_sent_in_the_clear() {
        let check = |url: &str| server(url).check();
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
        assert!(SERVICES.iter().all(|service| check(service.url).is_ok()));
    }
}
