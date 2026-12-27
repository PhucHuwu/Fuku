//! A service such as Jira or Notion, reached over MCP. Fuku is the client. The agent never talks to a service itself:
//! it only sees the tools that the user has allowed, as tools of Fuku.

use std::{collections::HashSet, sync::Arc, time::Duration};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use fuku_engine::{Answer, Picture, Tool};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, ClientConfig, ContentBlock, Implementation, ProtocolVersion},
    service::{RunningService, ServiceError as CallError},
    transport::{
        StreamableHttpClientTransport,
        auth::{AuthClient, AuthError, AuthorizationManager},
        streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{runtime::Handle, time::timeout};

use crate::sign_in::{self, Client, Vault};

const CONNECT: Duration = Duration::from_secs(25);
const CALL: Duration = Duration::from_secs(120);
/// Characters of an answer that the agent gets to see.
const LONGEST: usize = 60_000;
/// Models refuse longer names, and engines add their own beginning.
const LONGEST_NAME: usize = 52;
const MOST_TOOLS: usize = 200;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ServiceError {
    #[error("MCP server này cần đăng nhập.")]
    NotSignedIn,
    #[error("MCP server không chấp nhận token này.")]
    Rejected,
    #[error("Không kết nối được. Hãy kiểm tra địa chỉ và mạng.")]
    Unreachable,
    #[error("MCP server này cần Client ID để đăng nhập.")]
    NeedsClient,
    #[error("Đăng nhập chưa xong. Hãy thử lại.")]
    SignInFailed,
    #[error("{0}")]
    Vault(String),
}

pub type Result<T> = std::result::Result<T, ServiceError>;

/// How Fuku may use a service.
#[derive(Clone)]
pub enum Access {
    Open,
    Key(String),
    /// Signed in on the page of the service. Fuku gets a token that it can renew.
    Account(Arc<dyn Vault>, Option<Client>),
}

/// Something a service can do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ability {
    pub name: String,
    pub title: String,
    pub description: String,
    /// The service says that it changes nothing.
    pub reads: bool,
}

/// A live connection to a service.
pub struct Service {
    client: RunningService<RoleClient, ClientConfig>,
    tools: Vec<rmcp::model::Tool>,
}

impl Service {
    pub async fn connect(url: &str, access: Access) -> Result<Self> {
        timeout(CONNECT, Self::open(url, access))
            .await
            .map_err(|_| ServiceError::Unreachable)?
    }

    async fn open(url: &str, access: Access) -> Result<Self> {
        let mut config = StreamableHttpClientTransportConfig::with_uri(url);
        // Without redirects, a token cannot end up at another address.
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| ServiceError::Unreachable)?;
        let me = ClientConfig::new(
            Default::default(),
            Implementation::new("Fuku", env!("CARGO_PKG_VERSION")),
        )
        // The newest version that begins in the way that all services know.
        .with_protocol_version(ProtocolVersion::V_2025_11_25);
        let (client, refused) = match access {
            Access::Account(vault, app) => {
                let mut manager = AuthorizationManager::new(url).await.map_err(explain)?;
                manager.set_credential_store(sign_in::Store(vault));
                if !manager.initialize_from_store().await.map_err(explain)? {
                    return Err(ServiceError::NotSignedIn);
                }
                if let Some(app) = app {
                    // Some services only renew a token for a client that shows its secret.
                    manager.configure_client(app.config()).map_err(explain)?;
                }
                manager.get_access_token().await.map_err(explain)?;
                let transport = StreamableHttpClientTransport::with_client(
                    AuthClient::new(http, manager),
                    config,
                );
                (me.serve(transport).await, ServiceError::NotSignedIn)
            }
            access => {
                let mut refused = ServiceError::NotSignedIn;
                if let Access::Key(key) = access {
                    config = config.auth_header(key);
                    refused = ServiceError::Rejected;
                }
                let transport = StreamableHttpClientTransport::with_client(http, config);
                (me.serve(transport).await, refused)
            }
        };
        let client = client.map_err(|error| {
            let text = format!("{error:?}").to_lowercase();
            let denied = ["authrequired", "unauthorized", "401", "403", "forbidden"];
            if denied.iter().any(|word| text.contains(word)) {
                refused
            } else {
                ServiceError::Unreachable
            }
        })?;
        let mut tools = client
            .list_all_tools()
            .await
            .map_err(|_| ServiceError::Unreachable)?;
        tools.truncate(MOST_TOOLS);
        Ok(Self { client, tools })
    }

    pub fn abilities(&self) -> Vec<Ability> {
        let ability = |tool: &rmcp::model::Tool| {
            let notes = tool.annotations.as_ref();
            let title = tool.title.clone();
            let title = title.or_else(|| notes.and_then(|notes| notes.title.clone()));
            Ability {
                name: tool.name.to_string(),
                title: title.unwrap_or_else(|| words(&tool.name)),
                description: tool.description.as_deref().unwrap_or_default().into(),
                reads: notes.and_then(|notes| notes.read_only_hint) == Some(true),
            }
        };
        self.tools.iter().map(ability).collect()
    }

    /// What the agent may use. `reads` names abilities that are known to change nothing. `tell` hears the title of each ability that was used, whether it only reads, and whether it worked.
    /// The connection lasts as long as the tools.
    pub fn tools(
        self,
        id: &str,
        title: &str,
        allowed: &HashSet<String>,
        reads: &[String],
        tell: impl Fn(&str, bool, bool) + Send + Sync + 'static,
    ) -> Vec<Tool> {
        let abilities = self.abilities();
        let service = Arc::new(self);
        let tell = Arc::new(tell);
        let mut names = HashSet::new();
        let mut tools = Vec::new();
        for (tool, ability) in service.tools.iter().zip(abilities) {
            if !allowed.contains(&ability.name) {
                continue;
            }
            let mut name = tool_name(id, &ability.name);
            while !names.insert(name.clone()) {
                name.truncate(LONGEST_NAME - 3);
                name += &format!("_{}", names.len());
            }
            let (service, tell) = (Arc::clone(&service), Arc::clone(&tell));
            let reads = ability.reads || reads.contains(&ability.name);
            let called = ability.title.clone();
            let tool = Tool::declared(
                name,
                format!("[{title}] {}", ability.description),
                tool.input_schema.as_ref().clone(),
                move |input| {
                    let result = Handle::current().block_on(service.call(&ability.name, input));
                    tell(&ability.title, reads, result.is_ok());
                    result
                },
            );
            tools.push(tool.known(&called, reads));
        }
        tools
    }

    async fn call(&self, name: &str, input: Value) -> std::result::Result<Answer, String> {
        let mut request = CallToolRequestParams::new(name.to_string());
        if let Value::Object(input) = input {
            request = request.with_arguments(input);
        }
        let result = timeout(CALL, self.client.call_tool(request))
            .await
            .map_err(|_| "MCP server không trả lời sau 2 phút.".to_string())?
            .map_err(|error| match error {
                CallError::McpError(error) => format!("MCP server báo lỗi: {}", error.message),
                _ => "Mất kết nối với MCP server.".into(),
            })?;
        let mut answer = Answer::default();
        for block in &result.content {
            match block {
                ContentBlock::Text(text) => {
                    answer.text += &text.text;
                    answer.text.push('\n');
                }
                ContentBlock::Image(image) => {
                    let kind = ["image/png", "image/jpeg", "image/webp", "image/gif"]
                        .into_iter()
                        .find(|kind| *kind == image.mime_type);
                    if let (Some(kind), Ok(data)) = (kind, BASE64_STANDARD.decode(&image.data)) {
                        answer.pictures.push(Picture { kind, data });
                    }
                }
                _ => {}
            }
        }
        if answer.text.trim().is_empty()
            && let Some(value) = &result.structured_content
        {
            answer.text = value.to_string();
        }
        if let Some((end, _)) = answer.text.char_indices().nth(LONGEST) {
            answer.text.truncate(end);
            answer.text += "\n(There is more. Ask for less at a time to see the rest.)";
        }
        if result.is_error == Some(true) {
            return Err(answer.text);
        }
        Ok(answer)
    }
}

/// Engines only take letters, digits and a few signs.
pub(crate) fn tool_name(id: &str, name: &str) -> String {
    let safe = |text: &str| -> String {
        let part = |c: char| {
            if c.is_ascii_alphanumeric() { c } else { '_' }
        };
        text.chars().map(part).collect()
    };
    let mut full = format!("service_{}_{}", safe(id), safe(name));
    full.truncate(LONGEST_NAME);
    full
}

/// `searchJiraIssues` and `search_jira_issues` as "Search jira issues".
fn words(name: &str) -> String {
    let mut text = String::new();
    for c in name.chars() {
        if c.is_uppercase() && text.chars().last().is_some_and(char::is_lowercase) {
            text.push(' ');
        }
        text.extend(if matches!(c, '_' | '-' | '.') {
            ' '.to_lowercase()
        } else {
            c.to_lowercase()
        });
    }
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

pub(crate) fn explain(error: AuthError) -> ServiceError {
    match error {
        AuthError::AuthorizationRequired
        | AuthError::TokenExpired
        | AuthError::TokenRefreshRejected(..) => ServiceError::NotSignedIn,
        AuthError::CredentialStoreError(text) => ServiceError::Vault(text),
        AuthError::NoAuthorizationSupport | AuthError::RegistrationFailed(_) => {
            ServiceError::NeedsClient
        }
        AuthError::HttpError(_) => ServiceError::Unreachable,
        _ => ServiceError::SignInFailed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_for_engines_and_readable_for_people() {
        assert_eq!(
            tool_name("jira", "issue.get/all"),
            "service_jira_issue_get_all"
        );
        assert_eq!(tool_name("jira", &"x".repeat(90)).len(), LONGEST_NAME);
        assert_eq!(words("searchJiraIssues"), "Search jira issues");
        assert_eq!(words("get-library_docs"), "Get library docs");
    }
}
