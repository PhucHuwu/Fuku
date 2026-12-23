//! Keeps the words that a document cites, to notice when a source changes after the document was written.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{Citation, Files, documents::CITATION};

/// What a source said when the document was written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    #[serde(flatten)]
    pub place: Citation,
    pub text: String,
}

/// A source that is no longer what it was.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outdated {
    #[serde(flatten)]
    pub source: Source,
    pub now: Now,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Now {
    /// The same words are at another place of the file.
    Moved {
        first: usize,
        last: usize,
    },
    Changed {
        text: String,
    },
    /// The file is gone or cannot be read.
    Missing,
}

/// The cited words, with single spaces.
fn words(files: &Files, Citation { path, first, last }: &Citation) -> Option<String> {
    let reading = files.read(path).ok()?;
    let passages = reading.passages.get(first.checked_sub(1)?..*last)?;
    Some(joined(passages.iter().map(|passage| &passage.text[..])))
}

fn joined<'a>(texts: impl Iterator<Item = &'a str>) -> String {
    let words: Vec<_> = texts.flat_map(str::split_whitespace).collect();
    words.join(" ")
}

/// Notes what the sources of a text say. Where a line is the same as `before`, it still stands for what its sources
/// said at that time.
pub fn record(text: &str, files: &Files, before: Option<(&str, &[Source])>) -> Vec<Source> {
    let (old, known) = before.unwrap_or_default();
    let old: HashSet<&str> = old.lines().collect();
    // Whether all lines with this citation are old ones.
    let mut cited: BTreeMap<Citation, bool> = BTreeMap::new();
    for line in text.lines() {
        for found in CITATION.captures_iter(line) {
            let same = cited.entry(Citation::from(&found)).or_insert(true);
            *same &= old.contains(line);
        }
    }
    let source = |(place, same): (Citation, bool)| {
        let earlier = known.iter().find(|source| same && source.place == place);
        let text = match earlier {
            Some(source) => source.text.clone(),
            None => words(files, &place)?,
        };
        Some(Source { place, text })
    };
    cited.into_iter().filter_map(source).collect()
}

pub fn outdated(sources: Vec<Source>, files: &Files) -> Vec<Outdated> {
    let look = |source: Source| {
        let now = now(&source, files)?;
        Some(Outdated { source, now })
    };
    sources.into_iter().filter_map(look).collect()
}

fn now(Source { place, text }: &Source, files: &Files) -> Option<Now> {
    let Ok(reading) = files.read(&place.path) else {
        return Some(Now::Missing);
    };
    let current = words(files, place);
    if current.as_ref() == Some(text) {
        return None;
    }
    let length = place.last + 1 - place.first;
    let mut same: Vec<usize> = Vec::new();
    // An empty line says nothing, so it cannot be found again.
    if !text.is_empty() && !reading.picture {
        let passages = reading.passages.windows(length).enumerate();
        let fits = passages.filter(|(_, passages)| {
            text.starts_with(&joined(std::iter::once(&passages[0].text[..])))
                && joined(passages.iter().map(|passage| &passage.text[..])) == *text
        });
        same = fits.map(|(index, _)| index + 1).collect();
    }
    let nearest = same
        .into_iter()
        .min_by_key(|first| first.abs_diff(place.first));
    Some(match nearest {
        Some(first) => Now::Moved {
            first,
            last: first + length - 1,
        },
        None => Now::Changed {
            text: current.unwrap_or_default(),
        },
    })
}

/// The text with the new places of sources that have moved.
pub fn follow(text: &str, outdated: &[Outdated]) -> String {
    let replaced = CITATION.replace_all(text, |found: &regex::Captures| {
        let place = Citation::from(found);
        let moved = outdated.iter().find(|one| one.source.place == place);
        match moved.map(|one| &one.now) {
            Some(Now::Moved { first, last }) if first == last => {
                format!("[[{}:{first}]]", place.path)
            }
            Some(Now::Moved { first, last }) => format!("[[{}:{first}-{last}]]", place.path),
            _ => found[0].into(),
        }
    });
    replaced.into()
}
