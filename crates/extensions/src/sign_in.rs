//! Signing in to a service on its own page. Fuku never sees the password.

use std::{net::Ipv4Addr, sync::Arc, time::Duration};

use rmcp::transport::auth::{
    AuthError, AuthorizationManager, AuthorizationRequest, CredentialStore, OAuthState,
    StoredCredentials,
};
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

/// Waits for the user to sign in. Dropping it cancels.
pub struct SignIn {
    /// The page to open.
    pub url: String,
    state: OAuthState,
    listener: TcpListener,
}

impl SignIn {
    pub async fn start(url: &str, vault: Arc<dyn Vault>) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
        let listener = listener.map_err(|_| ServiceError::SignInFailed)?;
        let port = listener
            .local_addr()
            .map_err(|_| ServiceError::SignInFailed)?;
        let mut manager = AuthorizationManager::new(url).await.map_err(explain)?;
        manager.set_credential_store(Store(vault));
        let mut state = OAuthState::Unauthorized(manager);
        let back = format!("http://127.0.0.1:{}/callback", port.port());
        let request = AuthorizationRequest::new(back)
            .with_client_name("Fuku")
            .with_application_type("native");
        state.start_authorization(request).await.map_err(explain)?;
        let OAuthState::Session(session) = &state else {
            return Err(ServiceError::SignInFailed);
        };
        let page = session.get_authorization_url().to_string();
        // It is opened with the program that the system has for such an address.
        let address = reqwest::Url::parse(&page).map_err(|_| ServiceError::SignInFailed)?;
        let local = matches!(address.host_str(), Some("127.0.0.1" | "localhost"));
        if address.scheme() != "https" && !(local && address.scheme() == "http") {
            return Err(ServiceError::SignInFailed);
        }
        Ok(Self {
            url: page,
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
                "Đã kết nối. Bạn có thể đóng trang này và quay lại Fuku."
            } else {
                "Chưa kết nối được. Hãy quay lại Fuku và thử lại."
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
