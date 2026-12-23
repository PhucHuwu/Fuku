//! Tells the agent what the self-check found.

use std::{collections::HashSet, fmt::Write};

use fuku_template::{CheckResult, Issue};

const MOST_ISSUES: usize = 25;
const MOST_KEPT: usize = 250;
const LONGEST_KEPT: usize = 160;

/// `Err` when the labels have to be corrected.
pub fn feedback(result: &CheckResult) -> Result<String, String> {
    let (errors, warnings): (Vec<&Issue>, Vec<&Issue>) =
        result.issues.iter().partition(|issue| issue.is_error());
    let mut out = String::new();
    if result.success.is_none() {
        out.push_str("Chưa đạt.\n");
        list(&mut out, "Lỗi phải sửa", &errors);
        list(&mut out, "Cảnh báo", &warnings);
        counts(&mut out, result);
        return Err(out);
    }
    out.push_str("Đã đạt: điền lại nội dung cũ thì giống bản gốc.\n");
    counts(&mut out, result);
    list(
        &mut out,
        "Cảnh báo, chỉ sửa nếu đúng là nhãn sai",
        &warnings,
    );
    let mut seen = HashSet::new();
    let kept: Vec<_> = result
        .kept
        .iter()
        .filter(|kept| seen.insert(&kept.text))
        .collect();
    out.push_str("Chữ sẽ giữ nguyên trong mọi tài liệu mới:\n");
    for kept in kept.iter().take(MOST_KEPT) {
        let text = kept.text.replace('\n', crate::outline::LINE_BREAK);
        let start: String = text.chars().take(LONGEST_KEPT).collect();
        let more = if start.len() < text.len() { "…" } else { "" };
        let _ = writeln!(out, "- {}: {start}{more}", kept.id);
    }
    if kept.len() > MOST_KEPT {
        let _ = writeln!(out, "- và {} chỗ khác", kept.len() - MOST_KEPT);
    }
    out.push_str("Nếu trong đó còn nội dung riêng của dự án cũ, hãy sửa nhãn và lưu lại. Nếu không, hãy kết thúc.");
    Ok(out)
}

fn list(out: &mut String, title: &str, issues: &[&Issue]) {
    if issues.is_empty() {
        return;
    }
    let _ = writeln!(out, "{title}:");
    for issue in issues.iter().take(MOST_ISSUES) {
        let _ = writeln!(out, "- {}", issue.message);
    }
    if issues.len() > MOST_ISSUES {
        let _ = writeln!(out, "- và {} mục khác", issues.len() - MOST_ISSUES);
    }
}

fn counts(out: &mut String, result: &CheckResult) {
    if result.counts.is_empty() {
        return;
    }
    let counts = result.counts.iter();
    let counts: Vec<String> = counts
        .map(|(name, count)| format!("{name} {count} lần"))
        .collect();
    let _ = writeln!(out, "Số lần lặp tìm thấy: {}.", counts.join(", "));
}
