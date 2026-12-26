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
        out.push_str("Not passed.\n");
        list(&mut out, "Errors to correct", &errors);
        list(&mut out, "Warnings", &warnings);
        counts(&mut out, result);
        return Err(out);
    }
    out.push_str("Passed: with the old content filled in, it is the same as the original.\n");
    counts(&mut out, result);
    list(
        &mut out,
        "Warnings, to correct only if a label is really wrong",
        &warnings,
    );
    let mut seen = HashSet::new();
    let kept: Vec<_> = result
        .kept
        .iter()
        .filter(|kept| seen.insert(&kept.text))
        .collect();
    out.push_str("Text that stays as it is in every new document:\n");
    for kept in kept.iter().take(MOST_KEPT) {
        let text = kept.text.replace('\n', crate::outline::LINE_BREAK);
        let start: String = text.chars().take(LONGEST_KEPT).collect();
        let more = if start.len() < text.len() { "…" } else { "" };
        let _ = writeln!(out, "- {}: {start}{more}", kept.id);
    }
    if kept.len() > MOST_KEPT {
        let _ = writeln!(out, "- and {} more", kept.len() - MOST_KEPT);
    }
    out.push_str("If content of the old project is still in it, correct the labels and save again. Otherwise stop.");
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
        let _ = writeln!(out, "- and {} more", issues.len() - MOST_ISSUES);
    }
}

fn counts(out: &mut String, result: &CheckResult) {
    if result.counts.is_empty() {
        return;
    }
    let counts = result.counts.iter();
    let counts: Vec<String> = counts
        .map(|(name, count)| format!("{name} {count} times"))
        .collect();
    let _ = writeln!(out, "Repetitions found: {}.", counts.join(", "));
}
