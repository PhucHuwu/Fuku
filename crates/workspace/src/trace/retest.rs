//! Which tests to run once more after a change, and why. Everything follows from ids, versions and earlier results, so
//! that each choice has a reason that people can check.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
    sync::Arc,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    Altered, Place, Read, Subject, Told, Writings, is_record, is_test, kind, main_part, number,
    numbers,
};
use crate::{
    About, Choice, Document, Fate, Mark, Outcome, Pick, Project, Result, Run, Wording, checks::ID,
};

/// Letters that the agent reads about one change, and about everything together.
const TOLD: usize = 800;
const LONGEST_REPORT: usize = 30_000;
const LONGEST_REASON: usize = 160;

/// What the project is compared with.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Since {
    /// The documents as they were when this run began, by its id.
    Run(String),
    Baseline(String),
}

/// Why a test is chosen, or why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cause {
    /// It failed when it was last run.
    Failed,
    /// Something was in the way when it was last run.
    Blocked,
    /// Nobody got to it in the run that is compared with.
    Open,
    /// The test is new.
    New,
    /// The test reads differently.
    Reworded,
    /// The user has named the requirement.
    Named,
    /// The requirement has changed.
    Changed,
    /// The requirement is new.
    Added,
    /// The requirement builds on one that has changed.
    Related,
    /// The same, but another test is enough for it. This one is not chosen.
    Covered,
    /// The requirement is gone. The test has to be corrected, not run.
    Gone,
    /// The agent has chosen it, in the words of `id`.
    Judged,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Reason {
    pub cause: Cause,
    /// The requirement. The run, for a result.
    #[serde(default)]
    pub id: String,
    /// The changed requirement behind it, the test that covers it, or the bug.
    #[serde(default)]
    pub other: String,
}

/// What came out when a test was last run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Last {
    pub run: String,
    pub mark: Mark,
    pub time: u64,
}

/// A test, and whether it should be run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Candidate {
    pub document: String,
    pub version: u32,
    /// Its place among the tests of the document.
    pub at: usize,
    pub id: String,
    pub title: String,
    pub group: Vec<String>,
    pub priority: String,
    pub chosen: bool,
    pub why: Vec<Reason>,
    /// Requirements that have changed since the test was written.
    pub late: Vec<String>,
    pub last: Option<Last>,
}

/// A requirement that has changed, that the user has named, or that builds on one of those.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Touched {
    #[serde(flatten)]
    pub about: Subject,
    /// `Same` when only the user or another requirement brought it here.
    pub fate: Fate,
    pub before: Option<Told>,
    pub now: Option<Told>,
    pub named: bool,
    /// What it builds on.
    pub through: Vec<String>,
    /// How many tests name it.
    pub tests: usize,
    /// Whether tests name things of its kind.
    pub testable: bool,
}

/// A test that the agent takes into a run.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Wanted {
    /// The document with the test, for example `Test case.xlsx`
    pub document: String,
    /// ID of the test, or its title when it has none
    pub id: String,
    /// Why it is run again, in under 12 words in the language of the user
    #[serde(default)]
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Proposal {
    /// What it is compared with. Empty when that is nothing.
    pub since: String,
    /// All tests, in their order.
    pub tests: Vec<Candidate>,
    pub touched: Vec<Touched>,
    /// Chapters that have changed and have no id, so that no test can be found for them.
    pub chapters: Vec<Subject>,
    /// Files with requirements. Fuku does not know what they said before.
    pub files: Vec<String>,
    /// All requirements that the user can name.
    pub requirements: Vec<Subject>,
}

/// The project as it was.
enum Before {
    Nothing,
    Run(Box<Run>),
    /// With the names that documents have now, and the ones that they had.
    Baseline(Arc<Project>, BTreeMap<String, String>),
}

impl Before {
    fn document(&self, project: &Project, name: &str) -> Option<Document> {
        match self {
            Self::Nothing => None,
            Self::Run(run) => {
                let history = project.documents.history(name);
                let mut known = history.iter().rev();
                let known = known.find(|version| version.changed <= run.started)?;
                project.documents.load(name, Some(known.version)).ok()
            }
            Self::Baseline(project, names) => project.documents.load(names.get(name)?, None).ok(),
        }
    }

    fn tests(&self, project: &Project, name: &str) -> Vec<Wording> {
        let Some(document) = self.document(project, name) else {
            return Vec::new();
        };
        let found = match self {
            Self::Nothing => Ok(Vec::new()),
            Self::Run(_) => project.wordings(name, Some(document.version)),
            Self::Baseline(project, _) => project.wordings(&document.name, None),
        };
        let mut found = found.unwrap_or_default();
        // What was run counts, even if it was taken over from a later version.
        if let Self::Run(run) = self {
            let run = run.tests.iter().filter(|test| test.document == name);
            for test in run {
                match found.iter_mut().find(|one| one.same(&test.wording)) {
                    Some(known) => known.clone_from(&test.wording),
                    None => found.push(test.wording.clone()),
                }
            }
        }
        found
    }
}

/// Whether a test asks for the same.
fn alike(one: &Wording, other: &Wording) -> bool {
    let words = |test: &Wording| {
        let steps = test.steps.iter();
        let steps = steps.flat_map(|step| [&step.action, &step.data, &step.expected]);
        let all = [&test.title, &test.before].into_iter().chain(steps);
        all.map(|text| number(text)).collect::<Vec<_>>()
    };
    words(one) == words(other)
}

/// How much a priority matters, whatever words the team has for it.
fn weight(priority: &str) -> u8 {
    let priority = priority.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| priority.contains(word));
    if has(&["cao", "high", "critical", "khẩn", "nghiêm", "p0", "p1"]) {
        2
    } else if has(&["thấp", "low", "minor", "p3", "p4"]) {
        0
    } else {
        1
    }
}

/// The smallest choice that names everything, as far as taking the best one each time finds it. Returns places in
/// `names`, each with what it was taken for.
fn cover<'a>(
    names: &[BTreeSet<&'a str>],
    mut open: BTreeSet<&'a str>,
    rank: impl Fn(usize) -> u8,
) -> Vec<(usize, BTreeSet<&'a str>)> {
    let mut taken = Vec::new();
    while !open.is_empty() {
        let count = |at: usize| names[at].intersection(&open).count();
        let best = (0..names.len()).max_by_key(|&at| (count(at), rank(at), Reverse(at)));
        let Some(best) = best.filter(|&at| count(at) > 0) else {
            break;
        };
        let new: BTreeSet<&str> = names[best].intersection(&open).copied().collect();
        open.retain(|id| !new.contains(id));
        taken.push((best, new));
    }
    taken
}

impl Read {
    fn own(&self) -> bool {
        !self.versions.is_empty()
    }
}

impl Project {
    fn before(self: &Arc<Self>, since: Option<&Since>) -> Result<(String, Before)> {
        Ok(match since {
            None => (String::new(), Before::Nothing),
            Some(Since::Run(id)) => {
                let run = self.run(id)?.run;
                (run.about.name.clone(), Before::Run(run.into()))
            }
            Some(Since::Baseline(id)) => {
                let baseline = self.baselines().into_iter().find(|one| one.id == *id);
                let baseline = baseline.ok_or("Không còn baseline này.")?;
                let names = baseline.documents.into_iter();
                let names = names.map(|kept| (kept.now, kept.name)).collect();
                (
                    baseline.name,
                    Before::Baseline(self.open_baseline(id)?, names),
                )
            }
        })
    }

    /// What has changed in the documents: requirements by their ids, and chapters without one.
    fn shifted(
        &self,
        all: &Writings,
        before: &Before,
    ) -> (BTreeMap<String, Touched>, Vec<Subject>) {
        let mut touched: BTreeMap<String, Touched> = BTreeMap::new();
        let mut chapters = Vec::new();
        let owners: BTreeSet<usize> = all.requirements().map(|(_, place)| place.0).collect();
        let mut note = |about: Subject, altered: Altered| {
            let Altered { before, now, .. } = altered;
            let fate = match (&before, &now) {
                (None, _) => Fate::New,
                (_, None) => Fate::Gone,
                _ => Fate::Changed,
            };
            touched.entry(about.id.clone()).or_insert(Touched {
                about,
                fate,
                before,
                now,
                named: false,
                through: Vec::new(),
                tests: 0,
                testable: false,
            });
        };
        let reads = all.reads.iter().enumerate().filter(|(_, read)| read.own());
        let mut details = Vec::new();
        for (at, read) in reads {
            let Ok(now) = self.documents.load(&read.name, None) else {
                continue;
            };
            let old = before.document(self, &read.name);
            let known = old.is_some();
            let old = old.unwrap_or_else(|| Document {
                text: String::new(),
                ..now.clone()
            });
            if old.text == now.text {
                continue;
            }
            for altered in self.altered_between(old, now) {
                let about = Subject {
                    id: altered.id.clone(),
                    name: altered.name.clone(),
                    document: read.name.clone(),
                    place: None,
                };
                if altered.id.is_empty() {
                    if known && owners.contains(&at) && !read.tests && !altered.name.is_empty() {
                        chapters.push(about);
                    }
                    continue;
                }
                match all.places.get(&altered.id) {
                    Some(place) if !all.requirement(*place) => {}
                    Some(place) if place.0 == at => note(about, altered),
                    // The same requirement in more detail, such as in a solution design.
                    Some(_) => {
                        let part = main_part(&read.parts, &altered.id);
                        let section = part.is_some_and(|part| part.level > 0);
                        if known && section && !read.tests {
                            details.push((about, altered));
                        }
                    }
                    None => {
                        let told = altered.before.as_ref();
                        let head = told.map(|told| told.names.join(" | "));
                        let test = is_test(&altered.id, &head.unwrap_or_default());
                        if !test && !is_record(&altered.id) && !read.tests {
                            note(about, altered);
                        }
                    }
                }
            }
        }
        // What the requirement itself says comes first.
        for (about, altered) in details {
            note(about, altered);
        }
        (touched, chapters)
    }

    /// The ids that each test names, and whether it stands in a document of its own.
    fn names_of(all: &Writings, document: &str, test: &Wording) -> BTreeSet<String> {
        let groups = test.group.iter().map(|name| &name[..]);
        let texts = [&test.about[..]].into_iter().chain(groups);
        let ids = texts.flat_map(|text| ID.find_iter(text).map(|id| id.as_str().to_string()));
        let mut names: BTreeSet<String> = ids.collect();
        let read = all.reads.iter().find(|read| read.name == document);
        let parts = read.into_iter().flat_map(|read| &read.parts);
        for part in parts.filter(|part| !test.id.is_empty() && part.id == test.id) {
            names.extend(part.named.iter().cloned());
        }
        names.remove(&test.id);
        names
    }

    /// What came out last for each test that was ever run. Skipped tests say nothing.
    fn lasts(&self) -> HashMap<(String, String), (Wording, Outcome, String)> {
        let mut found: HashMap<_, (Wording, Outcome, String)> = HashMap::new();
        for run in self.runs.all() {
            for test in run.tests {
                let Some(outcome) = test.outcome.filter(|one| one.mark != Mark::Skipped) else {
                    continue;
                };
                let key = (test.document, test.wording.key());
                let newer = |known: &(Wording, Outcome, String)| known.1.time >= outcome.time;
                if !found.get(&key).is_some_and(newer) {
                    found.insert(key, (test.wording, outcome, run.about.name.clone()));
                }
            }
        }
        found
    }

    /// The tests to run again because of what has changed since something, and because of requirements that the user
    /// names, such as those whose code was changed.
    pub fn retest(self: &Arc<Self>, since: Option<&Since>, named: &[String]) -> Result<Proposal> {
        let all = Writings::new(self.read_all());
        let (since, before) = self.before(since)?;
        let (mut touched, chapters) = match before {
            Before::Nothing => Default::default(),
            _ => self.shifted(&all, &before),
        };
        for id in named {
            let place = all.places.get(id).filter(|place| all.requirement(**place));
            let place = *place.ok_or_else(|| format!("Không tài liệu nào mô tả {id}."))?;
            touched
                .entry(id.clone())
                .or_insert_with(|| all.untouched(place))
                .named = true;
        }

        let books = self.testable();
        let tests: Vec<(&str, u32, usize, &Wording)> = books
            .iter()
            .flat_map(|book| {
                let tests = book.tests.iter().enumerate();
                tests.map(|(at, test)| (&book.document[..], book.version, at, test))
            })
            .collect();
        let names: Vec<BTreeSet<String>> = tests
            .iter()
            .map(|(document, _, _, test)| Self::names_of(&all, document, test))
            .collect();
        let count = |id: &str| names.iter().filter(|names| names.contains(id)).count();
        let tested: BTreeSet<&str> = names.iter().flatten().map(|id| kind(id)).collect();

        // What builds on something that has changed. What is gone is no longer named.
        let direct: BTreeSet<String> = touched.keys().cloned().collect();
        for (id, place) in all.requirements() {
            if direct.contains(id) || count(id) == 0 {
                continue;
            }
            let text = &all.part(place).text;
            let ids = ID.find_iter(text).map(|found| found.as_str());
            let through: BTreeSet<&str> = ids.filter(|one| direct.contains(*one)).collect();
            if !through.is_empty() {
                let mut one = all.untouched(place);
                one.through = through.into_iter().map(Into::into).collect();
                touched.insert(id.into(), one);
            }
        }
        for (id, one) in &mut touched {
            one.tests = count(id);
            one.testable = one.fate != Fate::Gone && tested.contains(kind(id));
        }

        let lasts = self.lasts();
        let mut old: HashMap<&str, Vec<Wording>> = HashMap::new();
        let mut candidates = Vec::new();
        for ((document, version, at, test), names) in tests.iter().zip(&names) {
            let last = lasts.get(&(document.to_string(), test.key()));
            let mut why = Vec::new();
            let mut because = |cause, id: &str, other: &str| {
                why.push(Reason {
                    cause,
                    id: id.into(),
                    other: other.into(),
                });
            };
            match last {
                Some((_, outcome, run)) if outcome.mark == Mark::Failed => {
                    because(Cause::Failed, run, &outcome.bug);
                }
                Some((_, outcome, run)) if outcome.mark == Mark::Blocked => {
                    because(Cause::Blocked, run, "");
                }
                _ => {}
            }
            if let Before::Run(run) = &before {
                let mut tests = run.tests.iter();
                let open = tests.any(|one| {
                    one.document == *document && one.wording.same(test) && one.outcome.is_none()
                });
                if open && last.is_none_or(|(_, outcome, _)| outcome.time < run.started) {
                    because(Cause::Open, &run.about.name, "");
                }
            }
            // A test that has passed as it reads now is not new any more.
            let passed = last.is_some_and(|(wording, outcome, _)| {
                outcome.mark == Mark::Passed && alike(wording, test)
            });
            if !passed && !matches!(before, Before::Nothing) {
                let old = old
                    .entry(document)
                    .or_insert_with(|| before.tests(self, document));
                match old.iter().find(|one| one.same(test)) {
                    None => because(Cause::New, "", ""),
                    Some(one) if !alike(one, test) => because(Cause::Reworded, "", ""),
                    Some(_) => {}
                }
            }
            for id in names {
                let Some(one) = touched.get(id) else { continue };
                if one.named {
                    because(Cause::Named, id, "");
                }
                match one.fate {
                    Fate::New => because(Cause::Added, id, ""),
                    Fate::Changed => because(Cause::Changed, id, ""),
                    Fate::Gone => because(Cause::Gone, id, ""),
                    Fate::Same => {}
                }
                // Nothing else tests what has changed.
                for other in &one.through {
                    if touched.get(other).is_some_and(|other| other.tests == 0) {
                        because(Cause::Related, id, other);
                    }
                }
            }
            candidates.push(Candidate {
                document: document.to_string(),
                version: *version,
                at: *at,
                id: test.id.clone(),
                title: test.title.clone(),
                group: test.group.clone(),
                priority: test.priority.clone(),
                chosen: why.iter().any(|reason| reason.cause != Cause::Gone),
                why,
                late: self.late(&all, document, &test.id, names, &touched),
                last: last.map(|(_, outcome, run)| Last {
                    run: run.clone(),
                    mark: outcome.mark,
                    time: outcome.time,
                }),
            });
        }
        represent(&mut candidates, &names, &touched);
        for candidate in &mut candidates {
            candidate.why.sort();
            candidate.why.dedup();
        }
        let files = all.requirements().map(|(_, place)| &all.reads[place.0]);
        let files: BTreeSet<&str> = files
            .filter(|read| !read.own())
            .map(|read| &read.name[..])
            .collect();
        let mut requirements: Vec<(&str, Place)> = all.requirements().collect();
        requirements.sort_by_key(|(id, place)| (place.0, kind(id), numbers(id)));
        let mut touched: Vec<Touched> = touched.into_values().collect();
        touched.sort_by_key(|one| {
            (
                !one.through.is_empty(),
                kind(&one.about.id).to_string(),
                numbers(&one.about.id),
            )
        });
        Ok(Proposal {
            since,
            tests: candidates,
            touched,
            chapters,
            files: match before {
                Before::Nothing => Vec::new(),
                _ => files.into_iter().map(Into::into).collect(),
            },
            requirements: requirements
                .into_iter()
                .map(|(_, place)| all.reads[place.0].subject(all.part(place)))
                .collect(),
        })
    }

    /// The changed requirements that a test was written before.
    fn late(
        &self,
        all: &Writings,
        document: &str,
        test: &str,
        names: &BTreeSet<String>,
        touched: &BTreeMap<String, Touched>,
    ) -> Vec<String> {
        let from = all.reads.iter().position(|read| read.name == document);
        let Some(from) = from.filter(|_| !test.is_empty()) else {
            return Vec::new();
        };
        let changed = names.iter().filter(|id| {
            touched
                .get(*id)
                .is_some_and(|one| one.fate == Fate::Changed)
        });
        changed
            .filter(|id| {
                let place = all.places.get(*id).filter(|place| place.0 != from);
                place.is_some_and(|place| {
                    let to = (&all.reads[place.0], &id[..]);
                    self.since((&all.reads[from], test), to).is_some()
                })
            })
            .cloned()
            .collect()
    }
}

/// Takes as few tests as possible for requirements that only build on what has changed.
fn represent(
    candidates: &mut [Candidate],
    names: &[BTreeSet<String>],
    touched: &BTreeMap<String, Touched>,
) {
    let related = || touched.iter().filter(|(_, one)| !one.through.is_empty());
    let about: Vec<BTreeSet<&str>> = names
        .iter()
        .map(|names| {
            let ids = related().map(|(id, _)| &id[..]);
            ids.filter(|id| names.contains(*id)).collect()
        })
        .collect();
    let chosen = |candidates: &[Candidate], id: &str| {
        let mut all = candidates.iter().zip(&about);
        all.find(|(one, about)| one.chosen && about.contains(id))
            .map(|(one, _)| one.called().to_string())
    };
    let open: BTreeSet<&str> = related()
        .map(|(id, _)| &id[..])
        .filter(|id| chosen(candidates, id).is_none())
        .collect();
    let taken = cover(&about, open, |at| weight(&candidates[at].priority));
    for (at, ids) in taken {
        candidates[at].chosen = true;
        for id in ids {
            candidates[at].why.push(Reason {
                cause: Cause::Related,
                id: id.into(),
                other: touched[id].through.join(", "),
            });
        }
    }
    let covered: BTreeMap<&str, String> = related()
        .filter_map(|(id, _)| Some((&id[..], chosen(candidates, id)?)))
        .collect();
    for (one, about) in candidates.iter_mut().zip(&about) {
        if one.chosen {
            continue;
        }
        let covered = about.iter().filter_map(|id| Some((*id, covered.get(id)?)));
        one.why.extend(covered.map(|(id, other)| Reason {
            cause: Cause::Covered,
            id: id.into(),
            other: other.clone(),
        }));
    }
}

impl Writings {
    /// A requirement that says the same as before.
    fn untouched(&self, place: Place) -> Touched {
        Touched {
            about: self.reads[place.0].subject(self.part(place)),
            fate: Fate::Same,
            before: None,
            now: None,
            named: false,
            through: Vec::new(),
            tests: 0,
            testable: false,
        }
    }
}

impl Candidate {
    fn called(&self) -> &str {
        if self.id.is_empty() {
            &self.title
        } else {
            &self.id
        }
    }
}

impl Reason {
    /// In the words of a report.
    pub(crate) fn told(&self) -> String {
        let Self { cause, id, other } = self;
        match cause {
            Cause::Failed if other.is_empty() => format!("Fail ở {id}"),
            Cause::Failed => format!("Fail ở {id} ({other})"),
            Cause::Blocked => format!("Blocked ở {id}"),
            Cause::Open => format!("Chưa chạy ở {id}"),
            Cause::New => "Test mới".into(),
            Cause::Reworded => "Nội dung test đã đổi".into(),
            Cause::Named => format!("{id} bị ảnh hưởng"),
            Cause::Changed => format!("{id} đã đổi"),
            Cause::Added => format!("{id} là yêu cầu mới"),
            Cause::Related => format!("{id} dựa vào {other}"),
            Cause::Covered => format!("{id} đã có {other}"),
            Cause::Gone => format!("{id} không còn"),
            Cause::Judged => id.clone(),
        }
    }

    fn for_agent(&self) -> String {
        let Self { cause, id, other } = self;
        match cause {
            Cause::Failed => format!("failed in the run \"{id}\" {other}")
                .trim_end()
                .into(),
            Cause::Blocked => format!("blocked in the run \"{id}\""),
            Cause::Open => format!("not run yet in \"{id}\""),
            Cause::New => "new test".into(),
            Cause::Reworded => "the test itself has changed".into(),
            Cause::Named => format!("tests {id}, which you named"),
            Cause::Changed => format!("tests {id}, which has changed"),
            Cause::Added => format!("tests {id}, which is new"),
            Cause::Related => format!("tests {id}, which builds on {other}"),
            Cause::Covered => format!("{id} is represented by {other}"),
            Cause::Gone => format!("names {id}, which is gone"),
            Cause::Judged => id.clone(),
        }
    }
}

fn shortened(text: &str) -> String {
    let text = text.replace('\n', " / ");
    match text.char_indices().nth(TOLD) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

impl Project {
    /// By the name of a run or a baseline. The newest one of them when there is no name.
    fn since_named(&self, name: &str) -> Result<Option<Since>> {
        let (runs, baselines) = (self.runs(), self.baselines());
        let name = name.trim();
        if name.is_empty() {
            // One that has only been prepared says nothing yet.
            let run = runs.iter().find(|run| run.counts.open() < run.counts.all);
            let run = run.map(|run| Since::Run(run.id.clone()));
            let baseline = baselines.first();
            return Ok(run.or_else(|| baseline.map(|one| Since::Baseline(one.id.clone()))));
        }
        let run = runs.iter().find(|run| run.about.name == name);
        let run = run.map(|run| Since::Run(run.id.clone()));
        let baseline = baselines.iter().find(|one| one.name == name);
        let found = run.or_else(|| baseline.map(|one| Since::Baseline(one.id.clone())));
        found.map(Some).ok_or_else(|| {
            let runs = runs.iter().map(|run| &run.about.name[..]);
            let names: Vec<&str> = runs
                .chain(baselines.iter().map(|one| &one.name[..]))
                .collect();
            format!(
                "There is no test run or baseline \"{name}\". There are: {}",
                names.join("; ")
            )
        })
    }

    /// Starts a run with the tests that the agent has chosen.
    pub(crate) fn prepare_run(&self, name: &str, since: &str, wanted: &[Wanted]) -> Result<String> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !since.trim().is_empty() {
            self.since_named(since)?;
        }
        let mut picks: Vec<Pick> = Vec::new();
        let mut unknown = Vec::new();
        let books = self.testable();
        for Wanted {
            document,
            id,
            reason,
        } in wanted
        {
            let id = id.trim();
            let book = books.iter().find(|book| book.document == *document);
            let at = book.and_then(|book| {
                let tests = || book.tests.iter();
                let with_id = tests().position(|test| !id.is_empty() && test.id == id);
                with_id.or_else(|| tests().position(|test| !id.is_empty() && test.title == id))
            });
            let Some((book, at)) = book.zip(at) else {
                unknown.push(format!("{id} ({document})"));
                continue;
            };
            let place = picks.iter().position(|pick| pick.document == *document);
            let place = place.unwrap_or_else(|| {
                picks.push(Pick {
                    document: document.clone(),
                    version: book.version,
                    at: Vec::new(),
                    why: Vec::new(),
                });
                picks.len() - 1
            });
            let pick = &mut picks[place];
            if !pick.at.contains(&at) {
                pick.at.push(at);
                let reason = reason.split_whitespace().collect::<Vec<_>>().join(" ");
                let judged = (!reason.is_empty()).then_some(Reason {
                    cause: Cause::Judged,
                    id: reason.chars().take(LONGEST_REASON).collect(),
                    other: String::new(),
                });
                pick.why.push(judged.into_iter().collect());
            }
        }
        if !unknown.is_empty() {
            return Err(format!(
                "Nothing was created, as these tests do not exist: {}. Take documents and IDs from tests_to_repeat or the document.",
                unknown.join("; ")
            ));
        }
        let count: usize = picks.iter().map(|pick| pick.at.len()).sum();
        let known = self.runs().into_iter().find(|run| run.about.name == name);
        if known.is_some() {
            return Err(format!(
                "There is a test run \"{name}\" already. Choose another name."
            ));
        }
        let last = self.runs().into_iter().next().map(|run| run.about);
        let about = About {
            name: name.clone(),
            build: String::new(),
            ..last.unwrap_or_default()
        };
        self.start_run(about, &Choice::Changes(since.trim().into(), picks))?;
        Ok(format!(
            "The run \"{name}\" with {count} tests is ready. The user opens it with the card in the chat or on the page \"Test run\", and marks the results there."
        ))
    }

    /// The same for the agent, in words.
    pub(crate) fn describe_retest(
        self: &Arc<Self>,
        since: &str,
        named: &[String],
    ) -> Result<String> {
        let since = self.since_named(since)?;
        let found = self.retest(since.as_ref(), named)?;
        if found.tests.is_empty() {
            return Ok("The project has no test cases yet.".into());
        }
        let (chosen, others): (Vec<_>, Vec<_>) = found.tests.iter().partition(|one| one.chosen);
        let mut text = match &found.since[..] {
            "" => "There is no test run and no baseline to compare with, so only requirements that you name and earlier failures count.".into(),
            name => format!("Compared with \"{name}\"."),
        };
        let _ = writeln!(
            text,
            " {} of {} tests are proposed.",
            chosen.len(),
            found.tests.len()
        );
        let (related, direct): (Vec<&Touched>, Vec<&Touched>) = {
            let touched = found.touched.iter();
            touched.partition(|one| !one.through.is_empty())
        };
        if !direct.is_empty() {
            text.push_str("\nRequirements that have changed or that you named:\n");
        }
        for one in direct {
            let Subject {
                id, name, document, ..
            } = &one.about;
            let fate = match one.fate {
                Fate::New => "new",
                Fate::Gone => "gone",
                Fate::Changed => "changed",
                Fate::Same => "named by you, its text is the same",
            };
            let _ = write!(
                text,
                "- {id} {name} ({document}): {fate}, {} tests",
                one.tests
            );
            if one.testable && one.tests == 0 {
                text.push_str(", NO TEST covers it");
            }
            text.push('\n');
            let told = |told: &Option<Told>| told.as_ref().map(Told::lines).unwrap_or_default();
            let (mut before, mut now) = (told(&one.before), told(&one.now));
            if one.fate == Fate::Changed {
                let (old, new) = super::differences(&before, &now);
                (before, now) = (old.join("\n"), new.join("\n"));
            }
            for (word, part) in [("before", before), ("now", now)] {
                if !part.is_empty() && text.len() < LONGEST_REPORT / 2 {
                    let _ = writeln!(text, "  {word}: {}", shortened(&part));
                }
            }
        }
        if !related.is_empty() {
            text.push_str("\nRequirements that build on them:\n");
        }
        for one in related {
            let through = one.through.join(", ");
            let _ = writeln!(text, "- {} {} ← {through}", one.about.id, one.about.name);
        }
        let mut list = |title: &str, tests: &[&Candidate]| {
            if tests.is_empty() {
                return;
            }
            let _ = writeln!(text, "\n{title}");
            for (at, one) in tests.iter().enumerate() {
                if text.len() > LONGEST_REPORT {
                    let _ = writeln!(text, "- … and {} more", tests.len() - at);
                    break;
                }
                let why: Vec<String> = one.why.iter().map(Reason::for_agent).collect();
                let _ = write!(text, "- {} {} ({})", one.id, one.title, one.document);
                if !one.priority.is_empty() {
                    let _ = write!(text, " [{}]", one.priority);
                }
                let _ = write!(text, ": {}", why.join("; "));
                if !one.late.is_empty() {
                    let _ = write!(
                        text,
                        "; WRITTEN BEFORE {} changed, correct it first",
                        one.late.join(", ")
                    );
                }
                text.push('\n');
            }
        };
        list("Tests to run again:", &chosen);
        let gone = |one: &&&Candidate| one.why.iter().any(|why| why.cause == Cause::Gone);
        let gone: Vec<&Candidate> = others.iter().filter(gone).copied().collect();
        list("Tests to correct or delete instead of running them:", &gone);
        let covered = |one: &&&Candidate| one.why.iter().any(|why| why.cause == Cause::Covered);
        let covered: Vec<&Candidate> = others.iter().filter(covered).copied().collect();
        list("Left out, as another test represents them:", &covered);
        if !found.chapters.is_empty() {
            let names = found.chapters.iter();
            let names = names.map(|one| format!("{} ({})", one.name, one.document));
            let _ = writeln!(
                text,
                "\nThese chapters have changed, but have no ID, so no test is found for them: {}. Read them with list_changes or read_document and decide yourself.",
                names.collect::<Vec<_>>().join("; ")
            );
        }
        if !found.files.is_empty() {
            let _ = writeln!(
                text,
                "\nThese files hold requirements, and Fuku cannot tell whether they have changed: {}. Ask the user.",
                found.files.join("; ")
            );
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
