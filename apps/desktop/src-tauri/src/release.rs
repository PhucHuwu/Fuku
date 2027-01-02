//! Looks whether there is a newer version of Fuku, and puts it in the place of this one.

use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use reqwest::{Client, StatusCode, header::ACCEPT};
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Url};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::preferences::Language;

const LATEST: &str = "https://api.github.com/repos/PhucHuwu/Fuku/releases/latest";
/// Tells where the packages for updates are, and how they are signed. `release.yml` makes it.
const PACKAGES: &str = "https://github.com/PhucHuwu/Fuku/releases/latest/download/latest.json";
const TIMEOUT: Duration = Duration::from_secs(20);
/// What is new in this version. A release begins with it, see `release.yml`.
pub const NEWS: &str = include_str!("../news.md");
/// A download that stands still for this long has failed.
const STANDSTILL: Duration = Duration::from_secs(60);
const TITLES: [(Language, &str); 2] = [
    (Language::Vi, "## Có gì mới"),
    (Language::En, "## What's new"),
];

/// A version of Fuku that is newer than this one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Release {
    version: String,
    /// What is new in it, in Markdown.
    news: String,
    /// Fuku can fetch and install it by itself.
    direct: bool,
}

/// A release as GitHub describes it.
#[derive(Deserialize)]
struct Published {
    tag_name: String,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// Tests have an address of their own.
fn of_test() -> Option<String> {
    std::env::var("FUKU_RELEASES").ok()
}

pub async fn newer(app: &AppHandle, language: Language) -> Result<Option<Release>, String> {
    let address = of_test().unwrap_or_else(|| LATEST.into());
    let found = ask(&address, &app.package_info().version, language).await?;
    Ok(found.map(|release| Release {
        direct: release.direct && knows_packages(app),
        ..release
    }))
}

/// Without a public key, no package could be checked.
fn knows_packages(app: &AppHandle) -> bool {
    let updater = app.config().plugins.0.get("updater");
    let key = updater.and_then(|updater| updater["pubkey"].as_str());
    key.is_some_and(|key| !key.is_empty())
}

/// The package of a newer version, from the download until Fuku starts again.
#[derive(Default)]
pub struct Renewal {
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    loading: AtomicBool,
}

/// How much of the package is there.
#[derive(Clone, Serialize)]
struct Loaded {
    done: u64,
    total: Option<u64>,
}

impl Renewal {
    /// Fetches the newest version and checks that it comes from the makers of Fuku. Nothing is installed yet.
    pub async fn fetch(&self, app: &AppHandle) -> Result<(), String> {
        if self.loading.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let fetched = package(app).await;
        self.loading.store(false, Ordering::SeqCst);
        let fetched = fetched.map_err(|error| {
            log::warn!("the newer version could not be fetched: {error}");
            "Không tải được bản mới. Hãy kiểm tra mạng rồi thử lại, hoặc tải từ trang tải."
        })?;
        let mut ready = self.ready.lock().unwrap_or_else(PoisonError::into_inner);
        *ready = Some(fetched.ok_or("Bạn đang dùng bản mới nhất.")?);
        Ok(())
    }

    /// Puts the new version in the place of this one. On Windows, the installer starts and Fuku ends here.
    pub fn install(&self) -> Result<(), String> {
        let ready = self.ready.lock().unwrap_or_else(PoisonError::into_inner);
        let (update, package) = ready.as_ref().ok_or("Chưa tải xong bản mới.")?;
        update.install(package).map_err(|error| {
            log::error!("the newer version could not be installed: {error}");
            "Không cài được bản mới. Hãy tải từ trang tải rồi tự cài.".into()
        })
    }
}

async fn package(app: &AppHandle) -> tauri_plugin_updater::Result<Option<(Update, Vec<u8>)>> {
    let address = of_test().map(|latest| format!("{latest}/download/latest.json"));
    let address = Url::parse(address.as_deref().unwrap_or(PACKAGES))?;
    let agent = format!("Fuku/{}", app.package_info().version);
    let updater = app
        .updater_builder()
        .endpoints(vec![address])?
        .configure_client(move |client| client.user_agent(&agent).read_timeout(STANDSTILL));
    // There is no package for Linux. Tests name the file that is to be replaced.
    #[cfg(all(debug_assertions, target_os = "linux"))]
    let updater = match std::env::var_os("FUKU_PROGRAM") {
        Some(program) => updater.executable_path(program),
        None => updater,
    };
    let Some(update) = updater.build()?.check().await? else {
        return Ok(None);
    };
    let (mut done, mut told) = (0, 0);
    let tell = |length: usize, total: Option<u64>| {
        done += length as u64;
        // Once per percent is enough.
        let percent = total.map_or(0, |total| done * 100 / total.max(1));
        if percent != told {
            told = percent;
            let _ = app.emit("renewal", Loaded { done, total });
        }
    };
    let package = update.download(tell, || {}).await?;
    Ok(Some((update, package)))
}

/// Lets a test sign packages with a key of its own. Releases only trust the one in `tauri.conf.json`.
#[cfg(any(debug_assertions, feature = "webdriver"))]
pub fn trust_test(config: &mut tauri::Config) {
    let updater = config.plugins.0.get_mut("updater");
    if let (Some(updater), Ok(key)) = (updater, std::env::var("FUKU_UPDATE_KEY")) {
        updater["pubkey"] = key.into();
        updater["dangerousInsecureTransportProtocol"] = true.into();
    }
}

/// The request tells GitHub nothing but the version of Fuku.
async fn ask(address: &str, own: &Version, language: Language) -> Result<Option<Release>, String> {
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
    let direct = published.assets.iter().any(|one| one.name == "latest.json");
    let newer = Version::parse(version).is_ok_and(|version| version > *own);
    Ok(newer.then(|| Release {
        version: version.into(),
        news: news(&published.body.unwrap_or_default(), language),
        direct,
    }))
}

/// What is new, without its heading and what comes after it, such as how to install Fuku.
/// Earlier releases only have it in Vietnamese.
pub fn news(text: &str, language: Language) -> String {
    let has = |title: &str| text.lines().any(|line| line == title);
    let own = TITLES.iter().find(|(one, _)| *one == language);
    let title = own.map(|(_, title)| *title).filter(|title| has(title));
    let title = title.unwrap_or(TITLES[0].1);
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
            let assets = [json!({ "name": "latest.json" })];
            json!({ "tag_name": "v0.1.2", "body": body, "assets": assets }).to_string()
        };
        let address = serve(Router::new().route("/latest", get(answer))).await;
        let found = ask(&address, &Version::new(0, 1, 1), Language::Vi)
            .await
            .unwrap();
        let expected = Release {
            version: "0.1.2".into(),
            news: news(NEWS, Language::Vi),
            direct: true,
        };
        assert_eq!(found, Some(expected));
        let (own, english) = (news(NEWS, Language::Vi), news(NEWS, Language::En));
        for news in [&own, &english] {
            assert!(!news.is_empty() && !news.contains('#'));
        }
        assert_ne!(own, english);
        // An earlier release.
        assert_eq!(news("## Có gì mới\n\n- A", Language::En), "- A");
    }

    #[tokio::test]
    async fn a_release_without_packages_has_to_be_fetched_by_hand() {
        let answer = || async { json!({ "tag_name": "v0.1.2", "body": null }).to_string() };
        let address = serve(Router::new().route("/latest", get(answer))).await;
        let found = ask(&address, &Version::new(0, 1, 1), Language::Vi).await;
        assert!(!found.unwrap().unwrap().direct);
    }

    #[tokio::test]
    async fn an_older_version_or_none_is_no_news() {
        let answer = || async { json!({ "tag_name": "v0.1.0", "body": null }).to_string() };
        let address = serve(Router::new().route("/latest", get(answer))).await;
        assert_eq!(
            ask(&address, &Version::new(0, 1, 0), Language::Vi).await,
            Ok(None)
        );
        assert_eq!(
            ask(&address, &Version::new(0, 2, 0), Language::Vi).await,
            Ok(None)
        );
        // Nothing has been published.
        let nothing = address.replace("latest", "nothing");
        assert_eq!(
            ask(&nothing, &Version::new(0, 1, 0), Language::Vi).await,
            Ok(None)
        );
        assert!(
            ask("http://127.0.0.1:1", &Version::new(0, 1, 0), Language::Vi)
                .await
                .is_err()
        );
    }
}
