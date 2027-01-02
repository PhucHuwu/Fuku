//! Follows ids through all documents of a project: which requirements have tests, and what was written before the
//! requirement that it names was changed.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    sync::{Arc, LazyLock, Mutex, PoisonError},
    time::SystemTime,
};

use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    Citation, Document, Origin, Project, Reading, Result, Version,
    checks::{ID, Line, defined, from_reading, kind, lines_of},
    documents::SLIDES,
    excel::{self, Sheet},
    markdown,
    preface::without_front,
};

pub(crate) mod impact;
pub(crate) mod retest;

/// What a part of a document is about.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Subject {
    /// Empty for a chapter, which only has a name.
    pub id: String,
    pub name: String,
    /// The document, or a file of the project.
    pub document: String,
    /// The number of the passage in a file.
    pub place: Option<usize>,
}

/// Something with an id that is not a test, such as a requirement.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Traced {
    #[serde(flatten)]
    pub about: Subject,
    /// The newest version of the document. A file has none.
    pub version: Option<u32>,
    /// Whether tests name things of its kind.
    pub testable: bool,
    /// What names it.
    pub links: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    #[serde(flatten)]
    pub from: Subject,
    pub test: bool,
    /// The version of the requirement that it was written for, when the requirement says something else now.
    pub since: Option<u32>,
}

/// Something that names no requirement, although it should, or one that does not exist.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loose {
    #[serde(flatten)]
    pub about: Subject,
    pub test: bool,
    /// The ids that no document describes.
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tracing {
    pub items: Vec<Traced>,
    pub loose: Vec<Loose>,
    pub tests: usize,
}

/// A place that was looked at again and agrees with the requirement as it is now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Confirmed {
    /// The document with that place, for example `Test case.xlsx`.
    pub document: String,
    /// ID of that place, for example `TC_01`.
    pub id: String,
    /// ID of the requirement that it mentions, for example `UC01`.
    pub requirement: String,
}

/// What the user has confirmed: for each id in a document, and each requirement, the version of the requirement.
pub(crate) type Known = BTreeMap<String, BTreeMap<String, u32>>;
/// What a version of a document says about its ids, as numbers that only change with the words.
type Said = HashMap<String, u64>;
/// The same for all versions that were read before.
pub(crate) type Seen = Mutex<HashMap<(String, u32), (Option<(u64, SystemTime)>, Arc<Said>)>>;

/// Files that can describe requirements. Others only hold words that look like ids.
const READABLE: [&str; 6] = [".docx", ".xlsx", ".pdf", ".md", ".txt", ".csv"];
const MOST_FILES: usize = 20;
const LONGEST_NAME: usize = 160;
/// Bytes of changes that the agent gets at once, and of everything together.
const LONGEST_CHANGES: usize = 16_000;
const LONGEST_REPORT: usize = 34_000;
/// Deeper than any heading of a document.
const DEEPEST: usize = 9;
/// Two documents that were changed because of the same message belong together, in seconds.
const TOGETHER: u64 = 3600;
/// These tell what has happened once, and stay as they are.
const RECORDS: [&str; 3] = ["BUG", "DEF", "LOI"];
/// Where a line ends within a cell. A row is always one line of a text.
const BREAK: &str = "\u{2028}";
/// Columns that sort things instead of naming them.
const SORTS: [&str; 7] = [
    "nhóm",
    "loại",
    "phân loại",
    "module",
    "ưu tiên",
    "mức",
    "độ ưu tiên",
];

/// A part of a document that is about one thing: the section or the row of an id, or a chapter without one.
#[derive(Debug, Default)]
struct Part {
    /// Empty for a chapter.
    id: String,
    name: String,
    /// Depth of its heading. A row has none.
    level: usize,
    /// The number of its first line.
    place: usize,
    test: bool,
    text: String,
    /// The names of the columns, for a row.
    names: Vec<String>,
    /// The ids in it, and the one of the section around it.
    named: BTreeSet<String>,
}

impl Part {
    fn add(&mut self, line: &Line) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        if line.table.is_some() {
            self.text.push_str(&line.text.replace('\n', BREAK));
        } else {
            self.text.push_str(&line.text);
        }
        let ids = ID.find_iter(&line.text).map(|id| id.as_str());
        let others = ids.filter(|id| *id != self.id).map(Into::into);
        self.named.extend(others);
    }

    fn record(&self) -> bool {
        is_record(&self.id)
    }

    fn told(&self) -> Told {
        Told {
            text: self.text.clone(),
            names: self.names.clone(),
        }
    }
}

fn is_record(id: &str) -> bool {
    RECORDS.iter().any(|name| kind(id).starts_with(name))
}

/// Whether an id belongs to a test: by its name, or by the columns of its table.
fn is_test(id: &str, head: &str) -> bool {
    let head = head.to_lowercase();
    let columns = head.contains("mong đợi") || head.contains("expected");
    !is_record(id) && (kind(id).starts_with("TC") || columns)
}

fn cut(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    line.chars().take(LONGEST_NAME).collect()
}

/// What something is called, without its id. A row that only names other ids has no name.
fn name_of(line: &Line, id: &str) -> String {
    if line.heading() {
        let (_, name) = line.text.split_once(id).unwrap_or_default();
        return cut(name.trim_start_matches(|char: char| !char.is_alphanumeric()));
    }
    let headers = line.headers();
    let words = |cell: &str| ID.replace_all(cell, "").contains(char::is_alphabetic);
    let cells = line.text.split(" | ").enumerate().skip(1);
    let cells: Vec<_> = cells.filter(|(_, cell)| words(cell)).collect();
    let sorts = |at: usize| {
        let header = headers.get(at).map(|name| name.trim());
        header.is_some_and(|name| SORTS.contains(&name))
    };
    let named = cells.iter().find(|(at, _)| !sorts(*at));
    cut(named.or(cells.first()).map_or("", |(_, cell)| cell))
}

fn parts(lines: &[Line]) -> Vec<Part> {
    // What comes before the first heading.
    let mut parts = vec![Part::default()];
    let mut open = vec![0];
    for (line, place) in lines.iter().zip(1..) {
        let id = defined(line);
        if line.heading() {
            open.retain(|&at| parts[at].level < line.level);
            // Chapters inside of a requirement belong to it.
            let within = open.last().is_some_and(|&at| !parts[at].id.is_empty());
            if id.is_some() || !within {
                open.push(parts.len());
                parts.push(Part {
                    id: id.unwrap_or_default().into(),
                    name: id.map_or_else(|| cut(&line.text), |id| name_of(line, id)),
                    level: line.level,
                    place,
                    test: id.is_some_and(|id| is_test(id, "")),
                    ..Part::default()
                });
            }
        }
        let around = *open.last().expect("the first part is always open");
        parts[around].add(line);
        if let (Some(id), false) = (id, line.heading()) {
            let mut part = Part {
                id: id.into(),
                name: name_of(line, id),
                place,
                test: is_test(id, &line.head),
                names: { line.head.split(" | ").map(|name| name.trim().into()) }
                    .filter(|_| !line.head.is_empty())
                    .collect(),
                ..Part::default()
            };
            part.add(line);
            let groups = ID.find_iter(&line.group).map(|id| id.as_str());
            let groups = groups.filter(|other| *other != id);
            part.named.extend(groups.map(Into::into));
            let section = &parts[around].id;
            if !section.is_empty() && section != id {
                part.named.insert(section.clone());
            }
            parts.push(part);
        }
    }
    parts
}

/// The part that describes an id best: its own section, or else its first row.
fn main_part<'a>(parts: &'a [Part], id: &str) -> Option<&'a Part> {
    let about = || parts.iter().filter(|part| part.id == id);
    about()
        .find(|part| part.level > 0)
        .or_else(|| about().next())
}

/// Only words, numbers and comparisons count, not how they are written.
fn number(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    let words = text.chars().flat_map(char::to_lowercase);
    words
        .filter(|char| char.is_alphanumeric() || "<>≤≥=≠±%".contains(*char))
        .for_each(|char| char.hash(&mut hasher));
    hasher.finish()
}

/// The lines that only one of two texts has.
pub(crate) fn differences(before: &str, now: &str) -> (Vec<String>, Vec<String>) {
    let only = |text: &str, other: &str| {
        let known: BTreeSet<u64> = other.lines().map(number).collect();
        let lines = text.lines().filter(|line| !known.contains(&number(line)));
        lines.map(Into::into).collect()
    };
    (only(before, now), only(now, before))
}

/// What a document says about something.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Told {
    /// A line for each heading, for each paragraph, and for each row, with bars between its cells. Where a line ends
    /// within a cell, `U+2028` stands.
    pub text: String,
    /// The names of the columns, when it is nothing but a row.
    pub names: Vec<String>,
}

impl Told {
    /// The lines of its cells are lines of their own.
    pub(crate) fn lines(&self) -> String {
        self.text.replace(BREAK, "\n")
    }
}

/// What became of a part of a document between two of its versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Altered {
    /// Empty for a chapter.
    pub id: String,
    /// Empty for what stands before the first chapter.
    pub name: String,
    /// What it said. Nothing when it is new.
    pub before: Option<Told>,
    /// What it says now. Nothing when it is gone.
    pub now: Option<Told>,
}

/// Something that a document describes.
struct Described {
    /// The same in all versions.
    key: String,
    id: String,
    name: String,
    told: Told,
}

/// Everything that a document describes, in its order. What stands in the row of an id is not told again for the
/// chapter around it.
fn described(parts: &[Part]) -> Vec<Described> {
    let is_main =
        |part: &Part| main_part(parts, &part.id).is_some_and(|main| std::ptr::eq(main, part));
    let rows = parts
        .iter()
        .filter(|part| !part.id.is_empty() && part.level == 0);
    let rows: BTreeSet<&str> = rows
        .filter(|part| is_main(part))
        .flat_map(|part| part.text.lines())
        .collect();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut found = Vec::new();
    for part in parts {
        let mut told = part.told();
        if part.id.is_empty() {
            let lines = part.text.lines().filter(|line| !rows.contains(line));
            told.text = lines.collect::<Vec<_>>().join("\n");
        }
        if told.text.is_empty() || (!part.id.is_empty() && !is_main(part)) {
            continue;
        }
        let key = if part.id.is_empty() {
            // Chapters can have the same name in different places.
            let name = part.name.to_lowercase();
            let count = seen.entry(name.clone()).or_default();
            *count += 1;
            format!("#{name} {count}")
        } else {
            part.id.clone()
        };
        found.push(Described {
            key,
            id: part.id.clone(),
            name: part.name.clone(),
            told,
        });
    }
    found
}

/// A document or a file, as it is now.
struct Read {
    name: String,
    /// All versions, with the oldest one first. A file has none.
    versions: Vec<Version>,
    parts: Vec<Part>,
    /// Whether it holds tests.
    tests: bool,
}

impl Read {
    fn new(name: String, versions: Vec<Version>, lines: &[Line]) -> Self {
        let parts = parts(lines);
        Self {
            tests: parts.iter().any(|part| part.test),
            name,
            versions,
            parts,
        }
    }

    fn subject(&self, part: &Part) -> Subject {
        Subject {
            id: part.id.clone(),
            name: part.name.clone(),
            document: self.name.clone(),
            place: self.versions.is_empty().then_some(part.place),
        }
    }
}

/// Where something is described: the number of its document, and of the part there.
type Place = (usize, usize);

/// Everything that is written, and where the ids in it are described.
struct Writings {
    reads: Vec<Read>,
    places: BTreeMap<String, Place>,
}

impl Writings {
    fn new(reads: Vec<Read>) -> Self {
        let places = owners(&reads).into_iter();
        Self {
            places: places.map(|(id, place)| (id.into(), place)).collect(),
            reads,
        }
    }

    fn part(&self, (at, index): Place) -> &Part {
        &self.reads[at].parts[index]
    }

    fn requirement(&self, place: Place) -> bool {
        !self.part(place).test && !self.part(place).record()
    }

    fn requirements(&self) -> impl Iterator<Item = (&str, Place)> {
        let places = self.places.iter().map(|(id, place)| (&id[..], *place));
        places.filter(|(_, place)| self.requirement(*place))
    }

    /// Kinds of ids that one of these documents describes, or any of them.
    fn kinds(&self, at: Option<usize>) -> BTreeSet<&str> {
        let own = self
            .requirements()
            .filter(|(_, place)| at.is_none_or(|at| place.0 == at));
        own.map(|(id, _)| kind(id)).collect()
    }

    /// What names requirements in a document: its number, the number of the part, and whether that has an id.
    fn naming(&self, at: usize) -> impl Iterator<Item = (Place, Vec<&str>)> {
        let read = &self.reads[at];
        let file = read.versions.is_empty();
        let parts = read.parts.iter().enumerate();
        parts.filter_map(move |(index, part)| {
            let named = part.named.iter().map(|id| &id[..]);
            let own = self.places.get(&part.id) == Some(&(at, index));
            // The same requirement in more detail.
            let again = !part.id.is_empty() && !own && !file && part.level > 0 && !read.tests;
            let fits = own || again || part.id.is_empty() && !file;
            let named = named.chain(again.then_some(&part.id[..]));
            fits.then(|| ((at, index), named.collect()))
        })
    }
}

/// Finds out for every id which document describes it.
fn owners(reads: &[Read]) -> BTreeMap<&str, Place> {
    let mut best = BTreeMap::new();
    for (at, read) in reads.iter().enumerate() {
        let parts = read.parts.iter().enumerate();
        let parts = || parts.clone().filter(|(_, part)| !part.id.is_empty());
        let ids: BTreeSet<&str> = parts().map(|(_, part)| &part.id[..]).collect();
        let mut kinds: HashMap<&str, usize> = HashMap::new();
        for id in ids {
            *kinds.entry(kind(id)).or_default() += 1;
        }
        let since = read.versions.first().map(|version| version.changed);
        for (index, part) in parts() {
            // Tests may be sorted by the requirements, and a matrix names them once more. What comes later repeats them.
            let rank = (
                part.test || !read.tests,
                !part.name.is_empty(),
                since.is_some(),
                part.level > 0,
                kinds[kind(&part.id)],
                Reverse(since),
                Reverse((at, index)),
            );
            let known = best.entry(&part.id[..]).or_insert((rank, (at, index)));
            if rank > known.0 {
                *known = (rank, (at, index));
            }
        }
    }
    let places = best.into_iter().map(|(id, (_, place))| (id, place));
    places.collect()
}

/// The lines of a file, one for each passage. Those that start with an id, such as `UC01: Đặt lịch`, tell what it is,
/// although the file does not say that they are headings.
pub(crate) fn lines_in(reading: &Reading, markdown: bool) -> Vec<Line> {
    static STATED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\s\d.)*•–-]*([\w.-]+)\s*[:.–—-]\s").unwrap());
    let mut lines = from_reading(reading);
    for line in &mut lines {
        if markdown {
            let text = line.text.replace("**", "");
            let text = text.trim().trim_matches('|').trim();
            line.level = text.chars().take_while(|char| *char == '#').count();
            line.text = text[line.level..].trim_start().into();
        }
        let stated = STATED.captures(&line.text).is_some_and(|found| {
            let id = ID.find(&found[1]);
            id.is_some_and(|id| id.as_str() == &found[1])
        });
        if stated && line.table.is_none() && !line.heading() {
            line.level = DEEPEST;
        }
    }
    lines
}

/// The numbers in an id, to sort 2 before 10.
fn numbers(id: &str) -> Vec<u64> {
    id.split(|char: char| !char.is_ascii_digit())
        .filter_map(|digits| digits.parse().ok())
        .collect()
}

impl Project {
    pub(crate) fn lines_without_sources(
        &self,
        name: &str,
        version: Option<u32>,
    ) -> Result<Vec<Line>> {
        let mut document = self.documents.load(name, version)?;
        document.text = markdown::without_sources(&document.text);
        Ok(lines_of(&document, &self.files))
    }

    /// All documents, and the files that they are based on.
    fn read_all(&self) -> Vec<Read> {
        let mut reads = Vec::new();
        let mut cited = BTreeSet::new();
        // Slides only repeat what other documents define.
        let names = self.documents.list().into_iter();
        for name in names.filter(|name| !name.ends_with(SLIDES)) {
            let Ok(document) = self.documents.load(&name, None) else {
                continue;
            };
            cited.extend(Citation::all(&document.text).map(|citation| citation.path));
            if let Ok(lines) = self.lines_without_sources(&name, None) {
                let versions = self.documents.history(&name);
                reads.push(Read::new(name, versions, &lines));
            }
        }
        let ends = |path: &String, end: &str| path.to_lowercase().ends_with(end);
        let readable = |path: &String| READABLE.iter().any(|end| ends(path, end));
        for path in cited.into_iter().filter(readable).take(MOST_FILES) {
            let Ok(reading) = self.files.read(&path) else {
                continue;
            };
            let lines = lines_in(&reading, ends(&path, ".md"));
            reads.push(Read::new(path, Vec::new(), &lines));
        }
        reads
    }

    fn said(&self, name: &str, version: u32) -> Arc<Said> {
        let place = (name.to_string(), version);
        let stamp = self.documents.stamp(name, version);
        let seen = || self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, said)) = seen().get(&place).filter(|(known, _)| *known == stamp) {
            return said.clone();
        }
        let lines = self.lines_without_sources(name, Some(version));
        let parts = parts(&lines.unwrap_or_default());
        let ids: BTreeSet<&str> = parts.iter().map(|part| &part.id[..]).collect();
        let said = ids
            .into_iter()
            .filter(|id| !id.is_empty())
            .filter_map(|id| {
                let part = main_part(&parts, id)?;
                Some((id.to_string(), number(&part.text)))
            });
        let said: Arc<Said> = Arc::new(said.collect());
        seen().insert(place, (stamp, said.clone()));
        said
    }

    /// The version of a requirement that something was written for, when the requirement says something else now.
    fn since(&self, (from, by): (&Read, &str), (to, id): (&Read, &str)) -> Option<u32> {
        let newest = to.versions.last()?.version;
        let now = *self.said(&to.name, newest).get(id)?;
        // The version in which it got its present words.
        let mut versions = from.versions.iter().rev();
        let mut written = versions.next()?;
        let words = *self.said(&from.name, written.version).get(by)?;
        for version in versions {
            if self.said(&from.name, version.version).get(by) != Some(&words) {
                break;
            }
            written = version;
        }
        let known = |version: &&Version| {
            let together = matches!(version.origin, Some(Origin::Agent { .. }))
                && version.origin == written.origin
                && version.changed.abs_diff(written.changed) < TOGETHER;
            version.changed <= written.changed || together
        };
        let known = to.versions.iter().rev().find(known);
        let known = known.or(to.versions.first())?.version;
        let confirmed = self.documents.known_links(&from.name);
        let confirmed = confirmed.get(by).and_then(|links| links.get(id)).copied();
        let known = confirmed.map_or(known, |version| version.max(known).min(newest));
        // What was not there yet has only been added since.
        let before = *self.said(&to.name, known).get(id)?;
        (before != now).then_some(known)
    }

    /// What a document says about requirements of others, and about those that do not exist.
    fn links_from(&self, all: &Writings, at: usize) -> (Vec<(Place, Link)>, Vec<Loose>) {
        let read = &all.reads[at];
        let (kinds, own) = (all.kinds(None), all.kinds(Some(at)));
        let (mut links, mut loose) = (Vec::new(), Vec::new());
        for (from, named) in all.naming(at) {
            let one = all.part(from);
            // Where its kind is described, an id that is gone may stand in the list of changes.
            let lost = |id: &&str| {
                !all.places.contains_key(*id) && kinds.contains(kind(id)) && !own.contains(kind(id))
            };
            let missing: Vec<String> = named.iter().copied().filter(lost).map(Into::into).collect();
            let known = named
                .iter()
                .filter_map(|id| Some((*id, *all.places.get(*id)?)));
            let targets: Vec<(&str, Place)> = known
                .filter(|(_, place)| all.requirement(*place) && (place.0 != at || one.test))
                .collect();
            if !missing.is_empty() || one.test && targets.is_empty() {
                loose.push(Loose {
                    about: read.subject(one),
                    test: one.test,
                    missing,
                });
            }
            for (id, place) in targets {
                let to = (&all.reads[place.0], id);
                let since = (!one.id.is_empty() && !one.record() && place.0 != at)
                    .then(|| self.since((read, &one.id), to))
                    .flatten();
                let link = Link {
                    from: read.subject(one),
                    test: one.test,
                    since,
                };
                links.push((place, link));
            }
        }
        // Chapters only count where nothing with an id names the same.
        let (rows, chapters): (Vec<_>, Vec<_>) = links
            .into_iter()
            .partition(|(_, link)| !link.from.id.is_empty());
        let mut links: Vec<(Place, Link)> = rows;
        for (place, link) in chapters {
            if !links.iter().any(|(other, _)| *other == place) {
                links.push((place, link));
            }
        }
        let rows = loose.iter().filter(|one| !one.about.id.is_empty());
        let known: BTreeSet<String> = rows.flat_map(|one| one.missing.clone()).collect();
        loose.retain_mut(|one| {
            if one.about.id.is_empty() {
                one.missing.retain(|id| !known.contains(id));
            }
            one.test || !one.missing.is_empty()
        });
        (links, loose)
    }

    /// Which documents name which requirements.
    pub fn tracing(&self) -> Tracing {
        let all = Writings::new(self.read_all());
        let mut links: BTreeMap<Place, Vec<Link>> = BTreeMap::new();
        let mut loose = Vec::new();
        for at in 0..all.reads.len() {
            let (found, lost) = self.links_from(&all, at);
            for (place, link) in found {
                links.entry(place).or_default().push(link);
            }
            loose.extend(lost);
        }
        let tested: BTreeSet<&str> = links
            .iter()
            .filter(|(_, links)| links.iter().any(|link| link.test))
            .map(|(place, _)| kind(&all.part(*place).id))
            .collect();
        let mut requirements: Vec<(&str, Place)> = all.requirements().collect();
        requirements.sort_by_key(|(id, (at, _))| (*at, kind(id), numbers(id)));
        let items = requirements.into_iter().map(|(id, place)| {
            let read = &all.reads[place.0];
            Traced {
                about: read.subject(all.part(place)),
                version: read.versions.last().map(|last| last.version),
                testable: tested.is_empty() || tested.contains(kind(id)),
                links: links.remove(&place).unwrap_or_default(),
            }
        });
        Tracing {
            items: items.collect(),
            loose,
            tests: all
                .places
                .values()
                .filter(|place| all.part(**place).test)
                .count(),
        }
    }

    /// Every requirement in the documents of Fuku with its text, and whether that is a row of a table.
    pub(crate) fn requirements(&self) -> Vec<(Subject, String, bool)> {
        let all = Writings::new(self.read_all());
        let mut places: Vec<(&str, Place)> = all.requirements().collect();
        places.sort_by_key(|(id, (at, _))| (*at, kind(id), numbers(id)));
        let places = places.into_iter().map(|(_, place)| place);
        // A file of the project is not for Fuku to change.
        let own = places.filter(|place| !all.reads[place.0].versions.is_empty());
        own.map(|place| {
            let part = all.part(place);
            let about = all.reads[place.0].subject(part);
            (about, part.told().lines(), part.level == 0)
        })
        .collect()
    }

    /// What a document says about an id, in one of its versions.
    pub fn traced_text(&self, name: &str, id: &str, version: Option<u32>) -> Result<Told> {
        let parts = parts(&self.lines_without_sources(name, version)?);
        let part = main_part(&parts, id);
        part.map(Part::told)
            .ok_or_else(|| format!("\"{name}\" không có {id}."))
    }

    /// What has changed in a requirement since something was written for it.
    fn changes(&self, item: &Traced, since: u32) -> (String, String) {
        let text = |version| {
            let Subject { document, id, .. } = &item.about;
            let told = self.traced_text(document, id, version);
            told.unwrap_or_default().lines()
        };
        let (before, now) = differences(&text(Some(since)), &text(None));
        (before.join("\n"), now.join("\n"))
    }

    /// What is different between two versions of a document, besides the facts on its first page. What is gone comes
    /// last.
    pub(crate) fn altered(&self, name: &str, from: u32, to: Option<u32>) -> Result<Vec<Altered>> {
        let load = |version| self.documents.load(name, version);
        Ok(self.altered_between(load(Some(from))?, load(to)?))
    }

    /// The same for two documents, wherever they are kept.
    pub(crate) fn altered_between(&self, before: Document, now: Document) -> Vec<Altered> {
        let read = |mut document: Document| {
            document.text = markdown::without_sources(&document.text);
            if document.name.ends_with(".docx") {
                document.text = without_front(&document.text);
            }
            described(&parts(&lines_of(&document, &self.files)))
        };
        let (before, now) = (read(before), read(now));
        let find = |all: &[Described], key: &str| {
            let part = all.iter().find(|part| part.key == key);
            part.map(|part| part.told.clone())
        };
        let mut altered = Vec::new();
        for part in &now {
            let old = find(&before, &part.key);
            if old
                .as_ref()
                .is_none_or(|old| number(&old.text) != number(&part.told.text))
            {
                altered.push(Altered {
                    id: part.id.clone(),
                    name: part.name.clone(),
                    before: old,
                    now: Some(part.told.clone()),
                });
            }
        }
        let gone = before
            .into_iter()
            .filter(|part| find(&now, &part.key).is_none());
        altered.extend(gone.map(|part| Altered {
            id: part.id,
            name: part.name,
            before: Some(part.told),
            now: None,
        }));
        altered
    }

    /// These still fit, although the requirement has changed since.
    pub fn confirm_links(&self, links: &[Confirmed]) -> Result<()> {
        let items = self.tracing().items;
        let mut known: BTreeMap<&str, Known> = BTreeMap::new();
        for link in links {
            let Confirmed {
                document,
                id,
                requirement,
            } = link;
            let item = items.iter().find(|item| item.about.id == *requirement);
            let version = item
                .filter(|item| {
                    let fits = |link: &Link| link.from.id == *id && link.from.document == *document;
                    item.links.iter().any(fits)
                })
                .and_then(|item| item.version)
                .ok_or_else(|| {
                    format!("{id} trong \"{document}\" không nhắc tới {requirement}.")
                })?;
            let known = known
                .entry(document)
                .or_insert_with(|| self.documents.known_links(document));
            let versions = known.entry(id.clone()).or_default();
            versions.insert(requirement.clone(), version);
        }
        let mut known = known.into_iter();
        known.try_for_each(|(name, known)| self.documents.save_known_links(name, &known))
    }

    /// The links between all documents as an Excel file.
    pub fn export_tracing(&self) -> Result<Vec<u8>> {
        let sheets = self.sheets(&self.tracing());
        if sheets.is_empty() {
            return Err("Chưa có mã nào để đưa vào traceability matrix.".into());
        }
        excel::write_sheets(&sheets, &self.files)
    }

    fn sheets(&self, Tracing { items, loose, .. }: &Tracing) -> Vec<Sheet> {
        let linked = items.iter().flat_map(|item| &item.links);
        let documents: BTreeSet<&str> = linked.map(|link| &link.from.document[..]).collect();
        let row = |cells: &[&str]| cells.iter().map(|cell| cell.to_string()).collect();
        let mut head: Vec<String> = row(&["Mã", "Tên", "Tài liệu"]);
        head.extend(documents.iter().map(|name| name.to_string()));
        head.extend(["Số test".into(), "Tình trạng".into()]);
        let mut matrix = vec![head];
        let head = ["Mã", "Chỗ cần xem lại", "Trong tài liệu", "Trước", "Nay"];
        let mut changed: Vec<Vec<String>> = vec![row(&head)];
        for item in items {
            let Subject {
                id, name, document, ..
            } = &item.about;
            let mut cells: Vec<String> = row(&[id, name, document]);
            for name in &documents {
                let links = item.links.iter().filter(|link| link.from.document == *name);
                let from: Vec<&str> = links.map(|link| link.from.title()).collect();
                cells.push(from.join(", "));
            }
            let tests = item.links.iter().filter(|link| link.test).count();
            cells.extend([tests.to_string(), item.state().into()]);
            matrix.push(cells);
            for link in &item.links {
                if let Some(since) = link.since {
                    let (before, now) = self.changes(item, since);
                    let from = &link.from;
                    changed.push(row(&[id, from.title(), &from.document, &before, &now]));
                }
            }
        }
        let mut lost: Vec<Vec<String>> = vec![row(&["Mã", "Tên", "Tài liệu", "Vấn đề"])];
        lost.extend(loose.iter().map(|one| {
            let Subject {
                id, name, document, ..
            } = &one.about;
            row(&[id, name, document, &one.problem()])
        }));
        let sheets = [
            ("Traceability matrix", matrix),
            ("Cần xem lại", changed),
            ("Chưa gắn đúng yêu cầu", lost),
        ];
        let sheets = sheets.into_iter().filter(|(_, rows)| rows.len() > 1);
        sheets
            .map(|(name, rows)| Sheet {
                name: name.into(),
                rows,
                ..Sheet::default()
            })
            .collect()
    }

    /// The same for the agent, in words.
    pub(crate) fn describe_tracing(&self) -> String {
        let Tracing {
            items,
            loose,
            tests,
        } = self.tracing();
        if items.is_empty() {
            return "Chưa tài liệu nào có mã như UC01, BR02 ở đầu mục hoặc đầu dòng bảng.".into();
        }
        let testable = || items.iter().filter(|item| item.testable);
        let done = testable().filter(|item| item.tested()).count();
        let mut report = format!(
            "Yêu cầu cần test: {}, đã có test: {done}. Tổng số test: {tests}.\n",
            testable().count()
        );
        let mut section = |title: &str, lines: Vec<String>| {
            if !lines.is_empty() {
                let _ = writeln!(report, "\n{title} ({}):", lines.len());
                lines.iter().for_each(|line| {
                    let _ = writeln!(report, "- {line}");
                });
            }
        };
        let missing = testable().filter(|item| !item.tested());
        let missing = missing.map(|Traced { about, .. }| {
            format!("{} {} ({})", about.id, about.name, about.document)
        });
        section("Chưa có test", missing.collect());
        let mut room = LONGEST_CHANGES;
        let stale = items
            .iter()
            .filter_map(|item| self.describe_change(item, &mut room));
        section(
            "Viết trước khi yêu cầu thay đổi, cần xem lại",
            stale.collect(),
        );
        let loose = loose.iter().map(|one| {
            let Subject { document, .. } = &one.about;
            format!("{} ({document}): {}", one.about.title(), one.problem())
        });
        section("Chưa gắn đúng yêu cầu", loose.collect());
        let others = items.iter().filter(|item| !item.testable);
        let others: BTreeSet<&str> = others.map(|item| kind(&item.about.id)).collect();
        if !others.is_empty() {
            let others: Vec<&str> = others.into_iter().collect();
            let _ = writeln!(
                report,
                "\nLoại mã chưa test nào nhắc tới: {}",
                others.join(", ")
            );
        }
        let linked = items.iter().filter(|item| !item.links.is_empty());
        let rows: String = linked
            .map(|item| {
                let from: Vec<&str> = item.links.iter().map(|link| link.from.title()).collect();
                format!("| {} | {} |\n", item.about.id, from.join(", "))
            })
            .collect();
        if !rows.is_empty() && report.len() + rows.len() < LONGEST_REPORT {
            let _ = write!(report, "\n| Mã | Được nhắc tới ở |\n|---|---|\n{rows}");
        }
        report
    }

    /// What was written before a requirement was changed, and the change if there is room for it.
    fn describe_change(&self, item: &Traced, room: &mut usize) -> Option<String> {
        let stale = || item.links.iter().filter(|link| link.since.is_some());
        let since = stale().filter_map(|link| link.since).min()?;
        let from: Vec<String> = stale()
            .map(|link| format!("{} ({})", link.from.title(), link.from.document))
            .collect();
        let Subject { id, document, .. } = &item.about;
        let mut text = format!(
            "{id} trong {document} đã đổi. Cần xem lại: {}",
            from.join(", ")
        );
        let (before, now) = self.changes(item, since);
        if let Some(left) = room.checked_sub(before.len() + now.len()) {
            *room = left;
            let [before, now] = [before, now].map(|text| text.replace('\n', "\n    "));
            let _ = write!(text, "\n  Trước:\n    {before}\n  Nay:\n    {now}");
        }
        Some(text)
    }
}

impl Traced {
    fn tested(&self) -> bool {
        self.links.iter().any(|link| link.test)
    }

    fn state(&self) -> &'static str {
        if self.links.iter().any(|link| link.since.is_some()) {
            "Cần xem lại"
        } else if self.tested() {
            "Đã có test"
        } else if self.testable {
            "Chưa có test"
        } else {
            ""
        }
    }
}

impl Subject {
    fn title(&self) -> &str {
        if self.id.is_empty() {
            &self.name
        } else {
            &self.id
        }
    }
}

impl Loose {
    fn problem(&self) -> String {
        if self.missing.is_empty() {
            "Không nhắc tới yêu cầu nào".into()
        } else {
            let missing = self.missing.join(", ");
            format!("Nhắc tới {missing}, mà không tài liệu nào có")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRS: &str = "# SRS\n\n| Mã | Tên | Actor |\n|---|---|---|\n| UC01 | Đặt lịch | Bệnh nhân |\n| UC02 | Hủy lịch | Bệnh nhân |\n\n## 3. Chức năng\n\n### UC01 – Đặt lịch\n\n#### Luồng chính\n\n1. Chọn ca.\n\n### UC02 – Hủy lịch\n\nHủy trước 24 giờ.\n\n## 4. Quy tắc\n\n| Mã | Nhóm | Quy tắc |\n|---|---|---|\n| BR01 | Lịch | Mỗi ca 20 phút |\n";
    const TESTS: &str = "# Đặt lịch\n\n| Mã | Yêu cầu | Tiêu đề | Kết quả mong đợi |\n|---|---|---|---|\n| TC_01 | UC01 | Đặt được | Có mã |\n| TC_02 | UC02 | Hủy được | Đã hủy |\n| TC_03 | | Mở trang | Trang mở |\n| TC_04 | UC09 | Đổi lịch | Đã đổi |\n\n# Traceability matrix\n\n| Mã | Test |\n|---|---|\n| UC01 | TC_01 |\n";

    struct Sample {
        folder: tempfile::TempDir,
        project: Arc<Project>,
        root: std::path::PathBuf,
    }

    impl Sample {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let project = Project::open(folder.path(), None).unwrap();
            let root = folder.path().join(".fuku/documents");
            Self {
                folder,
                project,
                root,
            }
        }

        /// Saves a version that is some minutes old.
        fn save(&self, name: &str, text: &str, minutes: u64) {
            let documents = &self.project.documents;
            documents.next_turn();
            documents.save(name, text, &self.project.files).unwrap();
            let version = documents.load(name, None).unwrap().version;
            let end = if name.ends_with(".pdf") { "tex" } else { "md" };
            let path = self.root.join(name).join(format!("{version:04}.{end}"));
            let time = SystemTime::now() - std::time::Duration::from_secs(minutes * 60);
            let file = std::fs::File::options().write(true).open(path);
            file.unwrap().set_modified(time).unwrap();
        }

        /// What two versions of a document say differently: its id or name, and what happened to it.
        fn altered(&self, name: &str, from: u32) -> Vec<(String, &'static str)> {
            let altered = self.project.altered(name, from, None).unwrap().into_iter();
            altered
                .map(|part| {
                    let what = match (&part.before, &part.now) {
                        (None, _) => "added",
                        (_, None) => "gone",
                        _ => "modified",
                    };
                    (
                        if part.id.is_empty() {
                            part.name
                        } else {
                            part.id
                        },
                        what,
                    )
                })
                .collect()
        }

        /// What was written for an old version of a requirement.
        fn stale(&self) -> Vec<(String, String, u32)> {
            let mut found = Vec::new();
            for item in self.project.tracing().items {
                let since = item.links.iter().filter_map(|link| {
                    let since = link.since?;
                    Some((item.about.id.clone(), link.from.id.clone(), since))
                });
                found.extend(since);
            }
            found
        }
    }

    fn brief(item: &Traced) -> (&str, &str, Vec<&str>) {
        let links = item.links.iter().map(|link| link.from.title()).collect();
        (&item.about.id, &item.about.name, links)
    }

    #[test]
    fn requirements_and_their_tests_are_found_in_all_documents() {
        let sample = Sample::new();
        sample.save("SRS.docx", SRS, 9);
        sample.save("Test case.xlsx", TESTS, 8);
        let report = "# Báo cáo\n\n## Kết quả\n\nUC01 chạy tốt, UC07 thì chưa.\n\n| Mã | Mô tả |\n|---|---|\n| BUG01 | UC02 hủy hai lần |\n";
        sample.save("Báo cáo.docx", report, 7);
        let Tracing {
            items,
            loose,
            tests,
        } = sample.project.tracing();
        let found: Vec<_> = items.iter().map(brief).collect();
        assert_eq!(
            found,
            [
                ("BR01", "Mỗi ca 20 phút", vec![]),
                ("UC01", "Đặt lịch", vec!["Kết quả", "TC_01"]),
                ("UC02", "Hủy lịch", vec!["BUG01", "TC_02"]),
            ]
        );
        assert_eq!(tests, 4);
        assert!(!items[0].testable && items[1].testable);
        let loose: Vec<_> = loose
            .iter()
            .map(|Loose { about, missing, .. }| {
                (&about.id[..], &about.name[..], missing.join(", "))
            })
            .collect();
        assert_eq!(
            loose,
            [
                ("", "Kết quả", "UC07".into()),
                ("TC_03", "Mở trang", String::new()),
                ("TC_04", "Đổi lịch", "UC09".into()),
            ]
        );
        assert_eq!(sample.stale(), []);
        let report = sample.project.describe_tracing();
        assert!(report.contains("cần test: 2, đã có test: 2") && report.contains("tới: BR"));
    }

    #[test]
    fn the_matrix_can_be_given_to_others() {
        let sample = Sample::new();
        let empty = sample.project.export_tracing();
        assert!(empty.is_err());
        sample.save("SRS.docx", SRS, 9);
        sample.save("Test case.xlsx", TESTS, 8);
        sample.save("SRS.docx", &SRS.replace("24 giờ", "12 giờ"), 7);
        let data = sample.project.export_tracing().unwrap();
        let reading = crate::reading::read("a.xlsx", &data).unwrap();
        let rows: Vec<&str> = reading.passages.iter().map(|row| &row.text[..]).collect();
        assert_eq!(
            rows,
            [
                "Mã | Tên | Tài liệu | Test case.xlsx | Số test | Tình trạng",
                "BR01 | Mỗi ca 20 phút | SRS.docx |  | 0",
                "UC01 | Đặt lịch | SRS.docx | TC_01 | 1 | Đã có test",
                "UC02 | Hủy lịch | SRS.docx | TC_02 | 1 | Cần xem lại",
                "Mã | Chỗ cần xem lại | Trong tài liệu | Trước | Nay",
                "UC02 | TC_02 | Test case.xlsx | Hủy trước 24 giờ. | Hủy trước 12 giờ.",
                "Mã | Tên | Tài liệu | Vấn đề",
                "TC_03 | Mở trang | Test case.xlsx | Không nhắc tới yêu cầu nào",
                "TC_04 | Đổi lịch | Test case.xlsx | Nhắc tới UC09, mà không tài liệu nào có",
            ]
        );
    }

    #[test]
    fn a_changed_requirement_makes_what_names_it_doubtful() {
        let sample = Sample::new();
        sample.save("SRS.docx", SRS, 90);
        sample.save("Test case.xlsx", TESTS, 80);
        // Another chapter, another way to write the same, and what is only repeated somewhere else.
        let same = SRS
            .replace("Mỗi ca 20 phút", "Mỗi ca 30 phút")
            .replace("Hủy trước 24 giờ.", "**Hủy** trước 24 giờ")
            .replace("| Hủy lịch | Bệnh nhân |", "| Hủy lịch | Lễ tân |");
        sample.save("SRS.docx", &same, 70);
        assert_eq!(sample.stale(), []);

        let changed = same.replace("24 giờ", "12 giờ");
        sample.save("SRS.docx", &changed, 60);
        let doubtful = [("UC02".into(), "TC_02".into(), 1)];
        assert_eq!(sample.stale(), doubtful);
        let text = |version| {
            let told = sample.project.traced_text("SRS.docx", "UC02", version);
            told.unwrap().text
        };
        assert_eq!(text(Some(1)), "UC02 – Hủy lịch\nHủy trước 24 giờ.");
        assert_eq!(text(None), "UC02 – Hủy lịch\nHủy trước 12 giờ");
        let report = sample.project.describe_tracing();
        let told = "UC02 trong SRS.docx đã đổi. Cần xem lại: TC_02 (Test case.xlsx)\n  Trước:\n    Hủy trước 24 giờ.\n  Nay:\n    Hủy trước 12 giờ\n";
        assert!(report.contains(told), "{report}");

        // Another test changes, which says nothing about this one.
        let tests = TESTS.replace("Có mã", "Có mã lịch khám");
        sample.save("Test case.xlsx", &tests, 50);
        assert_eq!(sample.stale(), doubtful);
        let confirm = |requirement: &str| {
            sample.project.confirm_links(&[Confirmed {
                document: "Test case.xlsx".into(),
                id: "TC_02".into(),
                requirement: requirement.into(),
            }])
        };
        assert!(confirm("UC01").is_err());
        confirm("UC02").unwrap();
        assert_eq!(sample.stale(), []);
        // It changes once more, and then the test follows.
        sample.save("SRS.docx", &changed.replace("12 giờ", "6 giờ"), 40);
        assert_eq!(sample.stale(), [("UC02".into(), "TC_02".into(), 3)]);
        let tests = tests.replace("Hủy được", "Hủy trước đúng 6 giờ");
        sample.save("Test case.xlsx", &tests, 30);
        assert_eq!(sample.stale(), []);
    }

    #[test]
    fn documents_of_the_same_message_belong_together() {
        let sample = Sample::new();
        sample.save("SRS.docx", SRS, 90);
        sample.save("Test case.xlsx", TESTS, 80);
        let origin = |name: &str| {
            let origin = r#"{"2":{"by":"agent","conversation":"a","message":"Đổi thành 12 giờ"}}"#;
            std::fs::write(sample.root.join(name).join("origins.json"), origin).unwrap();
        };
        // The agent has changed the tests first.
        let tests = TESTS.replace("Đã hủy", "Đã hủy trước 12 giờ");
        sample.save("Test case.xlsx", &tests, 12);
        origin("Test case.xlsx");
        sample.save("SRS.docx", &SRS.replace("24 giờ", "12 giờ"), 11);
        assert_eq!(sample.stale(), [("UC02".into(), "TC_02".into(), 1)]);
        origin("SRS.docx");
        assert_eq!(sample.stale(), []);
    }

    #[test]
    fn requirements_can_stand_in_a_file_of_the_project() {
        let sample = Sample::new();
        let file = "Yêu cầu của khách\n1. UC01: Đặt lịch\nChọn ca rồi xác nhận theo UTF-8.\n- UC02. Hủy lịch\n";
        std::fs::write(sample.folder.path().join("Yêu cầu.txt"), file).unwrap();
        let tests = TESTS.replace("Có mã", "Có mã [[Yêu cầu.txt:2]]");
        // The tests are sorted by requirements, which does not make them the place of these.
        let tests = tests.replace("# Đặt lịch", "# UC02 Hủy lịch");
        sample.save("Test case.xlsx", &tests, 5);
        let found = |document: &str| {
            let items = sample.project.tracing().items;
            assert!(items.iter().all(|item| item.about.document == document));
            let items: Vec<_> = items
                .iter()
                .map(brief)
                .map(|item| format!("{item:?}"))
                .collect();
            items.join("\n")
        };
        assert_eq!(
            found("Yêu cầu.txt"),
            "(\"UC01\", \"Đặt lịch\", [\"TC_01\"])\n(\"UC02\", \"Hủy lịch\", [\"TC_01\", \"TC_02\", \"TC_03\", \"TC_04\"])"
        );
        let places = |tracing: &Tracing| -> Vec<Option<usize>> {
            tracing.items.iter().map(|item| item.about.place).collect()
        };
        assert_eq!(places(&sample.project.tracing()), [Some(2), Some(4)]);
        let covered = sample.project.trace("Yêu cầu.txt", "Test case.xlsx");
        assert!(covered.unwrap().contains("UC02"));
        // Once Fuku has written them down, their changes can be followed.
        sample.save("SRS.docx", &SRS.replace("BR01", "R1"), 4);
        assert_eq!(found("SRS.docx").lines().count(), 2);
        assert_eq!(places(&sample.project.tracing()), [None, None]);
    }

    #[test]
    fn a_markdown_file_has_chapters() {
        let sample = Sample::new();
        let file = "# Yêu cầu\n\n## UC01 Đặt lịch\n\n### Luồng chính\n\nTheo BR02.\n\n| Mã | Quy tắc |\n|---|---|\n| BR02 | **Mỗi ca** 20 phút |\n";
        std::fs::write(sample.folder.path().join("yeu-cau.md"), file).unwrap();
        let tests = "| Mã | Tiêu đề | Kết quả mong đợi |\n|---|---|---|\n| TC_01 | Đặt theo UC01 [[yeu-cau.md:3]] | Có mã |\n";
        sample.save("Test case.xlsx", tests, 5);
        let tracing = sample.project.tracing();
        let found: Vec<_> = tracing.items.iter().map(brief).collect();
        assert_eq!(
            found,
            [
                ("BR02", "Mỗi ca 20 phút", vec![]),
                ("UC01", "Đặt lịch", vec!["TC_01"]),
            ]
        );
        let places: Vec<_> = tracing.items.iter().map(|item| item.about.place).collect();
        assert_eq!(places, [Some(11), Some(3)]);
    }

    #[test]
    fn a_requirement_can_be_written_in_more_detail_somewhere_else() {
        let sample = Sample::new();
        sample.save("SRS.docx", SRS, 9);
        let flows = "# Quy trình\n\n## UC02 Hủy lịch ở quầy\n\nLễ tân hủy thay.\n";
        sample.save("Quy trình.docx", flows, 8);
        sample.save("SRS.docx", &SRS.replace("24 giờ", "12 giờ"), 7);
        assert_eq!(sample.stale(), [("UC02".into(), "UC02".into(), 1)]);
    }

    #[test]
    fn documents_in_latex_are_followed_as_well() {
        let sample = Sample::new();
        let text = "\\section{Chức năng}\n\\subsection{UC01 – Đặt lịch}\nChọn ca.\n\\subsection{UC02 – Hủy lịch}\nHủy trước 24 giờ.\n";
        sample.save("SRS.pdf", text, 9);
        sample.save("Test case.xlsx", TESTS, 8);
        sample.save("SRS.pdf", &text.replace("24", "12"), 7);
        assert_eq!(sample.stale(), [("UC02".into(), "TC_02".into(), 1)]);
    }

    #[test]
    fn versions_differ_by_their_parts() {
        let sample = Sample::new();
        sample.save("SRS.docx", SRS, 9);
        assert!(sample.altered("SRS.docx", 1).is_empty());
        let next = SRS
            .replace("Hủy trước 24 giờ.", "Hủy trước 12 giờ.")
            .replace("| UC02 | Hủy lịch | Bệnh nhân |\n", "")
            .replace(
                "| BR01 | Lịch | Mỗi ca 20 phút |",
                "| BR02 | Lịch | Tối đa 3 lịch |",
            )
            .replace("## 3. Chức năng", "## 3. Chức năng\n\nCó hai nhóm.");
        sample.save(
            "SRS.docx",
            &format!("{next}\n## 5. Phụ lục\n\nBiểu mẫu.\n"),
            5,
        );
        let altered = sample.altered("SRS.docx", 1);
        let has = |name: &str, what| altered.contains(&(name.to_string(), what));
        assert!(
            has("UC02", "modified") && has("BR02", "added") && has("BR01", "gone"),
            "{altered:?}"
        );
        assert!(
            has("5. Phụ lục", "added") && has("3. Chức năng", "modified"),
            "{altered:?}"
        );
        assert!(
            has("", "modified"),
            "a row is gone before the first chapter"
        );
        // What stands in the row of an id is no change of the chapter around it.
        assert!(
            !altered
                .iter()
                .any(|(name, _)| name == "UC01" || name == "4. Quy tắc"),
            "{altered:?}"
        );
    }

    #[test]
    fn a_row_is_told_with_the_names_of_its_columns() {
        let sample = Sample::new();
        let text = "# Test\n\n| Mã | Các bước | Kết quả mong đợi |\n|---|---|---|\n| TC_01 | 1. Mở lịch<br>2. Bấm Đặt | Có mã |\n";
        sample.save("Test case.xlsx", text, 9);
        let next = text
            .replace("| Mã | Các bước |", "| Mã | Tên | Các bước |")
            .replace("|---|---|---|", "|---|---|---|---|")
            .replace("| TC_01 |", "| TC_01 | Đặt lịch |");
        sample.save("Test case.xlsx", &next, 5);
        let altered = sample.project.altered("Test case.xlsx", 1, None).unwrap();
        let [
            Altered {
                before: Some(before),
                now: Some(now),
                ..
            },
        ] = &altered[..]
        else {
            panic!("{altered:?}");
        };
        assert_eq!(before.names, ["Mã", "Các bước", "Kết quả mong đợi"]);
        assert_eq!(now.names, ["Mã", "Tên", "Các bước", "Kết quả mong đợi"]);
        assert_eq!(
            now.text,
            "TC_01 | Đặt lịch | 1. Mở lịch\u{2028}2. Bấm Đặt | Có mã"
        );
        assert_eq!(before.lines(), "TC_01 | 1. Mở lịch\n2. Bấm Đặt | Có mã");
    }

    #[test]
    fn a_history_and_facts_are_no_changes_of_a_document() {
        let sample = Sample::new();
        let text = "# SRS\n\n| Thông tin | Nội dung |\n|---|---|\n| Phiên bản | 0.1 |\n\n## Phạm vi\n\nĐặt lịch.\n";
        sample.save("SRS.docx", text, 9);
        sample.save("SRS.docx", &text.replace("| 0.1 |", "| 0.2 |"), 5);
        assert!(sample.altered("SRS.docx", 1).is_empty());
    }
}
