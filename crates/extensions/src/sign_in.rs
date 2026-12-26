//! Signing in to a service on its own page. Fuku never sees the password.

use std::{net::Ipv4Addr, sync::Arc, time::Duration};

use rmcp::transport::auth::{
    AuthError, AuthorizationManager, AuthorizationRequest, CredentialStore, OAuthClientConfig,
    OAuthState, StoredCredentials,
};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

use crate::service::{Result, ServiceError, explain};

const READ: Duration = Duration::from_secs(5);
const LONGEST: usize = 16 * 1024;

/// Where the token is kept, which should be the vault of the operating system.
pub trait Vault: Send + Sync {
    fn load(&self) -> std::result::Result<Option<String>, String>;
    fn save(&self, secret: &str) -> std::result::Result<(), String>;
    fn clear(&self) -> std::result::Result<(), String>;
}

pub(crate) struct Store(pub Arc<dyn Vault>);

fn failed(error: impl ToString) -> AuthError {
    AuthError::CredentialStoreError(error.to_string())
}

#[async_trait::async_trait]
impl CredentialStore for Store {
    async fn load(&self) -> std::result::Result<Option<StoredCredentials>, AuthError> {
        let kept = self.0.load().map_err(failed)?;
        // One that cannot be read is as good as none: the user signs in again.
        Ok(kept.and_then(|text| serde_json::from_str(&text).ok()))
    }

    async fn save(&self, credentials: StoredCredentials) -> std::result::Result<(), AuthError> {
        let text = serde_json::to_string(&credentials).map_err(failed)?;
        self.0.save(&text).map_err(failed)
    }

    async fn clear(&self) -> std::result::Result<(), AuthError> {
        self.0.clear().map_err(failed)
    }
}

/// Where a browser comes back to when the user brought a client, as some services want to know it before.
const PORT: u16 = 41873;
pub const COMES_BACK_TO: &str = "http://127.0.0.1:41873/callback";

/// How Fuku is known at a service that does not let programs register themselves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub secret: Option<String>,
}

impl Client {
    /// Takes what the user has pasted: an id and a secret, or the file with both that Google gives out.
    pub fn read(id: &str, secret: &str) -> std::result::Result<Self, String> {
        #[derive(Deserialize)]
        struct Part {
            client_id: String,
            client_secret: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "lowercase")]
        enum File {
            Installed(Part),
            Web(Part),
        }
        let (mut id, mut secret) = (id.trim().to_string(), secret.trim().to_string());
        if id.starts_with('{') {
            let file = serde_json::from_str(&id).map_err(|_| "Không đọc được nội dung file mã.")?;
            let (File::Installed(part) | File::Web(part)) = file;
            (id, secret) = (part.client_id, part.client_secret.unwrap_or_default());
        }
        if id.is_empty() || id.chars().any(char::is_whitespace) {
            return Err("Client ID chưa đúng. Hãy chép lại nguyên vẹn.".into());
        }
        let secret = (!secret.is_empty()).then_some(secret);
        Ok(Self { id, secret })
    }

    pub(crate) fn config(self) -> OAuthClientConfig {
        let config = OAuthClientConfig::new(self.id, COMES_BACK_TO);
        match self.secret {
            Some(secret) => config.with_client_secret(secret),
            None => config,
        }
    }
}

/// Waits for the user to sign in. Dropping it cancels.
pub struct SignIn {
    /// The page to open.
    pub url: String,
    state: OAuthState,
    listener: TcpListener,
}

impl SignIn {
    /// Without scopes, the service gets asked for all it offers.
    pub async fn start(
        url: &str,
        vault: Arc<dyn Vault>,
        client: Option<Client>,
        scopes: &[String],
    ) -> Result<Self> {
        let wanted = if client.is_some() { PORT } else { 0 };
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, wanted)).await {
            Ok(listener) => listener,
            // Many services take any port of this computer.
            Err(_) => TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                .await
                .map_err(|_| ServiceError::SignInFailed)?,
        };
        let port = listener
            .local_addr()
            .map_err(|_| ServiceError::SignInFailed)?;
        let mut manager = AuthorizationManager::new(url).await.map_err(explain)?;
        manager.set_credential_store(Store(vault));
        let mut state = OAuthState::Unauthorized(manager);
        let back = format!("http://127.0.0.1:{}/callback", port.port());
        let mut request = AuthorizationRequest::new(back)
            .with_client_name("Fuku")
            .with_application_type("native")
            .with_scopes(scopes);
        if let Some(client) = client {
            request = request.with_preregistered_client(client.id);
            if let Some(secret) = client.secret {
                request = request.with_client_secret(secret);
            }
        }
        state.start_authorization(request).await.map_err(explain)?;
        let OAuthState::Session(session) = &state else {
            return Err(ServiceError::SignInFailed);
        };
        let page = session.get_authorization_url().to_string();
        // It is opened with the program that the system has for such an address.
        let mut address = reqwest::Url::parse(&page).map_err(|_| ServiceError::SignInFailed)?;
        let local = matches!(address.host_str(), Some("127.0.0.1" | "localhost"));
        if address.scheme() != "https" && !(local && address.scheme() == "http") {
            return Err(ServiceError::SignInFailed);
        }
        if address.host_str() == Some("accounts.google.com") {
            // Otherwise Google may leave out what renews the token.
            address
                .query_pairs_mut()
                .append_pair("access_type", "offline")
                .append_pair("prompt", "consent");
        }
        Ok(Self {
            url: address.into(),
            state,
            listener,
        })
    }

    /// Waits until the page of the service sends the browser back here.
    pub async fn finish(mut self) -> Result<()> {
        let OAuthState::Session(session) = &mut self.state else {
            return Err(ServiceError::SignInFailed);
        };
        loop {
            let accepted = self.listener.accept().await;
            let (mut stream, _) = accepted.map_err(|_| ServiceError::SignInFailed)?;
            let Ok(Some(path)) = timeout(READ, asked(&mut stream)).await else {
                continue;
            };
            if !path.starts_with("/callback?") {
                answer(&mut stream, "404 Not Found", "").await;
                continue;
            }
            let result = session
                .handle_callback_url(&format!("http://127.0.0.1{path}"))
                .await;
            let text = if result.is_ok() {
                "Đã kết nối. Bạn có thể đóng trang này và quay lại Fuku.<br>Connected. You can close this page and go back to Fuku."
            } else {
                "Chưa kết nối được. Hãy quay lại Fuku và thử lại.<br>Not connected. Go back to Fuku and try again."
            };
            answer(&mut stream, "200 OK", text).await;
            return match result {
                Ok(_) => Ok(()),
                Err(AuthError::CredentialStoreError(text)) => Err(ServiceError::Vault(text)),
                Err(_) => Err(ServiceError::SignInFailed),
            };
        }
    }
}

/// The address that the browser asks for.
async fn asked(stream: &mut TcpStream) -> Option<String> {
    let mut request = Vec::new();
    let mut part = [0; 2048];
    while !request.windows(4).any(|end| end == b"\r\n\r\n") {
        let read = stream.read(&mut part).await.ok()?;
        if read == 0 || request.len() > LONGEST {
            return None;
        }
        request.extend_from_slice(&part[..read]);
    }
    let text = String::from_utf8_lossy(&request);
    let mut words = text.lines().next()?.split(' ');
    (words.next()? == "GET").then(|| words.next().map(String::from))?
}

async fn answer(stream: &mut TcpStream, status: &str, text: &str) {
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Fuku</title><body style=\"font:18px system-ui;display:grid;place-items:center;height:90vh\"><p>{text}</p>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}
