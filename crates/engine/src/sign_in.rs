use std::{cmp::Reverse, fs, time::Duration};

use reqwest::{Client, Method};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use crate::{
    Effort, Engine, EngineError, Model, Options, Result,
    opencode::{CHATGPT, OWN},
    process::Process,
};

const START_TIMEOUT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_secs(1);
const MODELS_TRIES: usize = 40;
const INTEGRATION: &str = "integration/openai";
/// OpenAI's own way for open source programs to use a ChatGPT plan.
const METHOD: &str = "chatgpt-token-sharing";

/// Signing in to a ChatGPT account through OpenCode, which keeps the account in Fuku's folder.
/// Fuku only opens the page and never sees the password or the token. Dropping it cancels.
pub struct ChatGpt {
    server: Server,
    attempt: String,
    /// The page where the user signs in.
    pub url: String,
}

impl ChatGpt {
    pub async fn start(options: &Options) -> Result<Self> {
        let server = Server::start(options).await?;
        // Ways to sign in appear shortly after the start.
        let offered = async {
            loop {
                let found = server.call(Method::GET, INTEGRATION, None).await;
                let methods = found.ok().map(|mut found| found["data"]["methods"].take());
                let methods = methods.as_ref().and_then(Value::as_array);
                if methods.is_some_and(|all| all.iter().any(|method| method["id"] == METHOD)) {
                    return;
                }
                sleep(POLL / 4).await;
            }
        };
        timeout(START_TIMEOUT, offered)
            .await
            .map_err(|_| options.failed("không có cách đăng nhập ChatGPT"))?;
        let path = format!("{INTEGRATION}/connect/oauth");
        let body = json!({ "methodID": METHOD });
        let started = server.call(Method::POST, &path, Some(body)).await?;
        let text = |name: &str| started["data"][name].as_str().map(String::from);
        match (text("attemptID"), text("url")) {
            // The page is opened in the user's browser, so it must be what it claims to be.
            (Some(attempt), Some(url)) if url.starts_with("https://auth.openai.com/") => Ok(Self {
                server,
                attempt,
                url,
            }),
            _ => Err(EngineError::SignInFailed),
        }
    }

    /// Waits until the user has finished on the page.
    pub async fn finish(self) -> Result<()> {
        let end = self.server.signed_in(&self.attempt).await;
        self.server.stop().await;
        end
    }

    pub async fn is_signed_in(options: &Options) -> Result<bool> {
        let server = Server::start(options).await?;
        let accounts = server.accounts().await;
        server.stop().await;
        Ok(!accounts?.is_empty())
    }

    /// The models that come with the plan. Empty when nobody has signed in.
    pub async fn models(options: &Options) -> Result<Vec<Model>> {
        let server = Server::start(options).await?;
        let models = match server.accounts().await {
            Ok(accounts) if accounts.is_empty() => Ok(Vec::new()),
            Ok(_) => server.models(CHATGPT).await,
            Err(error) => Err(error),
        };
        server.stop().await;
        models
    }

    pub async fn sign_out(options: &Options) -> Result<()> {
        let server = Server::start(options).await?;
        let end = server.forget_accounts().await;
        server.stop().await;
        end
    }
}

/// The models that OpenCode gives away without an account, best first.
pub async fn free_models(options: &Options) -> Result<Vec<Model>> {
    let server = Server::start(options).await?;
    let models = server.models(OWN).await;
    server.stop().await;
    models
}

/// Why the sign-in failed, from the little OpenCode tells.
fn refusal(message: Option<&str>) -> EngineError {
    match message {
        // OpenAI's answer to accounts without a paid plan, after they agreed on its page.
        // OpenCode leaves out OpenAI's own reason.
        Some("Request failed: 400") => EngineError::PlanRefused,
        Some(message) => EngineError::SignInStopped(message.into()),
        None => EngineError::SignInFailed,
    }
}

fn models(list: &Value, provider: &str) -> Vec<Model> {
    let list = list.as_array().into_iter().flatten();
    let own = list.filter(|entry| entry["providerID"] == provider && entry["enabled"] != false);
    let own = own.filter(|entry| provider != OWN || is_free(entry));
    let model = |entry: &Value| {
        let levels = entry["variants"].as_array().into_iter().flatten();
        let levels = levels.filter_map(|level| Effort::find(level["id"].as_str()?));
        Some(Model {
            id: entry["id"].as_str()?.into(),
            name: entry["name"].as_str()?.into(),
            context: entry["limit"]["context"].as_u64(),
            output: entry["limit"]["output"].as_u64(),
            efforts: Some(levels.collect()),
            suggested: false,
        })
    };
    let mut models: Vec<(u64, Model)> = own
        .filter_map(|entry| {
            let released = entry["time"]["released"].as_u64().unwrap_or(0);
            Some((released, model(entry)?))
        })
        .collect();
    models.sort_by_key(|(released, _)| Reverse(*released));
    models.into_iter().map(|(_, model)| model).collect()
}

/// Whether nobody pays for a model. Nothing is known about one without a price.
fn is_free(entry: &Value) -> bool {
    let costs = entry["cost"].as_array().map_or(&[][..], Vec::as_slice);
    let nothing = |cost: &Value| cost["input"] == 0.0 && cost["output"] == 0.0;
    !costs.is_empty() && costs.iter().all(nothing)
}

/// OpenCode's own interface, on this machine only and behind a password.
struct Server {
    process: Process,
    client: Client,
    url: String,
    password: String,
}

impl Server {
    async fn start(options: &Options) -> Result<Self> {
        for folder in [&options.work_dir, &options.state_dir] {
            fs::create_dir_all(folder).map_err(|error| options.failed(error))?;
        }
        let password = format!("{:032x}", rand::random::<u128>());
        let mut command = options.isolated_command();
        command
            .args(["serve", "--hostname", "127.0.0.1", "--port", "0"])
            .env("OPENCODE_SERVER_PASSWORD", &password)
            .env("OPENCODE_CONFIG_CONTENT", r#"{"update":"disable"}"#)
            .env("OPENCODE_CONFIG_PROJECT_DISABLE", "1")
            .env("OPENCODE_DISABLE_CLAUDE_CODE", "1");
        if !options.free {
            command.env("OPENCODE_DISABLE_FREE_MODELS", "1");
        }
        let mut process = Process::start(Engine::OpenCode, command)?;
        let address = process.find(|line| {
            let (_, address) = line.split_once("listening on ")?;
            Some(address.trim().to_string())
        });
        let url = timeout(START_TIMEOUT, address)
            .await
            .map_err(|_| options.failed("quá thời gian chờ khởi động"))??;
        // A company proxy must not get in between.
        let client = Client::builder().no_proxy().build();
        Ok(Self {
            process,
            client: client.map_err(|error| options.failed(error))?,
            url,
            password,
        })
    }

    /// Whoever starts OpenCode next needs its files, which Windows keeps locked until this one is gone.
    async fn stop(self) {
        self.process.stop().await;
    }

    /// Waits for the end of a sign-in.
    async fn signed_in(&self, attempt: &str) -> Result<()> {
        let path = format!("{INTEGRATION}/connect/oauth/{attempt}");
        loop {
            let state = self.call(Method::GET, &path, None).await?;
            match state["data"]["status"].as_str() {
                Some("pending") => sleep(POLL).await,
                Some("complete") => return Ok(()),
                _ => return Err(refusal(state["data"]["message"].as_str())),
            }
        }
    }

    async fn forget_accounts(&self) -> Result<()> {
        for id in self.accounts().await? {
            let path = format!("credential/{id}");
            self.call(Method::DELETE, &path, None).await?;
        }
        Ok(())
    }

    async fn models(&self, provider: &str) -> Result<Vec<Model>> {
        // Like the ways to sign in, they appear shortly after the start.
        for _ in 0..MODELS_TRIES {
            let found = self.call(Method::GET, "model", None).await?;
            let models = models(&found["data"], provider);
            if !models.is_empty() {
                return Ok(models);
            }
            sleep(POLL / 4).await;
        }
        Ok(Vec::new())
    }

    /// Ids of the accounts OpenCode keeps.
    async fn accounts(&self) -> Result<Vec<String>> {
        let found = self.call(Method::GET, "credential", None).await?;
        let accounts = found["data"].as_array().into_iter().flatten();
        Ok(accounts
            .filter(|account| account["integrationID"] == CHATGPT)
            .filter_map(|account| account["id"].as_str().map(Into::into))
            .collect())
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let failed = |error: reqwest::Error| EngineError::Failed {
            engine: Engine::OpenCode,
            detail: error.to_string(),
        };
        let mut request = self
            .client
            .request(method, format!("{}/api/{path}", self.url))
            .basic_auth("opencode", Some(&self.password));
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(failed)?;
        let response = response.error_for_status().map_err(failed)?;
        let text = response.text().await.map_err(failed)?;
        // Some answers are empty.
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_why_a_sign_in_failed() {
        let refused = refusal(Some("Request failed: 400")).to_string();
        assert!(refused.contains("Plus hoặc Pro"), "{refused}");
        let stopped = refusal(Some("Invalid OAuth state")).to_string();
        assert!(stopped.contains("Invalid OAuth state"), "{stopped}");
        assert!(matches!(refusal(None), EngineError::SignInFailed));
    }

    #[test]
    fn only_free_models_of_opencode_are_offered_without_an_account() {
        let entry = |id: &str, cost: Value| json!({ "id": id, "providerID": OWN, "name": id, "cost": cost });
        let list = json!([
            entry("free", json!([{ "input": 0, "output": 0 }])),
            entry("paid", json!([{ "input": 1.5, "output": 0 }])),
            entry(
                "long",
                json!([{ "input": 0, "output": 0 }, { "input": 2, "output": 8 }])
            ),
            entry("unknown", json!([])),
        ]);
        let found: Vec<String> = models(&list, OWN).into_iter().map(|one| one.id).collect();
        assert_eq!(found, ["free"]);
    }

    #[test]
    fn models_of_the_plan_are_read() {
        let entry = |id: &str, provider: &str, released: u64| {
            json!({ "id": id, "providerID": provider, "name": id.to_uppercase(), "enabled": true,
                "variants": [{ "id": "none" }, { "id": "low" }, { "id": "xhigh" }],
                "limit": { "context": 400_000, "output": 128_000 }, "time": { "released": released } })
        };
        let list = json!([
            entry("gpt-5.4", CHATGPT, 1),
            entry("other", "someone-else", 9),
            entry("gpt-5.5", CHATGPT, 2),
        ]);
        let found = models(&list, CHATGPT);
        assert_eq!((found.len(), &found[0].name[..]), (2, "GPT-5.5"));
        assert_eq!(found[0].efforts, Some(vec![Effort::Low, Effort::XHigh]));
        assert_eq!(found[0].context, Some(400_000));
        assert_eq!(models(&Value::Null, CHATGPT), []);
    }
}
