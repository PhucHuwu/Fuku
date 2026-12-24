//! Looks whether there is a newer version of Fuku.

use std::time::Duration;

use reqwest::{Client, StatusCode, header::ACCEPT};
use semver::Version;
use serde::{Deserialize, Serialize};

const LATEST: &str = "https://api.github.com/repos/PhucHuwu/Fuku/releases/latest";
const TIMEOUT: Duration = Duration::from_secs(20);
/// What is new in this version. A release begins with it, see `release.yml`.
pub const NEWS: &str = include_str!("../news.md");

/// A version of Fuku that is newer than this one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Release {
    version: String,
    /// What is new in it, in Markdown.
    news: String,
}

/// A release as GitHub describes it.
#[derive(Deserialize)]
struct Published {
    tag_name: String,
    body: Option<String>,
}

pub async fn newer(own: &Version) -> Result<Option<Release>, String> {
    // Tests have an address of their own.
    let address = std::env::var("FUKU_RELEASES").unwrap_or_else(|_| LATEST.into());
    ask(&address, own).await
}

/// The request tells GitHub nothing but the version of Fuku.
async fn ask(address: &str, own: &Version) -> Result<Option<Release>, String> {
    let failed = |_| "Không hỏi được GitHub. Hãy kiểm tra mạng rồi thử lại.";
    let client = Client::builder()
        .timeout(TIMEOUT)
        .user_agent(format!("Fuku/{own}"))
        .build()
        .map_err(failed)?;
    let request = client
        .get(address)
        .header(ACCEPT, "application/vnd.github+json");
    let response = request.send().await.map_err(failed)?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err("GitHub đang từ chối. Hãy thử lại sau một giờ.".into());
    }
    let published: Published = response.json().await.map_err(failed)?;
    let version = published.tag_name.trim_start_matches('v');
    let newer = Version::parse(version).is_ok_and(|version| version > *own);
    Ok(newer.then(|| Release {
        version: version.into(),
        news: news(&published.body.unwrap_or_default()),
    }))
}

/// What is new, without its heading and what comes after it, such as how to install Fuku.
pub fn news(text: &str) -> String {
    let title = NEWS.lines().next().unwrap_or_default();
    let lines = text.lines().skip_while(|line| *line != title).skip(1);
    let lines = lines.take_while(|line| !line.starts_with("## "));
    lines.collect::<Vec<_>>().join("\n").trim().into()
}

#[cfg(test)]
mod tests {
    use axum::{Router, http::HeaderMap, routing::get};
    use serde_json::json;

    use super::*;

    async fn serve(answer: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, answer).await.unwrap() });
        format!("http://{address}/latest")
    }

    #[tokio::test]
    async fn a_newer_version_is_found_with_its_news() {
        let answer = |headers: HeaderMap| async move {
            assert_eq!(headers["user-agent"], "Fuku/0.1.1");
            let body = format!("{NEWS}\r\n## Cài đặt trên Windows\r\n\r\nTải file.");
            json!({ "tag_name": "v0.1.2", "body": body }).to_string()
        };
        let address = serve(Router::new().route("/latest", get(answer))).await;
        let found = ask(&address, &Version::new(0, 1, 1)).await.unwrap();
        let expected = Release {
            version: "0.1.2".into(),
            news: news(NEWS),
        };
        assert_eq!(found, Some(expected));
        assert!(!news(NEWS).is_empty() && !news(NEWS).contains('#'));
    }

    #[tokio::test]
    async fn an_older_version_or_none_is_no_news() {
        let answer = || async { json!({ "tag_name": "v0.1.0", "body": null }).to_string() };
        let address = serve(Router::new().route("/latest", get(answer))).await;
        assert_eq!(ask(&address, &Version::new(0, 1, 0)).await, Ok(None));
        assert_eq!(ask(&address, &Version::new(0, 2, 0)).await, Ok(None));
        // Nothing has been published.
        let nothing = address.replace("latest", "nothing");
        assert_eq!(ask(&nothing, &Version::new(0, 1, 0)).await, Ok(None));
        assert!(
            ask("http://127.0.0.1:1", &Version::new(0, 1, 0))
                .await
                .is_err()
        );
    }
}
