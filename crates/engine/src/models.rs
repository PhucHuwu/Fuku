//! Asks a model server which models it has, so that nobody has to copy a name from a web page.

use std::{cmp::Reverse, sync::LazyLock, time::Duration};

use regex::Regex;
use reqwest::{Client, RequestBuilder, StatusCode, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Effort, EngineError, Protocol, Result, engine::ModelLimits};

const TIMEOUT: Duration = Duration::from_secs(20);
/// Servers on this machine answer at once or are not there.
const LOCAL_TIMEOUT: Duration = Duration::from_millis(800);
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// A model the user can choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// How many tokens the model can have in mind, when the server tells.
    pub context: Option<u64>,
    /// How many tokens one answer can have.
    pub output: Option<u64>,
    /// How hard it can think. Empty when it cannot be told to, and nothing when nobody knows.
    pub efforts: Option<Vec<Effort>>,
    /// The one to take when the user has no wish of their own.
    pub suggested: bool,
}

impl Model {
    pub fn limits(&self) -> ModelLimits {
        ModelLimits {
            context: self.context,
            output: self.output,
            efforts: self.efforts.clone(),
        }
    }
}

/// A program on this machine that runs models, such as Ollama.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LocalServer {
    pub name: &'static str,
    pub url: String,
    pub models: Vec<Model>,
}

/// The models that Fuku can work with, newest first. Empty when the server has no list.
pub async fn list_models(protocol: Protocol, base_url: &str, key: &str) -> Result<Vec<Model>> {
    // The key must not follow a redirect to someone else.
    let client = Client::builder().timeout(TIMEOUT).redirect(Policy::none());
    let client = client.build().map_err(|_| EngineError::Unreachable)?;
    let address = format!("{}/models", base_url.trim_end_matches('/'));
    fetch(match protocol {
        Protocol::Anthropic => client
            .get(format!("{address}?limit=1000"))
            .header("x-api-key", key)
            .header("anthropic-version", ANTHROPIC_VERSION),
        _ if key.is_empty() => client.get(address),
        _ => client.get(address).bearer_auth(key),
    })
    .await
}

/// Programs that run models on this machine right now.
pub async fn local_servers() -> Vec<LocalServer> {
    let client = Client::builder()
        .timeout(LOCAL_TIMEOUT)
        .redirect(Policy::none())
        .no_proxy();
    let Ok(client) = client.build() else {
        return Vec::new();
    };
    let ask = async |name, port: u16| {
        let url = format!("http://127.0.0.1:{port}/v1");
        let models = fetch(client.get(format!("{url}/models"))).await.ok()?;
        (!models.is_empty()).then_some(LocalServer { name, url, models })
    };
    let (ollama, studio) = tokio::join!(ask("Ollama", 11434), ask("LM Studio", 1234));
    ollama.into_iter().chain(studio).collect()
}

async fn fetch(request: RequestBuilder) -> Result<Vec<Model>> {
    let unreachable = |_| EngineError::Unreachable;
    let response = request.send().await.map_err(unreachable)?;
    let status = response.status();
    let text = response.text().await.map_err(unreachable)?;
    match status {
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => return Ok(Vec::new()),
        // Gemini says it this way.
        StatusCode::BAD_REQUEST if about_the_key(&text) => {
            return Err(EngineError::Rejected);
        }
        _ if status.is_success() => {}
        _ => {
            let status = u64::from(status.as_u16());
            return Err(EngineError::from_status(status).unwrap_or(EngineError::Unreachable));
        }
    }
    Ok(read(&serde_json::from_str(&text).unwrap_or_default()))
}

/// Keys of Gemini come in two kinds, and so do its complaints.
fn about_the_key(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("api key") || text.contains("auth key")
}

/// Servers agree on little more than the id.
fn read(answer: &Value) -> Vec<Model> {
    let list = [&answer["data"], &answer["models"], answer];
    let list = list.iter().find_map(|list| list.as_array());
    let mut found: Vec<(u64, Model)> = list
        .into_iter()
        .flatten()
        .filter(|entry| can_work(entry))
        .filter_map(|entry| Some((entry["created"].as_u64().unwrap_or(0), model(entry)?)))
        .collect();
    found.sort_by_key(|(created, model)| (Reverse(*created), Reverse(numbers(&model.id))));
    let mut models: Vec<Model> = found.into_iter().map(|(_, model)| model).collect();
    if let Some(best) = best(&models) {
        models[best].suggested = true;
    }
    models
}

fn model(entry: &Value) -> Option<Model> {
    let id = ["id", "model", "name"].map(|name| entry[name].as_str());
    let id = id.into_iter().flatten().next()?;
    // Gemini adds the kind of thing it is.
    let id = id.strip_prefix("models/").unwrap_or(id);
    let name = [&entry["display_name"], &entry["name"]];
    let name = name.iter().find_map(|name| name.as_str());
    let number = |names: &[&str]| {
        let found = names.iter().find_map(|name| entry[name].as_u64());
        found.filter(|number| *number > 0)
    };
    Some(Model {
        id: id.into(),
        name: name
            .filter(|name| !name.starts_with("models/"))
            .unwrap_or(id)
            .into(),
        context: number(&[
            "context_length",
            "context_window",
            "max_context_length",
            "max_input_tokens",
            "max_model_len",
        ])
        .or_else(|| entry["top_provider"]["context_length"].as_u64()),
        output: number(&["max_completion_tokens", "max_output_tokens", "max_tokens"])
            .or_else(|| entry["top_provider"]["max_completion_tokens"].as_u64()),
        efforts: efforts(entry),
        suggested: false,
    })
}

fn efforts(entry: &Value) -> Option<Vec<Effort>> {
    let levels = &entry["capabilities"]["effort"];
    if levels.is_object() {
        let can = |effort: &Effort| levels[effort.name()]["supported"] == true;
        return Some(Effort::ALL.into_iter().filter(can).collect());
    }
    let accepted = entry["supported_parameters"].as_array()?;
    let reasons = accepted.iter().any(|name| name == "reasoning");
    Some(if reasons {
        vec![Effort::Low, Effort::Medium, Effort::High]
    } else {
        Vec::new()
    })
}

/// Parts of the names of models that do something else than chat.
const OTHERS: [&str; 24] = [
    "aqa",
    "audio",
    "babbage",
    "bge",
    "dall",
    "davinci",
    "embed",
    "embedding",
    "embeddings",
    "guard",
    "image",
    "imagen",
    "live",
    "lyria",
    "moderation",
    "ocr",
    "realtime",
    "rerank",
    "sora",
    "transcribe",
    "tts",
    "veo",
    "video",
    "whisper",
];

/// Whether this is a model to chat with that can use tools, as far as the server tells.
fn can_work(entry: &Value) -> bool {
    let id = ["id", "model", "name"].map(|name| entry[name].as_str());
    let id = id.into_iter().flatten().next().unwrap_or_default();
    let id = id.to_lowercase();
    let mut words = id.split(|char: char| !char.is_ascii_alphanumeric());
    let capable = &entry["capabilities"];
    let tools = match entry["supported_parameters"].as_array() {
        Some(accepted) => accepted.iter().any(|name| name == "tools"),
        None => true,
    };
    tools
        && capable["completion_chat"] != false
        && capable["function_calling"] != false
        && entry["type"] != "embeddings"
        && !words.any(|word| OTHERS.contains(&word))
}

/// Good for documents without costing much, the first one the server has.
static GOOD: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let good = [
        r"^(anthropic/)?claude-sonnet-[\d.-]+$",
        r"^(openai/)?gpt-[\d.]+$",
        r"^(google/)?gemini-[\d.]+-flash$",
        r"^(deepseek/)?deepseek-(chat|v[\d.]+)$",
        r"qwen-?[\d.]+",
        r"gpt-oss",
        r"mistral-(large|medium)",
        r"llama-?[\d.]+",
    ];
    good.iter().map(|one| Regex::new(one).unwrap()).collect()
});

fn best(models: &[Model]) -> Option<usize> {
    let good = GOOD.iter().find_map(|good| {
        let fits = models
            .iter()
            .enumerate()
            .filter(|(_, model)| good.is_match(&model.id.to_lowercase()));
        fits.max_by_key(|(at, model)| (numbers(&model.id), Reverse(*at)))
    });
    good.map(|(at, _)| at).or((!models.is_empty()).then_some(0))
}

/// The numbers in a name, by which versions can be compared.
fn numbers(name: &str) -> Vec<u64> {
    let parts = name.split(|char: char| !char.is_ascii_digit());
    parts.filter_map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ids(models: &[Model]) -> Vec<&str> {
        models.iter().map(|model| &model.id[..]).collect()
    }

    fn suggested(models: &[Model]) -> &str {
        &models.iter().find(|model| model.suggested).unwrap().id
    }

    #[test]
    fn a_plain_list_is_sorted_and_cleaned() {
        let models = read(&json!({ "object": "list", "data": [
            { "id": "gpt-4.1", "created": 5 },
            { "id": "gpt-5.5", "created": 9 },
            { "id": "gpt-5.5-mini", "created": 9 },
            { "id": "text-embedding-3-small", "created": 9 },
            { "id": "gpt-image-2", "created": 9 },
            { "id": "whisper-1", "created": 1 },
        ] }));
        assert_eq!(ids(&models), ["gpt-5.5", "gpt-5.5-mini", "gpt-4.1"]);
        assert_eq!(suggested(&models), "gpt-5.5");
        assert_eq!((models[0].context, &models[0].efforts), (None, &None));
    }

    #[test]
    fn what_openrouter_tells_is_used() {
        let entry = |id: &str, accepted: &[&str]| {
            json!({ "id": id, "name": format!("Tên {id}"), "created": 1, "context_length": 200_000,
                "top_provider": { "max_completion_tokens": 64_000 }, "supported_parameters": accepted })
        };
        let models = read(&json!({ "data": [
            entry("x/old", &["temperature"]),
            entry("openai/gpt-5.5", &["tools", "reasoning"]),
            entry("anthropic/claude-sonnet-5.6", &["tools", "reasoning"]),
            entry("anthropic/claude-sonnet-4.6", &["tools"]),
        ] }));
        assert_eq!(models.len(), 3, "a model without tools is of no use");
        assert_eq!(suggested(&models), "anthropic/claude-sonnet-5.6");
        let find = |id: &str| models.iter().find(|model| model.id == id).unwrap();
        let sonnet = find("anthropic/claude-sonnet-5.6");
        assert_eq!(sonnet.name, "Tên anthropic/claude-sonnet-5.6");
        assert_eq!(
            (sonnet.context, sonnet.output),
            (Some(200_000), Some(64_000))
        );
        assert_eq!(sonnet.efforts.as_ref().unwrap().len(), 3);
        assert_eq!(find("anthropic/claude-sonnet-4.6").efforts, Some(vec![]));
    }

    #[test]
    fn what_anthropic_tells_is_used() {
        let yes = json!({ "supported": true });
        let models = read(&json!({ "data": [{
            "id": "claude-opus-4-6", "display_name": "Claude Opus 4.6", "max_input_tokens": 1_000_000, "max_tokens": 128_000,
            "capabilities": { "effort": { "supported": true, "low": yes, "medium": yes, "high": yes, "xhigh": null, "max": yes } },
        }] }));
        let efforts = vec![Effort::Low, Effort::Medium, Effort::High, Effort::Max];
        let expected = Model {
            id: "claude-opus-4-6".into(),
            name: "Claude Opus 4.6".into(),
            context: Some(1_000_000),
            output: Some(128_000),
            efforts: Some(efforts),
            suggested: true,
        };
        assert_eq!(models, [expected]);
    }

    #[test]
    fn a_wrong_key_is_told_from_other_mistakes() {
        assert!(about_the_key("Please pass a valid API key"));
        assert!(about_the_key("Invalid Auth key."));
        assert!(!about_the_key("Unknown name"));
    }

    #[test]
    fn other_lists_are_read_too() {
        let gemini = json!({ "data": [
            { "id": "models/gemini-2.5-flash" }, { "id": "models/gemini-3.5-flash" },
            { "id": "models/gemini-3.5-pro" }, { "id": "models/gemini-embedding-001" }, { "id": "models/veo-3" },
        ] });
        let gemini = read(&gemini);
        assert_eq!((gemini.len(), suggested(&gemini)), (3, "gemini-3.5-flash"));
        assert_eq!(
            ids(&read(&json!([{ "id": "a", "context_length": 0 }]))),
            ["a"]
        );
        assert_eq!(
            ids(&read(&json!({ "models": [{ "name": "qwen3:8b" }] }))),
            ["qwen3:8b"]
        );
        assert_eq!(read(&json!("nonsense")), []);
    }
}
