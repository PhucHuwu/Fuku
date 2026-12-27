use thiserror::Error;

use crate::Engine;

pub type Result<T, E = EngineError> = std::result::Result<T, E>;

/// A failure whose message can be shown to the user as is.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EngineError {
    #[error("Chưa tìm thấy {0} trên máy này.")]
    NotInstalled(Engine),
    #[error("Bạn chưa đăng nhập {0}. Hãy vào Kết nối AI để đăng nhập.")]
    NotSignedIn(Engine),
    #[error("{engine} không dùng được provider kiểu {protocol}, chỉ dùng được {usable}.")]
    WrongProtocol {
        engine: Engine,
        protocol: &'static str,
        usable: String,
    },
    #[error("Provider không chấp nhận tài khoản hoặc API key này.")]
    Rejected,
    #[error("Tài khoản AI đã hết lượt dùng hoặc đang bị giới hạn. Hãy thử lại sau.")]
    LimitReached,
    #[error("Provider đang quá tải hoặc gặp sự cố. Hãy thử lại sau.")]
    Unavailable,
    #[error("Không kết nối được tới provider. Hãy kiểm tra mạng và base URL.")]
    Unreachable,
    #[error(
        "Đã kết nối, nhưng model này không dùng được công cụ của Fuku. Hãy chọn model khác mạnh hơn."
    )]
    NoTools,
    #[error(
        "Cuộc trò chuyện đã dài quá mức model này nhớ được. Hãy bấm Thử lại, AI sẽ đi tiếp từ phần gần nhất."
    )]
    TooLong,
    #[error("Đăng nhập chưa thành công. Hãy thử lại.")]
    SignInFailed,
    #[error("Đăng nhập chưa thành công. Hãy thử lại. Chi tiết: {0}")]
    SignInStopped(String),
    #[error(
        "OpenAI không cho tài khoản này dùng ChatGPT trong ứng dụng khác. Thường là do tài khoản miễn phí hoặc gói đã hết hạn: cách này cần gói Plus hoặc Pro. Hãy xem lại gói ở chatgpt.com, đăng nhập bằng tài khoản có gói, hoặc dùng cách kết nối khác bên dưới."
    )]
    PlanRefused,
    #[error(
        "Chưa cài được {engine}. Hãy kiểm tra mạng rồi thử lại, vì mạng công ty có thể chặn trang tải. Chi tiết: {detail}"
    )]
    NotInstallable { engine: Engine, detail: String },
    #[error(
        "Chưa cài được {engine} vì file cài đang bị một chương trình khác giữ, thường là một lần cài khác chưa xong hoặc phần mềm diệt virus đang quét. Hãy đóng các cửa sổ PowerShell đang cài {engine}, đợi vài phút rồi thử lại. Vẫn không được thì khởi động lại máy. Chi tiết: {detail}"
    )]
    InstallerHeld { engine: Engine, detail: String },
    #[error(
        "OpenCode hiện không có model miễn phí nào, hoặc mạng này chặn opencode.ai. Hãy thử lại sau hoặc dùng cách kết nối khác."
    )]
    NoFreeModels,
    #[error(
        "OpenCode từ chối yêu cầu này. Model miễn phí của họ nay chỉ dùng được trong chính ứng dụng OpenCode, nên đổi model hay đợi thêm cũng không giúp được. Hãy nối AI khác trong Kết nối AI."
    )]
    FreeRefused,
    #[error("{engine} gặp lỗi: {detail}")]
    Failed { engine: Engine, detail: String },
}

impl EngineError {
    /// Turns the error text of an engine into something a non-technical user can act on.
    pub(crate) fn explain(engine: Engine, text: &str) -> Self {
        let lower = text.to_lowercase();
        let says = |phrases: &[&str]| phrases.iter().any(|phrase| lower.contains(phrase));
        if says(&[
            "not logged in",
            "/login",
            "authentication required",
            "no models are available",
        ]) {
            return Self::NotSignedIn(engine);
        }
        if says(&[
            "prompt is too long",
            "input is too long",
            "context_length_exceeded",
            "maximum context length",
            "context window",
            "context length",
        ]) {
            return Self::TooLong;
        }
        let status = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .find_map(|word| Self::from_status(word.parse().ok()?));
        if let Some(error) = status {
            error
        } else if says(&["rate limit", "usage limit", "hit your limit", "quota"]) {
            Self::LimitReached
        } else if says(&["overloaded"]) {
            Self::Unavailable
        } else if says(&[
            "econnrefused",
            "enotfound",
            "error sending request",
            "unable to connect",
            "waiting for network",
        ]) {
            Self::Unreachable
        } else {
            let text = text.trim();
            Self::Failed {
                engine,
                detail: if text.is_empty() {
                    "không rõ nguyên nhân"
                } else {
                    text
                }
                .into(),
            }
        }
    }

    /// Reads an HTTP status.
    pub(crate) fn from_status(status: u64) -> Option<Self> {
        match status {
            401 | 403 => Some(Self::Rejected),
            429 => Some(Self::LimitReached),
            500..600 => Some(Self::Unavailable),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_messages_seen_from_engines() {
        for (text, expected) in [
            (
                "Error: Not logged in. Run `codex login` or set CODEX_API_KEY.",
                EngineError::NotSignedIn(Engine::Codex),
            ),
            (
                "Invalid API key · Please run /login",
                EngineError::NotSignedIn(Engine::Codex),
            ),
            (
                "Authentication required: provider authentication required: {}",
                EngineError::NotSignedIn(Engine::Codex),
            ),
            (
                "unexpected status 401 Unauthorized: invalid x-api-key, url: http://127.0.0.1:41637/v1/responses",
                EngineError::Rejected,
            ),
            (
                "exceeded retry limit, last status: 429 Too Many Requests. Try again at 2026-12-23 03:05:17 UTC.",
                EngineError::LimitReached,
            ),
            (
                "You've hit your limit · resets 3pm",
                EngineError::LimitReached,
            ),
            ("API Error: 529 Overloaded", EngineError::Unavailable),
            (
                "This model's maximum context length is 8192 tokens. However, your messages resulted in 9000 tokens.",
                EngineError::TooLong,
            ),
            (
                "Reconnecting... waiting for network (Connection failed: error sending request)",
                EngineError::Unreachable,
            ),
            (
                "ECONNREFUSED: Unable to connect. Is the computer able to access the url?",
                EngineError::Unreachable,
            ),
            (
                "API Error: 400 model: unknown-model",
                EngineError::Failed {
                    engine: Engine::Codex,
                    detail: "API Error: 400 model: unknown-model".into(),
                },
            ),
        ] {
            assert_eq!(
                EngineError::explain(Engine::Codex, text),
                expected,
                "{text}"
            );
        }
    }
}
