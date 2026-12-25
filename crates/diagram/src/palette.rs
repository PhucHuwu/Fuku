//! Colours that tell things apart. They were checked for people who see red and green alike.

use crate::{canvas::INK, lines::same};

/// For one thing after the other, always in this order: neighbours differ the most.
pub const SERIES: [&str; 8] = [
    "#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647",
];
/// For what only stands beside the thing that matters.
pub const QUIET: &str = "#c0c7d2";
/// For what is left over.
const REST: &str = "#98a2b3";

/// Colours that people expect, by the words that ask for them.
const STATES: [(&str, &[&str]); 4] = [
    (
        "#008a17",
        &[
            "pass",
            "passed",
            "đạt",
            "thành công",
            "hoàn thành",
            "đã xong",
            "xong",
            "done",
        ],
    ),
    (
        "#ec4647",
        &["fail", "failed", "không đạt", "thất bại", "trễ", "trễ hạn"],
    ),
    (
        "#f2a600",
        &[
            "blocked",
            "block",
            "bị chặn",
            "tạm dừng",
            "đang làm",
            "in progress",
            "retest",
        ],
    ),
    (
        REST,
        &[
            "not run",
            "chưa chạy",
            "chưa test",
            "chưa làm",
            "skipped",
            "skip",
            "bỏ qua",
            "to do",
        ],
    ),
];

/// From what cannot wait to what hardly matters.
const LEVELS: [&[&str]; 6] = [
    &["blocker"],
    &[
        "critical",
        "nghiêm trọng",
        "rất nghiêm trọng",
        "rất cao",
        "khẩn cấp",
    ],
    &["major", "high", "cao", "nặng"],
    &["medium", "normal", "trung bình", "vừa"],
    &["minor", "low", "thấp", "nhẹ"],
    &["trivial", "cosmetic", "rất thấp", "rất nhẹ"],
];
const HEAT: [&str; 5] = ["#9f1d1d", "#e2562c", "#f2a600", REST, "#d0d5dd"];

/// Whether a name is one of these words, on its own or beside a translation in brackets.
fn is(name: &str, words: &[&str]) -> bool {
    let name = same(name);
    name.split(['(', ')', '/'])
        .any(|part| words.contains(&part.trim()))
}

/// A colour for each name: the one that it stands for, or one after the other.
pub fn colours(names: &[String]) -> Vec<&'static str> {
    states(names)
        .or_else(|| heat(names))
        .unwrap_or_else(|| in_order(names))
}

fn in_order(names: &[String]) -> Vec<&'static str> {
    let mut next = SERIES.iter().copied();
    names
        .iter()
        .map(
            |name| match is(name, &["khác", "còn lại", "other", "others"]) {
                true => REST,
                false => next.next().unwrap_or(REST),
            },
        )
        .collect()
}

/// None unless every name is a different state.
fn states(names: &[String]) -> Option<Vec<&'static str>> {
    let found = names.iter().map(|name| {
        let state = STATES.iter().find(|(_, words)| is(name, words));
        state.map(|(color, _)| *color)
    });
    let found: Vec<_> = found.collect::<Option<_>>()?;
    let different = (1..found.len()).all(|index| !found[..index].contains(&found[index]));
    (different && found.len() > 1).then_some(found)
}

/// None unless every name is a different level.
fn heat(names: &[String]) -> Option<Vec<&'static str>> {
    let level = |name: &String| LEVELS.iter().position(|words| is(name, words));
    let found: Vec<usize> = names.iter().map(level).collect::<Option<_>>()?;
    let mut order = found.clone();
    order.sort_unstable();
    order.dedup();
    let first = order.first()?.saturating_sub(1).min(2);
    let fits = order.len() == found.len() && found.len() > 1 && first + order.len() <= HEAT.len();
    let color = |level| HEAT[first + order.iter().position(|one| *one == level).unwrap_or(0)];
    fits.then(|| found.iter().map(|level| color(*level)).collect())
}

/// Letters that can be read on a colour.
pub fn ink_on(fill: &str) -> &'static str {
    let part = |at: usize| {
        let value = u8::from_str_radix(fill.get(at..at + 2).unwrap_or("ff"), 16).unwrap_or(255);
        let value = f32::from(value) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let light = 0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5);
    if 1.05 / (light + 0.05) >= 3.4 {
        "#ffffff"
    } else {
        INK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(names: &[&str]) -> Vec<&'static str> {
        colours(
            &names
                .iter()
                .map(|name| name.to_string())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn words_that_mean_something_have_their_colour() {
        assert_eq!(
            of(&["Pass", "Fail", "Chưa chạy"]),
            ["#008a17", "#ec4647", REST]
        );
        assert_eq!(of(&["Đạt (Pass)", "Không đạt"]), ["#008a17", "#ec4647"]);
        assert_eq!(
            of(&["Thấp", "Cao", "Nghiêm trọng", "Trung bình"]),
            [HEAT[3], HEAT[1], HEAT[0], HEAT[2]]
        );
        assert_eq!(
            of(&["Blocker", "Critical", "Major", "Minor", "Trivial"]),
            HEAT
        );
        assert_eq!(of(&["Cao", "Trung bình", "Thấp"]), HEAT[1..4]);
        // One of them is no state, and two of them say the same.
        assert_eq!(of(&["Pass", "Lỗi mới"]), SERIES[..2]);
        assert_eq!(of(&["Pass", "Đạt"]), SERIES[..2]);
        assert_eq!(of(&["Web", "Khác", "App"]), [SERIES[0], REST, SERIES[1]]);
    }

    #[test]
    fn letters_on_a_colour_can_be_read() {
        assert_eq!(ink_on("#257de0"), "#ffffff");
        assert_eq!(ink_on("#9f1d1d"), "#ffffff");
        assert_eq!(ink_on("#f2a600"), INK);
        assert_eq!(ink_on("#98a2b3"), INK);
    }
}
