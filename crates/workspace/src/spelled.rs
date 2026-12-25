//! Finds words of a document that somebody saw in another form: in Word, on a page, or in a table. Signs and spaces
//! differ from one to the other, so only letters and digits count.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;
use unicode_normalization::UnicodeNormalization as _;

pub(crate) fn letters(text: &str) -> String {
    let letters = text.nfc().filter(|char| char.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// What stands between the letters without being read: citations, line breaks, numbers of lists, and the text of drawings.
static UNREAD: LazyLock<Regex> = LazyLock::new(|| {
    let citation = r"\[\[[^\[\]\n]+?:\d+(?:\s*[-–]\s*\d+)?\]\]";
    let number = r"^[ \t]*\d{1,9}[.)][ \t]";
    let drawing = r"^[ \t]*```.*?(?:^[ \t]*```[ \t]*$|\z)";
    Regex::new(&format!(r"(?ms){citation}|<br\s*/?>|{number}|{drawing}")).unwrap()
});

/// The letters of a text, with the place of each.
pub(crate) struct Spelled<'a> {
    text: &'a str,
    letters: String,
    /// For each byte of `letters`.
    places: Vec<usize>,
}

impl<'a> Spelled<'a> {
    pub fn new(text: &'a str) -> Self {
        let (mut letters, mut places) = (String::new(), Vec::new());
        let mut unread = UNREAD.find_iter(text).peekable();
        for (place, char) in text.char_indices() {
            while unread.next_if(|part| part.end() <= place).is_some() {}
            if !char.is_alphanumeric() || unread.peek().is_some_and(|part| part.start() <= place) {
                continue;
            }
            for char in char.to_lowercase() {
                letters.push(char);
                places.resize(letters.len(), place);
            }
        }
        Self {
            text,
            letters,
            places,
        }
    }

    pub fn letters(&self) -> &str {
        &self.letters
    }

    /// From the first letter to the end of the last one, by their numbers.
    pub fn range(&self, letters: Range<usize>) -> Range<usize> {
        let last = self.places[letters.end - 1];
        let end = self.text[last..].chars().next().map_or(0, char::len_utf8);
        self.places[letters.start]..last + end
    }

    /// Where words stand, by the numbers of their letters.
    pub fn all(&self, words: &str) -> Vec<Range<usize>> {
        let wanted = letters(words);
        if wanted.is_empty() {
            return Vec::new();
        }
        let found = self.letters.match_indices(&wanted);
        found.map(|(at, _)| at..at + wanted.len()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_whatever_stands_in_between() {
        let text = "# Đặt lịch\n\n1. Hủy trước **24 giờ** [[a.ts:12-15]], báo\n2. Lễ tân<br>gọi lại\n\n```usecase\nA: Hủy\n```\n\n| Hủy | 24 |\n";
        let spelled = Spelled::new(text);
        let first = |words: &str| spelled.all(words).into_iter().next();
        let found = |words: &str| first(words).map(|place| &text[spelled.range(place)]);
        assert_eq!(found("HỦY TRƯỚC 24 giờ"), Some("Hủy trước **24 giờ"));
        assert_eq!(
            found("24 giờ, báo lễ tân"),
            Some("24 giờ** [[a.ts:12-15]], báo\n2. Lễ tân")
        );
        assert_eq!(
            found("tân gọi lại hủy 24."),
            Some("tân<br>gọi lại\n\n```usecase\nA: Hủy\n```\n\n| Hủy | 24")
        );
        // Typed on a Mac, with accents of their own.
        assert_eq!(found("Le\u{302}\u{303} ta\u{302}n"), Some("Lễ tân"));
        assert_eq!((found("usecase"), found(" – ")), (None, None));
        assert_eq!(spelled.all("hủy").len(), 2);
    }
}
