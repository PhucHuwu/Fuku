//! Fonts from before Unicode. Their Vietnamese text turns into gibberish without the font.

use std::collections::BTreeSet;

pub fn is_old(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with(".vn") || name.starts_with("vni-")
}

pub fn warning(names: BTreeSet<String>) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let names = names.into_iter().take(3).collect::<Vec<_>>().join(", ");
    Some(format!(
        "File dùng font kiểu cũ ({names}). Chữ tiếng Việt có thể bị sai. Hãy chuyển sang font Unicode như Times New Roman trước khi dùng làm mẫu."
    ))
}
