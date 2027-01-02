//! What a change would touch, before anything is written: every place that names a requirement, or that says the same
//! words. Nothing here judges whether a place really has to change.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt::Write as _,
    sync::LazyLock,
};

use regex::Regex;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use super::{BREAK, Part, Place, Read, Subject, Writings, is_record, kind, main_part, numbers};
use crate::{
    Document, Project, Result,
    checks::ID,
    documents::SLIDES,
    files::fold,
    latex,
    markdown::{Block, parse, plain, without_sources},
    search::{Words, search},
};

const MOST_SUGGESTED: usize = 5;
/// How close to the best one a requirement has to be to be suggested as well.
const CLOSE: f64 = 0.4;
const LONGEST_REPORT: usize = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Requirement,
    Chapter,
    Diagram,
    /// A wireframe.
    Screen,
    Slide,
    Test,
    /// A file of the project, which Fuku does not change.
    File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tie {
    /// It is the requirement.
    Itself,
    /// It tells more about the requirement somewhere else.
    Detail,
    /// It names the requirement.
    Names,
    /// It has the words.
    Says,
    /// It names something that builds on the requirement.
    Through,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Ground {
    pub tie: Tie,
    /// The requirement, or the words.
    pub id: String,
    /// For `Through`, the requirement that `id` builds on.
    pub other: String,
}

/// A place that the change touches, or may touch.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Affected {
    #[serde(flatten)]
    pub about: Subject,
    pub sort: Sort,
    /// The chapter around a picture, to find it.
    pub within: String,
    /// Not only through something else.
    pub near: bool,
    pub why: Vec<Ground>,
    /// The line that names it.
    pub quote: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Impact {
    pub places: Vec<Affected>,
    /// Requirements that the change may be about, the likeliest one first.
    pub suggested: Vec<Subject>,
    /// Words of the change that the project has as well, such as "24 giờ".
    pub phrases: Vec<String>,
    /// All that can be named.
    pub requirements: Vec<Subject>,
}

/// Something that can be touched, with its words.
struct Spot {
    about: Subject,
    sort: Sort,
    within: String,
    text: String,
    named: BTreeSet<String>,
}

fn ids_in(text: &str) -> BTreeSet<String> {
    ID.find_iter(text).map(|id| id.as_str().into()).collect()
}

fn letters(text: &str) -> Vec<String> {
    let text = text.nfc().collect::<String>().to_lowercase();
    let words = text.split(|sign: char| !sign.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(Into::into).collect()
}

/// Two words at a time, as one syllable of Vietnamese says little.
fn pairs(text: &str) -> BTreeSet<String> {
    let lines = text.lines().map(letters);
    lines
        .flat_map(|words| {
            words
                .windows(2)
                .map(|two| two.join(" "))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The pictures that Fuku draws, each with the heading and the caption around it.
fn drawings(document: &Document, project: &Project) -> Vec<(&'static str, String, String, String)> {
    fn walk<'a>(blocks: &'a [Block], all: &mut Vec<&'a Block>) {
        for block in blocks {
            match block {
                Block::List { items, .. } | Block::Steps { items, .. } => {
                    items.iter().for_each(|item| walk(item, all));
                }
                Block::Quote(blocks) => walk(blocks, all),
                _ => all.push(block),
            }
        }
    }
    if document.latex() {
        let found = latex::diagrams(&document.text).into_iter();
        return found
            .map(|(kind, text)| (kind, text, String::new(), String::new()))
            .collect();
    }
    let parsed = parse(&document.text, &project.files);
    let mut all = Vec::new();
    walk(&parsed.blocks, &mut all);
    let (mut heading, mut found) = (String::new(), Vec::new());
    for (at, block) in all.iter().enumerate() {
        match block {
            Block::Heading(_, spans) => heading = plain(spans),
            Block::Diagram((kind, text)) => {
                let caption = match all.get(at + 1) {
                    Some(Block::Paragraph(spans)) => plain(spans),
                    _ => String::new(),
                };
                let caption = if caption.starts_with("Hình ") {
                    caption
                } else {
                    String::new()
                };
                found.push((*kind, text.clone(), heading.clone(), caption));
            }
            _ => {}
        }
    }
    found
}

/// "Đặt lịch khám" for a wireframe that begins with "Màn hình: Đặt lịch khám".
fn screen_of(text: &str) -> Option<&str> {
    let (name, value) = text.lines().next()?.split_once(':')?;
    let name = fold(name.trim());
    (name == "man hinh" || name == "screen").then(|| value.trim())
}

impl Read {
    /// Everything in a document that can be touched by itself. The rows of an id do not count for their chapter.
    fn spots(&self, all: &Writings, slides: bool) -> Vec<Spot> {
        let main = |part: &Part| {
            main_part(&self.parts, &part.id).is_some_and(|main| std::ptr::eq(main, part))
        };
        let rows = self.parts.iter();
        let rows = rows.filter(|part| !part.id.is_empty() && part.level == 0 && main(part));
        let rows: BTreeSet<&str> = rows.flat_map(|part| part.text.lines()).collect();
        let mut spots = Vec::new();
        for part in &self.parts {
            let chapter = part.id.is_empty();
            if !chapter && !main(part) {
                continue;
            }
            let lines = part.text.lines();
            let lines = lines.filter(|line| part.level == 0 && !chapter || !rows.contains(line));
            let text = lines.collect::<Vec<_>>().join("\n");
            if text.is_empty() {
                continue;
            }
            let known = all.places.get(&part.id);
            let sort = if slides {
                Sort::Slide
            } else if part.test {
                Sort::Test
            } else if chapter || is_record(&part.id) || known.is_none() {
                Sort::Chapter
            } else {
                Sort::Requirement
            };
            let mut named = ids_in(&text);
            if !chapter && part.level == 0 {
                // The groups and the section around a row.
                named.extend(part.named.iter().cloned());
            }
            named.remove(&part.id);
            spots.push(Spot {
                about: self.subject(part),
                sort,
                within: String::new(),
                text,
                named,
            });
        }
        spots
    }
}

impl Project {
    /// Everything that is written in documents of Fuku.
    fn spots(&self, all: &Writings) -> Vec<Spot> {
        let mut spots = Vec::new();
        for name in self.documents.list() {
            let slides = name.ends_with(SLIDES);
            if slides {
                let lines = self.lines_without_sources(&name, None);
                let versions = self.documents.history(&name);
                let read = Read::new(name.clone(), versions, &lines.unwrap_or_default());
                spots.extend(read.spots(all, true));
            } else if let Some(read) = all
                .reads
                .iter()
                .find(|read| !read.versions.is_empty() && read.name == name)
            {
                spots.extend(read.spots(all, false));
            }
            let Ok(mut document) = self.documents.load(&name, None) else {
                continue;
            };
            document.text = without_sources(&document.text);
            for (kind, text, heading, caption) in drawings(&document, self) {
                let named = ids_in(&text);
                let mut around = spots.iter_mut().filter(|one| one.about.document == name);
                // A slide is one place, with its picture.
                let slide = around.find(|one| slides && one.text.lines().next() == Some(&heading));
                if let Some(slide) = slide {
                    let _ = write!(slide.text, "\n{text}");
                    slide.named.extend(named);
                    continue;
                }
                let screen = screen_of(&text).filter(|_| kind == "wireframe");
                let names = [&caption[..], screen.unwrap_or_default(), &heading];
                let title = names.into_iter().find(|name| !name.is_empty());
                spots.push(Spot {
                    about: Subject {
                        id: String::new(),
                        name: title.unwrap_or_default().into(),
                        document: name.clone(),
                        place: None,
                    },
                    sort: match kind {
                        _ if slides => Sort::Slide,
                        "wireframe" => Sort::Screen,
                        _ => Sort::Diagram,
                    },
                    within: heading,
                    text,
                    named,
                });
            }
        }
        spots
    }

    /// What a change would touch: requirements that the user has named, and words such as "24 giờ". What is not there
    /// any more is left out.
    pub fn impact(&self, change: &str, named: &[String], words: &[String]) -> Impact {
        let all = Writings::new(self.read_all());
        let known = |id: &String| all.places.get(id).is_some_and(|at| all.requirement(*at));
        let named: BTreeSet<&str> = named
            .iter()
            .filter(|id| known(id))
            .map(|id| &id[..])
            .collect();
        let spots = self.spots(&all);
        let files = self.files.readable();
        let texts = || {
            let own = spots.iter().flat_map(|spot| spot.text.lines());
            let passages = files.iter().flat_map(|(_, reading)| &reading.passages);
            own.chain(passages.map(|passage| &passage.text[..]))
        };
        // Accents only count as long as something is found with them.
        let words: Vec<(&str, HashSet<&str>)> = { words.iter().map(|one| one.trim()) }
            .filter(|one| !one.is_empty())
            .map(|one| (one, whole(one, texts())))
            .collect();
        let builds: BTreeMap<&str, Vec<&str>> = spots
            .iter()
            .filter(|spot| spot.sort == Sort::Requirement && !named.contains(&spot.about.id[..]))
            .filter_map(|spot| {
                let on = spot.named.iter().map(|id| &id[..]);
                let on: Vec<&str> = on.filter(|id| named.contains(id)).collect();
                (!on.is_empty()).then_some((&spot.about.id[..], on))
            })
            .collect();

        let mut places = Vec::new();
        for spot in &spots {
            let id = &spot.about.id[..];
            let mut why = Vec::new();
            let mut because = |tie, id: &str, other: &str| {
                why.push(Ground {
                    tie,
                    id: id.into(),
                    other: other.into(),
                });
            };
            if named.contains(id) {
                let own = all
                    .places
                    .get(id)
                    .map(|place| all.reads[place.0].name.as_str());
                let itself = own == Some(&spot.about.document);
                because(if itself { Tie::Itself } else { Tie::Detail }, id, "");
            }
            let names: Vec<&str> = spot.named.iter().map(|id| &id[..]).collect();
            names
                .iter()
                .filter(|id| named.contains(*id))
                .for_each(|id| because(Tie::Names, id, ""));
            for (words, lines) in &words {
                if spot.text.lines().any(|line| lines.contains(&line)) {
                    because(Tie::Says, words, "");
                }
            }
            let near = !why.is_empty();
            if !near {
                for id in names {
                    for on in builds.get(id).into_iter().flatten() {
                        why.push(Ground {
                            tie: Tie::Through,
                            id: id.into(),
                            other: (*on).into(),
                        });
                    }
                }
            }
            if why.is_empty() {
                continue;
            }
            places.push(Affected {
                about: spot.about.clone(),
                sort: spot.sort,
                within: spot.within.clone(),
                near,
                quote: quote(&spot.text, &why, &words),
                why,
            });
        }
        for (path, reading) in &files {
            let passages = reading.passages.iter().map(|passage| &passage.text[..]);
            let ground = |text: &str| {
                let ids = ids_in(text);
                let ids = ids.into_iter().filter(|id| named.contains(&id[..]));
                let ids = ids.map(|id| (Tie::Names, id));
                let said = words
                    .iter()
                    .filter(|(_, lines)| text.lines().any(|line| lines.contains(&line)));
                let said = said.map(|(words, _)| (Tie::Says, words.to_string()));
                let ground = ids.chain(said);
                ground
                    .map(|(tie, id)| Ground {
                        tie,
                        id,
                        other: String::new(),
                    })
                    .collect::<Vec<_>>()
            };
            let found: Vec<(usize, &str, Vec<Ground>)> = passages
                .zip(1..)
                .map(|(text, place)| (place, text, ground(text)))
                .filter(|(_, _, why)| !why.is_empty())
                .collect();
            let Some((place, text, first)) = found.first() else {
                continue;
            };
            let why: BTreeSet<Ground> = found.iter().flat_map(|(_, _, why)| why.clone()).collect();
            places.push(Affected {
                about: Subject {
                    id: String::new(),
                    name: path.clone(),
                    document: path.clone(),
                    place: Some(*place),
                },
                sort: Sort::File,
                within: String::new(),
                near: true,
                quote: quote(text, first, &words),
                why: why.into_iter().collect(),
            });
        }
        places.sort_by_key(|one| {
            let itself = one.why.iter().any(|ground| ground.tie == Tie::Itself);
            (!itself, !one.near, one.sort)
        });

        let mut requirements: Vec<(&str, Place)> = all.requirements().collect();
        requirements.sort_by_key(|(id, place)| (place.0, kind(id), numbers(id)));
        let subject = |place: Place| all.reads[place.0].subject(all.part(place));
        Impact {
            places,
            suggested: suggested(change, &requirements, &all)
                .into_iter()
                .filter(|(id, _)| !named.contains(id))
                .map(|(_, place)| subject(place))
                .collect(),
            phrases: phrases(change)
                .into_iter()
                .filter(|one| !words.iter().any(|(known, _)| fold(known) == fold(one)))
                .filter(|one| !whole(one, texts()).is_empty())
                .collect(),
            requirements: requirements
                .into_iter()
                .map(|(_, place)| subject(place))
                .collect(),
        }
    }

    /// The same for the agent, in words.
    pub(crate) fn describe_impact(
        &self,
        change: &str,
        named: &[String],
        words: &[String],
    ) -> Result<String> {
        let found = self.impact(change, named, words);
        let known = |id: &&String| !found.requirements.iter().any(|one| one.id == **id);
        let unknown: Vec<&str> = named.iter().filter(known).map(|id| &id[..]).collect();
        if !unknown.is_empty() {
            return Err(format!(
                "No document describes {}. Use trace_project to see all IDs.",
                unknown.join(", ")
            ));
        }
        let mut text = String::new();
        if !found.suggested.is_empty() {
            text.push_str(
                "Requirements that share words with the change, and that you have not named:\n",
            );
            for Subject {
                id, name, document, ..
            } in &found.suggested
            {
                let _ = writeln!(text, "- {id} {name} ({document})");
            }
            text.push('\n');
        }
        if !found.phrases.is_empty() {
            let phrases = found.phrases.join("\", \"");
            let _ = writeln!(
                text,
                "Words of the change that the project has as well, and that you have not given: \"{phrases}\"\n"
            );
        }
        if found.places.is_empty() {
            text.push_str(if named.is_empty() && words.is_empty() {
                "Call this again with the IDs and the words that the change is about."
            } else {
                "No other place names these requirements or has these words."
            });
            return Ok(text);
        }
        let title = |near: bool| {
            if near {
                "Touched directly"
            } else {
                "Touched only through something else, mostly unchanged"
            }
        };
        for near in [true, false] {
            let places: Vec<&Affected> =
                found.places.iter().filter(|one| one.near == near).collect();
            if places.is_empty() {
                continue;
            }
            let _ = writeln!(text, "{} ({}):", title(near), places.len());
            for (at, one) in places.iter().enumerate() {
                if text.len() > LONGEST_REPORT {
                    let _ = writeln!(
                        text,
                        "- … and {} more. Ask about fewer requirements at once.",
                        places.len() - at
                    );
                    break;
                }
                let _ = writeln!(text, "{}", one.for_agent());
            }
            text.push('\n');
        }
        text.push_str("Fuku only compares IDs and words. Places that say the same in other words, source code and pictures without text are missing: look for them with search. Read a place before you say that it has to change.");
        Ok(text)
    }
}

impl Affected {
    fn for_agent(&self) -> String {
        let Subject {
            id,
            name,
            document,
            place,
        } = &self.about;
        let sort = match self.sort {
            Sort::Requirement => "requirement",
            Sort::Chapter => "chapter",
            Sort::Diagram => "diagram",
            Sort::Screen => "wireframe",
            Sort::Slide => "slide",
            Sort::Test => "test",
            Sort::File => "file of the project, which you cannot change",
        };
        let mut text = format!("- {id} {name} ({document}");
        if let Some(place) = place {
            let _ = write!(text, ":{place}");
        }
        let why: Vec<String> = self
            .why
            .iter()
            .map(|Ground { tie, id, other }| match tie {
                Tie::Itself => "the requirement itself".into(),
                Tie::Detail => format!("tells more about {id}"),
                Tie::Names => format!("names {id}"),
                Tie::Says => format!("says \"{id}\""),
                Tie::Through => format!("names {id}, which builds on {other}"),
            })
            .collect();
        let _ = write!(text, "), {sort}: {}", why.join("; "));
        if !self.quote.is_empty() {
            let _ = write!(text, " | {}", self.quote);
        }
        text.replacen("-  ", "- ", 1)
    }
}

/// The lines that have these words, and not only as a part of longer ones: "4 giờ" is not in "24 giờ".
fn whole<'a>(wanted: &str, lines: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
    let lines: Vec<&str> = lines.flat_map(str::lines).collect();
    let found = search(wanted, |words| {
        let lines = lines.iter().copied();
        lines.filter(|line| words.stand_in(line)).collect()
    });
    found.into_iter().collect()
}

/// Some of the first line that says or names one of these things. Of a row, only the cell. A bare id says nothing new.
fn quote(text: &str, why: &[Ground], words: &[(&str, HashSet<&str>)]) -> String {
    let said = why.iter().find(|one| one.tie == Tie::Says);
    let named = || {
        why.iter()
            .find(|one| matches!(one.tie, Tie::Names | Tie::Through))
    };
    let Some(Ground { tie, id, .. }) = said.or_else(named) else {
        return String::new();
    };
    let mut lines = text.lines();
    let line = if *tie == Tie::Says {
        let known = words.iter().find(|(known, _)| known == id);
        lines.find(|line| known.is_some_and(|(_, lines)| lines.contains(line)))
    } else {
        lines.find(|line| ids_in(line).contains(id))
    };
    let Some(line) = line else {
        return String::new();
    };
    let excerpt = |words: &Words| {
        let mut cells = line.split(" | ");
        let cell = cells.find(|cell| words.are_in(cell)).unwrap_or(line);
        vec![words.excerpt(&cell.replace(BREAK, " "))]
    };
    let found = search(id, excerpt).pop().unwrap_or_default();
    if found == *id {
        return String::new();
    }
    // Do not begin within a word.
    let rest = found
        .strip_prefix('…')
        .and_then(|rest| rest.split_once(' '));
    rest.map_or_else(|| found.clone(), |(_, rest)| format!("… {rest}"))
}

/// Requirements that share the most and the rarest words with the change. An id that the change names comes first.
fn suggested<'a>(
    change: &str,
    all: &[(&'a str, Place)],
    writings: &Writings,
) -> Vec<(&'a str, Place)> {
    let ids = ids_in(change);
    let plain = change.to_lowercase() == fold(change);
    let text = |text: &str| if plain { fold(text) } else { text.to_string() };
    let wanted = pairs(&text(change));
    let said: Vec<(BTreeSet<String>, BTreeSet<String>)> = all
        .iter()
        .map(|(_, place)| {
            let part = writings.part(*place);
            (pairs(&text(&part.name)), pairs(&text(&part.text)))
        })
        .collect();
    let rare = |pair: &String| {
        let count = said.iter().filter(|(_, text)| text.contains(pair)).count();
        (1.0 + all.len() as f64 / count.max(1) as f64).ln()
    };
    let rare: BTreeMap<&String, f64> = wanted.iter().map(|pair| (pair, rare(pair))).collect();
    let score = |(name, text): &(BTreeSet<String>, BTreeSet<String>)| -> f64 {
        let weight = |pair: &&String| 1.0 + f64::from(u8::from(name.contains(*pair)));
        let shared = wanted
            .iter()
            .filter(|pair| text.contains(*pair) || name.contains(*pair));
        shared.map(|pair| rare[pair] * weight(&pair)).sum()
    };
    let mut found: Vec<(f64, (&str, Place))> = all
        .iter()
        .zip(&said)
        .map(|(one, said)| {
            (
                if ids.contains(one.0) {
                    f64::INFINITY
                } else {
                    score(said)
                },
                *one,
            )
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();
    found.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    let finite = found
        .iter()
        .map(|(score, _)| *score)
        .find(|score| score.is_finite());
    let least = finite.unwrap_or_default() * CLOSE;
    found.retain(|(score, _)| *score >= least);
    found
        .into_iter()
        .map(|(_, one)| one)
        .take(MOST_SUGGESTED.max(ids.len()))
        .collect()
}

/// Numbers with what they count, and what stands in quotes.
fn phrases(change: &str) -> Vec<String> {
    static PHRASE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"["“]([^"”\n]{2,60})["”]|\b(\d[\d.,]*(?:\s?%|\s\p{L}+))"#).unwrap()
    });
    let mut all: Vec<String> = Vec::new();
    for found in PHRASE.captures_iter(change) {
        let Some(text) = found.get(1).or_else(|| found.get(2)) else {
            continue;
        };
        let text = text.as_str().trim().to_string();
        if !all.contains(&text) {
            all.push(text);
        }
    }
    all
}

#[cfg(test)]
mod tests;
