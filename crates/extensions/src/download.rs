//! Fetches files that the user has asked for.

use std::{sync::LazyLock, time::Duration};

use fuku_workspace::Result;
use reqwest::StatusCode;

const TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .https_only(!cfg!(test))
        .user_agent("Fuku")
        .build()
        .unwrap_or_default()
});

/// GitHub asks to come back later when much is fetched at once.
const TRIES: u32 = 3;

pub(crate) async fn fetch(url: &str, largest: usize) -> Result<Vec<u8>> {
    let failed = |_| "Không tải được từ GitHub. Hãy kiểm tra mạng rồi thử lại.";
    let mut tries = 1;
    let mut response = loop {
        let response = HTTP.get(url).send().await.map_err(failed)?;
        let status = response.status();
        let later = status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
        if !later || tries == TRIES {
            break response;
        }
        tokio::time::sleep(Duration::from_secs(tries.into())).await;
        tries += 1;
    };
    if response.status() == StatusCode::NOT_FOUND {
        return Err(
            "Không tìm thấy trên GitHub. Địa chỉ có thể sai, hoặc kho không công khai.".into(),
        );
    }
    if !response.status().is_success() {
        return Err("GitHub đang từ chối. Hãy thử lại sau ít phút.".into());
    }
    let mut data = Vec::new();
    while let Some(part) = response.chunk().await.map_err(failed)? {
        data.extend_from_slice(&part);
        if data.len() > largest {
            return Err(format!("File quá lớn (tối đa {} MB).", largest >> 20));
        }
    }
    Ok(data)
}
