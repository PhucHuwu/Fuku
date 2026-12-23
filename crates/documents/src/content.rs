//! Longer text is written the way people type it: one paragraph per line, "- " and "1. " for lists.

use std::sync::LazyLock;

use fuku_template::{BlockKind, ContentBlock};
use regex::{Captures, Regex};

/// Turns typed text into the paragraphs and lists of a template.
pub fn blocks(text: &str) -> Vec<ContentBlock> {
    static BULLET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([ \t]*)[-*•+] +(.+)$").unwrap());
    static NUMBER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([ \t]*)(\d{1,3})[.)] +(.+)$").unwrap());
    let mut blocks: Vec<ContentBlock> = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let block = if let Some(item) = BULLET.captures(line) {
            ContentBlock::new(BlockKind::Bullet, level(&item), item[2].trim())
        } else if let Some(item) = NUMBER.captures(line) {
            let mut block = ContentBlock::new(BlockKind::Number, level(&item), item[3].trim());
            // Number 1 opens a new list.
            block.restart = &item[2] == "1";
            block
        } else {
            ContentBlock::text(line.trim())
        };
        blocks.push(block);
    }
    blocks
}

fn level(item: &Captures) -> usize {
    let indent: usize = item[1]
        .chars()
        .map(|char| if char == '\t' { 4 } else { 1 })
        .sum();
    (indent / 2).min(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_lists_become_real_lists() {
        let found = blocks("Mở đầu\n\n1. Một\n  - Nhỏ\n2) Hai\n- Gạch\n2026 là năm nay\n");
        let look: Vec<_> = found
            .iter()
            .map(|block| (block.kind, block.level, block.restart, block.text.as_str()))
            .collect();
        assert_eq!(
            look,
            [
                (BlockKind::Text, 0, false, "Mở đầu"),
                (BlockKind::Number, 0, true, "Một"),
                (BlockKind::Bullet, 1, false, "Nhỏ"),
                (BlockKind::Number, 0, false, "Hai"),
                (BlockKind::Bullet, 0, false, "Gạch"),
                (BlockKind::Text, 0, false, "2026 là năm nay"),
            ]
        );
    }
}
