//! Test runs: somebody goes through test cases, and says what came out. A run keeps the texts of its tests, so that
//! a later change of the document does not change what was tested.

use std::{
    cmp::Reverse,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::{
    Deleted, Kind, Project, Result, Trash,
    cases::{self, Case},
    conversation::now,
    files::whole,
    markdown::parse,
    trace::retest::Reason,
};

mod report;

const RUNS: &str = "runs";
const LONGEST_NAME: usize = 80;
/// More in one run helps nobody, and every mark writes all of it.
const MOST_TESTS: usize = 5000;
const MOST_PICTURES: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Passed,
    Failed,
    /// Something else was in the way.
    Blocked,
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
}

/// What came out when a test was run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub mark: Mark,
    /// What happened instead, or why it was not run.
    #[serde(default)]
    pub actual: String,
    /// The step that went wrong, from 0.
    #[serde(default)]
    pub step: Option<usize>,
    #[serde(default)]
    pub severity: Option<Severity>,
    /// Paths of pictures in the project.
    #[serde(default)]
    pub pictures: Vec<String>,
    /// The id of the bug. Fuku gives it.
    #[serde(default)]
    pub bug: String,
    /// Seconds since 1970. Fuku sets it.
    #[serde(default)]
    pub time: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Instruction {
    pub action: String,
    pub data: String,
    pub expected: String,
}

/// What a test case says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wording {
    /// Empty when the document gives none.
    pub id: String,
    /// Names of the chapter and the groups that it stands in.
    pub group: Vec<String>,
    pub title: String,
    /// What it tests, mostly ids of requirements.
    pub about: String,
    pub before: String,
    pub steps: Vec<Instruction>,
    pub priority: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Test {
    pub document: String,
    #[serde(flatten)]
    pub wording: Wording,
    /// Nothing as long as it has not been run.
    pub outcome: Option<Outcome>,
    /// What came out in the run that this one repeats.
    #[serde(default)]
    pub earlier: Option<Outcome>,
    /// Why it was chosen because of a change.
    #[serde(default)]
    pub why: Vec<Reason>,
}

/// What the user says about a run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub name: String,
    /// The version of the software that is tested.
    #[serde(default)]
    pub build: String,
    /// Where it runs: browser, system, server.
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub tester: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    #[serde(flatten)]
    pub about: About,
    /// Seconds since 1970.
    pub started: u64,
    /// When the user said that it is over.
    #[serde(default)]
    pub finished: Option<u64>,
    /// The name of the run that this one repeats.
    #[serde(default)]
    pub repeats: Option<String>,
    /// The name of the run or the baseline whose changes the tests were chosen for.
    #[serde(default)]
    pub since: Option<String>,
    pub tests: Vec<Test>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub all: usize,
    pub passed: usize,
    pub failed: usize,
    pub blocked: usize,
    pub skipped: usize,
}

/// A run in the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Listing {
    pub id: String,
    #[serde(flatten)]
    pub about: About,
    pub started: u64,
    pub finished: Option<u64>,
    pub repeats: Option<String>,
    pub counts: Counts,
    /// When something was last marked.
    pub changed: u64,
}

/// A run as the user works with it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Opened {
    #[serde(flatten)]
    pub run: Run,
    /// Places of tests without a result that read differently in their document now.
    pub stale: Vec<usize>,
}

/// A document with tests to choose from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Testable {
    pub document: String,
    pub version: u32,
    pub tests: Vec<Wording>,
}

/// Tests of a document, by their places.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Pick {
    pub document: String,
    pub version: u32,
    pub at: Vec<usize>,
    /// Why each of them was chosen, if there is a reason.
    #[serde(default)]
    pub why: Vec<Vec<Reason>>,
}

/// Where the tests of a new run come from.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Documents(Vec<Pick>),
    /// The same because of what has changed since a run or a baseline, by its name.
    Changes(String, Vec<Pick>),
    /// Some tests of another run once more, by their places.
    Again(String, Vec<usize>),
}

pub(crate) struct Runs {
    folder: PathBuf,
    /// Each mark reads the run and writes it again.
    turn: Mutex<()>,
}

impl Counts {
    fn of<'a>(tests: impl IntoIterator<Item = &'a Test>) -> Self {
        let mut counts = Self::default();
        for test in tests {
            counts.all += 1;
            match test.outcome.as_ref().map(|outcome| outcome.mark) {
                Some(Mark::Passed) => counts.passed += 1,
                Some(Mark::Failed) => counts.failed += 1,
                Some(Mark::Blocked) => counts.blocked += 1,
                Some(Mark::Skipped) => counts.skipped += 1,
                None => {}
            }
        }
        counts
    }

    pub(crate) fn open(self) -> usize {
        self.all - self.passed - self.failed - self.blocked - self.skipped
    }
}

impl From<Case> for Wording {
    fn from(case: Case) -> Self {
        let group = case.places();
        let said = |step: &cases::Step| *step != cases::Step::default();
        let step = |step: cases::Step| Instruction {
            action: step.action,
            data: step.data,
            expected: step.expected,
        };
        Self {
            group,
            id: case.id,
            title: case.title,
            about: case.about,
            before: case.before,
            steps: case.steps.into_iter().filter(said).map(step).collect(),
            priority: case.priority,
        }
    }
}

impl Wording {
    /// What tells it from other tests of its document.
    pub(crate) fn key(&self) -> String {
        if self.id.is_empty() {
            format!("{}\n{}", self.group.join("\n"), self.title)
        } else {
            self.id.clone()
        }
    }

    /// Whether another text is about the same test.
    pub(crate) fn same(&self, other: &Self) -> bool {
        if self.id.is_empty() && other.id.is_empty() {
            self.title == other.title && self.group == other.group
        } else {
            self.id == other.id
        }
    }
}

impl About {
    fn checked(mut self) -> Result<Self> {
        for text in [
            &mut self.name,
            &mut self.build,
            &mut self.place,
            &mut self.tester,
        ] {
            *text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        if self.name.is_empty() {
            return Err("Hãy đặt tên cho test run.".into());
        }
        self.name = self.name.chars().take(LONGEST_NAME).collect();
        Ok(self)
    }
}

impl Run {
    fn listing(&self) -> Listing {
        let times = self.tests.iter().filter_map(|test| test.outcome.as_ref());
        let changed = times.map(|outcome| outcome.time).max();
        Listing {
            id: self.id.clone(),
            about: self.about.clone(),
            started: self.started,
            finished: self.finished,
            repeats: self.repeats.clone(),
            counts: Counts::of(&self.tests),
            changed: changed.unwrap_or(self.started),
        }
    }
}

fn bug_number(outcome: &Outcome) -> Option<usize> {
    outcome.bug.strip_prefix("BUG-")?.parse().ok()
}

impl Runs {
    pub(crate) fn new(own: &Path) -> Self {
        Self {
            folder: own.join(RUNS),
            turn: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        if id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Ok(self.folder.join(format!("{id}.json")))
        } else {
            Err("Không tìm thấy test run.".into())
        }
    }

    fn load(&self, id: &str) -> Result<Run> {
        let data = fs::read(self.file(id)?).map_err(|_| "Không tìm thấy test run.")?;
        serde_json::from_slice(&data).map_err(|_| "Test run này bị hỏng.".into())
    }

    fn save(&self, run: &Run) -> Result<()> {
        let file = self.file(&run.id)?;
        let data = serde_json::to_vec(run).map_err(|error| error.to_string())?;
        fs::create_dir_all(&self.folder)
            .and_then(|()| tempfile::NamedTempFile::new_in(&self.folder))
            .and_then(|temporary| {
                fs::write(temporary.path(), data)?;
                temporary.persist(file).map_err(|error| error.error)
            })
            .map_err(|error| format!("Không lưu được test run: {error}"))?;
        Ok(())
    }

    /// Newest first.
    pub(crate) fn all(&self) -> Vec<Run> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let read = |entry: fs::DirEntry| self.load(entry.path().file_stem()?.to_str()?).ok();
        let mut all: Vec<Run> = entries.filter_map(read).collect();
        all.sort_by_key(|run| Reverse(run.started));
        all
    }

    pub(crate) fn bring_back(&self, deleted: &Deleted, trash: &Trash) -> Result<String> {
        // The name in the trash is for the user, the file tells the id.
        let id = format!("{:016x}", rand::random::<u64>());
        trash.bring_back(&deleted.id, self.file(&id)?)?;
        let _turn = self.lock();
        let mut run = self.load(&id)?;
        run.id.clone_from(&id);
        self.save(&run)?;
        Ok(id)
    }
}

impl Project {
    pub(crate) fn wordings(&self, document: &str, version: Option<u32>) -> Result<Vec<Wording>> {
        let document = self.documents.load(document, version)?;
        if document.latex() {
            return Ok(Vec::new());
        }
        let blocks = parse(&document.text, &self.files).blocks;
        let found = cases::tests(&blocks);
        Ok(found.into_iter().map(Wording::from).collect())
    }

    /// Documents with test cases.
    pub fn testable(&self) -> Vec<Testable> {
        let read = |(document, version): (String, u32)| {
            let tests = self.wordings(&document, Some(version)).ok()?;
            (!tests.is_empty()).then_some(Testable {
                document,
                version,
                tests,
            })
        };
        self.documents
            .newest()
            .into_iter()
            .filter_map(read)
            .collect()
    }

    /// Newest first.
    pub fn runs(&self) -> Vec<Listing> {
        self.runs.all().iter().map(Run::listing).collect()
    }

    pub fn run(&self, id: &str) -> Result<Opened> {
        let run = self.runs.load(id)?;
        let stale = self.stale(&run);
        let stale = stale.into_iter().map(|(at, _)| at).collect();
        Ok(Opened { run, stale })
    }

    /// Tests without a result that read differently now, with their new texts.
    fn stale(&self, run: &Run) -> Vec<(usize, Wording)> {
        let mut known: Vec<(&str, Vec<Wording>)> = Vec::new();
        let mut found = Vec::new();
        for (at, test) in run.tests.iter().enumerate() {
            if test.outcome.is_some() || run.finished.is_some() {
                continue;
            }
            if !known.iter().any(|(name, _)| *name == test.document) {
                let now = self.wordings(&test.document, None).unwrap_or_default();
                known.push((&test.document, now));
            }
            let now = known.iter().find(|(name, _)| *name == test.document);
            let now = now.and_then(|(_, all)| all.iter().find(|one| one.same(&test.wording)));
            if let Some(new) = now.filter(|new| **new != test.wording) {
                found.push((at, new.clone()));
            }
        }
        found
    }

    /// Takes the new texts of tests that have no result yet.
    pub fn refresh_run(&self, id: &str) -> Result<Opened> {
        let turn = self.runs.lock();
        let mut run = self.runs.load(id)?;
        for (at, new) in self.stale(&run) {
            run.tests[at].wording = new;
        }
        self.runs.save(&run)?;
        drop(turn);
        self.run(id)
    }

    /// Returns the id of the new run.
    pub fn start_run(&self, about: About, choice: &Choice) -> Result<String> {
        let about = about.checked()?;
        let fresh = |document: &str, wording| Test {
            document: document.into(),
            wording,
            outcome: None,
            earlier: None,
            why: Vec::new(),
        };
        let (mut repeats, mut since) = (None, None);
        let mut tests = Vec::new();
        match choice {
            Choice::Documents(picks) | Choice::Changes(_, picks) => {
                if let Choice::Changes(name, _) = choice {
                    since = Some(name.clone()).filter(|name| !name.is_empty());
                }
                for pick in picks {
                    let all = self.wordings(&pick.document, Some(pick.version))?;
                    let chosen = all.into_iter().enumerate();
                    tests.extend(chosen.filter_map(|(at, one)| {
                        let place = pick.at.iter().position(|picked| *picked == at)?;
                        Some(Test {
                            why: pick.why.get(place).cloned().unwrap_or_default(),
                            ..fresh(&pick.document, one)
                        })
                    }));
                }
            }
            Choice::Again(id, places) => {
                let before = self.runs.load(id)?;
                repeats = Some(before.about.name);
                for (at, test) in before.tests.into_iter().enumerate() {
                    if !places.contains(&at) {
                        continue;
                    }
                    let mut again = fresh(&test.document, test.wording);
                    again.earlier = test.outcome;
                    tests.push(again);
                }
            }
        }
        if tests.is_empty() {
            return Err("Hãy chọn ít nhất một test case.".into());
        }
        if tests.len() > MOST_TESTS {
            return Err(format!(
                "Một test run có nhiều nhất {MOST_TESTS} test case."
            ));
        }
        let mut run = Run {
            id: format!("{:016x}", rand::random::<u64>()),
            about,
            started: now(),
            finished: None,
            repeats,
            since,
            tests,
        };
        // What was corrected since then is what has to be tested now.
        for (at, new) in self.stale(&run) {
            run.tests[at].wording = new;
        }
        let _turn = self.runs.lock();
        self.runs.save(&run)?;
        Ok(run.id)
    }

    /// Says what came out for some tests. Without an outcome, they have not been run.
    pub fn mark_tests(
        &self,
        id: &str,
        places: &[usize],
        outcome: Option<&Outcome>,
    ) -> Result<Opened> {
        let turn = self.runs.lock();
        let mut run = self.runs.load(id)?;
        if run.finished.is_some() {
            return Err("Test run này đã kết thúc. Hãy mở lại để sửa kết quả.".into());
        }
        if outcome.is_some_and(|outcome| outcome.pictures.len() > MOST_PICTURES) {
            return Err(format!("Mỗi test có nhiều nhất {MOST_PICTURES} ảnh."));
        }
        let mut next = None;
        for at in places {
            let Some(test) = run.tests.get(*at) else {
                return Err("Không tìm thấy test case này trong test run.".into());
            };
            let mut new = outcome.cloned();
            if let Some(new) = &mut new {
                new.actual = new.actual.trim().into();
                new.time = now();
                new.bug.clear();
                if new.mark == Mark::Failed {
                    // The same test that fails again has the same bug.
                    let known = [&test.outcome, &test.earlier];
                    let known = known.into_iter().flatten().find(|one| !one.bug.is_empty());
                    new.bug = match known {
                        Some(known) => known.bug.clone(),
                        None => {
                            let number = next.unwrap_or_else(|| self.next_bug(&run));
                            next = Some(number + 1);
                            format!("BUG-{number:02}")
                        }
                    };
                } else {
                    (new.step, new.severity) = (None, None);
                }
            }
            run.tests[*at].outcome = new;
        }
        self.runs.save(&run)?;
        drop(turn);
        self.run(id)
    }

    fn next_bug(&self, here: &Run) -> usize {
        let all = self.runs.all();
        let tests = all.iter().chain([here]).flat_map(|run| &run.tests);
        let outcomes = tests.flat_map(|test| [&test.outcome, &test.earlier]);
        let numbers = outcomes.flatten().filter_map(bug_number);
        numbers.max().unwrap_or(0) + 1
    }

    /// Changes what is said about a run, and whether it is over.
    pub fn change_run(&self, id: &str, about: About, finished: bool) -> Result<()> {
        let about = about.checked()?;
        let _turn = self.runs.lock();
        let mut run = self.runs.load(id)?;
        run.about = about;
        run.finished = finished.then(|| run.finished.unwrap_or_else(now));
        self.runs.save(&run)
    }

    /// Returns the id to bring it back with.
    pub fn delete_run(&self, id: &str) -> Result<String> {
        let _turn = self.runs.lock();
        let name = self.runs.load(id)?.about.name;
        self.trash.put(Kind::Run, &name, self.runs.file(id)?)
    }

    /// Copies a picture from anywhere, so that it stays with the run. Returns its path in the project.
    pub fn take_evidence(&self, file: &Path) -> Result<String> {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        // Like the names of other pictures, and never one that is left out of lists.
        let name = name.replace(['[', ']', ':', '|'], " ");
        let name = name.trim_matches([' ', '.']);
        let name = if name.is_empty() { "Ảnh" } else { name };
        self.files.paste(name, &whole(file)?)
    }

    /// They go on to know a document by its new name.
    pub(crate) fn rename_in_runs(&self, name: &str, new: &str) -> Result<()> {
        let _turn = self.runs.lock();
        for mut run in self.runs.all() {
            let tests = run.tests.iter_mut();
            let mut found = false;
            for test in tests.filter(|test| test.document == name) {
                test.document = new.into();
                found = true;
            }
            if found {
                self.runs.save(&run)?;
            }
        }
        Ok(())
    }

    /// For the agent: all runs, or one of them with every test.
    pub(crate) fn describe_runs(&self, name: &str) -> Result<String> {
        let all = self.runs.all();
        if all.is_empty() {
            return Ok("There are no test runs yet. The user starts one on the page \"Test run\", goes through the test cases there and marks each of them. You cannot run tests or mark them.".into());
        }
        let name = name.trim();
        if name.is_empty() {
            let mut text = String::from("Test runs, newest first:\n");
            for run in &all {
                let _ = writeln!(text, "- {}: {}", run.about.name, told(run));
            }
            text.push_str("Call this again with the name of a run to see each test.");
            return Ok(text);
        }
        let run = all.iter().find(|run| run.about.name == name);
        let run = run.ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|run| &run.about.name[..]).collect();
            format!(
                "There is no test run \"{name}\". There are: {}",
                names.join("; ")
            )
        })?;
        Ok(report::for_agent(run))
    }
}

/// A run in one line, for the agent.
fn told(run: &Run) -> String {
    let counts = Counts::of(&run.tests);
    let Counts {
        all,
        passed,
        failed,
        blocked,
        skipped,
    } = counts;
    let open = counts.open();
    let state = if run.finished.is_some() {
        "finished"
    } else {
        "still going on"
    };
    format!(
        "{state}, {all} tests: {passed} passed, {failed} failed, {blocked} blocked, {skipped} skipped, {open} not run"
    )
}

#[cfg(test)]
mod tests;
