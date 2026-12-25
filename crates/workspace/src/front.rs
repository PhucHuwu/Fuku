//! What Word files have before and around the text of a document: a cover, the history of its changes, words behind
//! every page. The user chooses them for the whole project or for one document.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, iter,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError},
};

use chrono::{DateTime, Datelike as _, Local};
use fuku_template::{
    house::{self, Change, Choices, Day, Facts, Field, House, Kind, Needs, Role},
    mark,
};
use regex::Regex;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    Document, Files, Project, Result, Stage,
    conversation::now,
    cover::{Cover, Design},
    markdown::without_sources,
    preface::Preface,
    templates::{Template, Templates, is_template},
    trace::Altered,
    word::{self, Look},
};

/// In the project, and beside the versions of a document.
pub(crate) const FRONT: &str = "front.json";
const TEMPLATES: &str = "templates";
/// These are the same for all documents of a project.
const SHARED: [Role; 4] = [
    Role::Project,
    Role::Customer,
    Role::Company,
    Role::ProjectCode,
];
const DRAFT: &str = "Bản nháp";
/// Stands behind the text of documents that nobody has approved.
const DRAFT_BEHIND: &str = "BẢN NHÁP";
const FIRST_CHANGE: &str = "Tạo mới";
/// Letters of a title that stand on one line of a cover.
const LONGEST_TITLE: usize = 32;
/// Letters behind the text. More would be too small to read.
const MOST_BEHIND: usize = 40;
/// Paragraphs, tables and so on that a preview shows.
const PREVIEWED: usize = 40;
/// How many parts a line of the history names.
const MOST_NAMED: usize = 6;

/// Words that stand behind the text of every page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Behind {
    #[default]
    None,
    /// Tells that it is a draft, until the user approves the document.
    Draft,
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    /// `plain`, `modern` and `official` are Fuku's own. Others are files of a company. Nothing for no cover.
    pub design: String,
    /// A picture of the project, for Fuku's own covers.
    pub logo: String,
    /// Of these covers, such as `#1f3a5f`. Nothing for that of slides.
    pub color: String,
    pub behind: Behind,
}

/// What all documents of a project have.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Common {
    chosen: Option<Chosen>,
    values: BTreeMap<Role, String>,
}

/// What only one document has.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Own {
    /// Nothing when it follows the project.
    chosen: Option<Chosen>,
    values: BTreeMap<Role, String>,
    /// Nothing until the user looks after it.
    changes: Option<Vec<Change>>,
    /// The version that the last line of the history is about.
    recorded: u32,
}

/// Everything that the user can choose and correct.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Front {
    pub chosen: Chosen,
    /// Whether it follows the project.
    pub everywhere: bool,
    pub values: BTreeMap<Role, String>,
    pub changes: Option<Vec<Change>>,
    /// Facts that stand in the text. To change them is to change the document.
    pub written: BTreeSet<Role>,
    /// Whether the history stands there, too.
    pub history: bool,
    /// Official papers have a form of their own, so they never follow the project.
    pub paper: bool,
    pub templates: Vec<Template>,
    /// That of Fuku's own covers when nobody has chosen another one.
    pub color: String,
    /// The first line of a history that nobody has written yet.
    pub first: Change,
    pub next: Next,
}

/// What the history can say about the changes since its last line.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Next {
    pub line: Change,
    /// The same for forms with a line for everything that was added, one for what was modified and so on.
    pub lines: Vec<Change>,
}

/// The same after the user has changed it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewFront {
    pub chosen: Chosen,
    pub everywhere: bool,
    pub values: BTreeMap<Role, String>,
    pub changes: Option<Vec<Change>>,
    /// About the file of a company.
    pub choices: Choices,
}

/// The first pages of a file, before it is written.
#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    #[serde(flatten)]
    pub front: house::Front,
    /// Facts that the file has a place for.
    pub roles: BTreeSet<Role>,
    /// The lines of the history, if the file shows it, and what it says about them.
    pub history: Option<Vec<Change>>,
    pub fields: BTreeSet<Field>,
    pub contents: bool,
    pub behind: Option<Words>,
}

/// Words behind the text, and their width and height on every page that has them, in points.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Words {
    pub text: String,
    pub sizes: Vec<Option<(f32, f32)>>,
}

/// What belongs to a project, and what the user has for all of them.
pub(crate) struct Fronts {
    /// Where Fuku keeps its files in the project.
    folder: PathBuf,
    /// Files of companies that the project uses. They go with it to other computers.
    own: Templates,
    library: OnceLock<Arc<Templates>>,
    /// The name of the user.
    author: Mutex<String>,
}

/// A version of a document with everything that is known about it.
struct Known {
    document: Document,
    paper: bool,
    /// Facts and lines of the history that stand in the text.
    written: BTreeMap<Role, String>,
    history: Option<Vec<Change>>,
    common: Common,
    own: Own,
    values: BTreeMap<Role, String>,
    stage: Option<Stage>,
    /// When this version was written, and the first one.
    day: Day,
    begun: Day,
}

/// A Word file that is not put together yet.
struct Parts {
    /// Nothing without a cover.
    house: Option<House>,
    content: Vec<u8>,
    facts: Facts,
    needs: Needs,
    contents: bool,
}

fn load<T: DeserializeOwned + Default>(file: &PathBuf) -> T {
    let data = fs::read(file).ok();
    let known = data.and_then(|data| serde_json::from_slice(&data).ok());
    known.unwrap_or_default()
}

fn store<T: Serialize>(file: &PathBuf, value: &T) -> Result<()> {
    let data = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    fs::write(file, data).map_err(|error| format!("Không lưu được bìa: {error}"))
}

/// The day on the calendar of the user, for seconds since 1970.
fn day(seconds: u64) -> Day {
    let time = DateTime::from_timestamp(seconds.try_into().unwrap_or_default(), 0);
    let day = time.unwrap_or_default().with_timezone(&Local);
    Day {
        year: day.year().try_into().unwrap_or_default(),
        month: day.month(),
        day: day.day(),
    }
}

fn written_day(day: Day) -> String {
    format!("{:02}/{:02}/{}", day.day, day.month, day.year)
}

/// The two parts of a long title stand on lines of their own.
fn title_lines(title: &str) -> String {
    if title.chars().count() > LONGEST_TITLE {
        return title.replacen(" – ", "\n", 1);
    }
    title.into()
}

fn trimmed(values: &BTreeMap<Role, String>, role: Role) -> &str {
    values.get(&role).map_or("", |value| value.trim())
}

/// The number after a version, such as 1.10 after 1.9.
fn next_version(version: &str) -> String {
    static LAST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*?)(\d+)(\D*)$").unwrap());
    let next = LAST.captures(version.trim()).and_then(|found| {
        let number: u32 = found[2].parse().ok()?;
        Some(format!(
            "{}{}{}",
            &found[1],
            number.checked_add(1)?,
            &found[3]
        ))
    });
    next.unwrap_or_else(|| "0.2".into())
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

/// Names what has changed, such as "UC05, UC06, phần Phạm vi".
fn named(parts: &[&Altered]) -> String {
    let mut names: Vec<String> = parts
        .iter()
        .take(MOST_NAMED)
        .map(|part| match (&part.id[..], &part.name[..]) {
            ("", "") => "phần mở đầu".into(),
            ("", name) => format!("phần {name}"),
            (id, _) => id.to_string(),
        })
        .collect();
    let more = parts.len().saturating_sub(MOST_NAMED);
    names.extend((more > 0).then(|| format!("và {more} mục khác")));
    names.join(", ")
}

/// What has changed, in the words of a history. `base` has the version, the date and the author.
fn told(altered: &[Altered], base: &Change) -> Next {
    let kinds = [
        (Kind::Added, "thêm"),
        (Kind::Modified, "sửa"),
        (Kind::Deleted, "bỏ"),
    ];
    let mut texts: Vec<String> = Vec::new();
    let mut lines: Vec<Change> = Vec::new();
    for (kind, verb) in kinds {
        let is = |part: &&Altered| match (&part.before, &part.now) {
            (None, _) => kind == Kind::Added,
            (_, None) => kind == Kind::Deleted,
            _ => kind == Kind::Modified,
        };
        let parts: Vec<&Altered> = altered.iter().filter(is).collect();
        if parts.is_empty() {
            continue;
        }
        let names = named(&parts);
        texts.push(format!("{verb} {names}"));
        lines.push(Change {
            content: capital(&format!("{verb} {names}")),
            part: capital(&names),
            kind: Some(kind),
            ..base.clone()
        });
    }
    let all: Vec<&Altered> = altered.iter().collect();
    Next {
        line: Change {
            content: capital(&texts.join("; ")),
            part: capital(&named(&all)),
            ..base.clone()
        },
        lines,
    }
}

impl Fronts {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            own: Templates::new(folder.join(TEMPLATES)),
            folder,
            library: OnceLock::new(),
            author: Mutex::default(),
        }
    }

    pub fn share(&self, library: Arc<Templates>) {
        let _ = self.library.set(library);
    }

    pub fn set_author(&self, name: &str) {
        let mut author = self.author.lock().unwrap_or_else(PoisonError::into_inner);
        *author = name.trim().into();
    }

    fn author(&self) -> String {
        let author = self.author.lock().unwrap_or_else(PoisonError::into_inner);
        author.clone()
    }

    /// The user has corrected the first one that holds a file last.
    fn places(&self) -> impl Iterator<Item = &Templates> {
        let library = self.library.get().map(|library| &**library);
        library.into_iter().chain(iter::once(&self.own))
    }

    fn templates(&self) -> Vec<Template> {
        let mut all: Vec<Template> = Vec::new();
        for template in self.places().flat_map(Templates::list) {
            if all.iter().all(|known| known.name != template.name) {
                all.push(template);
            }
        }
        all
    }

    fn template(&self, name: &str) -> Result<(Vec<u8>, Choices)> {
        let mut found = self
            .places()
            .filter_map(|place| Some((place.read(name)?, place.choices(name))));
        found.next().ok_or_else(|| {
            format!(
                "File mẫu \"{name}\" không còn trong Fuku. Hãy chọn mẫu khác ở Bìa và mẫu Word."
            )
        })
    }

    /// The project keeps the file that it uses.
    fn keep(&self, name: &str, choices: &Choices) -> Result<()> {
        let (data, _) = self.template(name)?;
        self.places()
            .try_for_each(|place| place.put(name, &data, choices))
    }

    fn common(&self) -> Common {
        load(&self.folder.join(FRONT))
    }
}

impl Chosen {
    /// One of Fuku's own covers.
    fn cover(&self) -> Option<Design> {
        serde_json::from_value(self.design.clone().into()).ok()
    }

    /// Whether the cover would hide most of the words behind it.
    fn hides_words(&self) -> bool {
        self.cover() == Some(Design::Modern)
    }

    fn words(&self, stage: Option<Stage>) -> Option<String> {
        let words = match &self.behind {
            Behind::None => return None,
            Behind::Draft => {
                return (stage != Some(Stage::Approved)).then(|| DRAFT_BEHIND.into());
            }
            Behind::Text(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        let words: String = words.chars().take(MOST_BEHIND).collect();
        (!words.is_empty()).then_some(words)
    }
}

impl Known {
    /// How the user wants this document to look.
    fn chosen(&self) -> Chosen {
        let common = self.common.chosen.as_ref().filter(|_| !self.paper);
        let chosen = self.own.chosen.as_ref().or(common);
        chosen.cloned().unwrap_or_default()
    }

    fn changes(&self) -> Option<&Vec<Change>> {
        self.history.as_ref().or(self.own.changes.as_ref())
    }

    /// The first line of a history that nobody has written yet.
    fn first(&self) -> Change {
        Change {
            version: trimmed(&self.values, Role::Version).into(),
            date: written_day(self.begun),
            author: trimmed(&self.values, Role::Author).into(),
            content: FIRST_CHANGE.into(),
            ..Change::default()
        }
    }
}

impl Parts {
    fn write(self) -> Result<Vec<u8>> {
        let Some(house) = self.house else {
            return Ok(self.content);
        };
        house
            .write(&self.content, &self.facts)
            .map_err(|error| error.to_string())
    }

    /// `bare` leaves the first page without the words.
    fn show(self, words: Option<String>, bare: bool) -> Result<Shown> {
        let fields = self.needs.history;
        let history = (!fields.is_empty()).then(|| self.facts.changes.clone());
        let front = match self.house {
            Some(house) => house.show(&self.content, &self.facts),
            None => house::show(&self.content),
        };
        let front = front.map_err(|error| error.to_string())?;
        let behind = words.map(|text| {
            let size = |(at, page): (usize, &house::Page)| {
                let [_, right, _, left] = page.margins;
                let room = page.width.min(page.height) - left - right;
                (at > 0 || !bare).then(|| mark::size(&text, room.max(200.0)))
            };
            let sizes = front.pages.iter().enumerate().map(size).collect();
            Words { text, sizes }
        });
        Ok(Shown {
            front,
            roles: self.needs.roles,
            history,
            fields,
            contents: self.contents,
            behind,
        })
    }
}

impl Project {
    fn front_file(&self, name: &str) -> PathBuf {
        self.documents.folder(name).join(FRONT)
    }

    fn known(&self, name: &str, version: Option<u32>) -> Result<Known> {
        let document = self.documents.load(name, version)?;
        let common = self.fronts.common();
        let own: Own = load(&self.front_file(name));
        let stage = document.standing;
        let stage = stage.filter(|standing| standing.version == document.version);
        let written = |version| day(self.documents.written(name, version));
        let days = (written(document.version), written(1));
        Ok(self.with(
            document,
            common,
            own,
            stage.map(|standing| standing.stage),
            days,
        ))
    }

    /// Finds out what is known: the text counts most, then what the user has said, then what is usual.
    fn with(
        &self,
        document: Document,
        common: Common,
        own: Own,
        stage: Option<Stage>,
        (day, begun): (Day, Day),
    ) -> Known {
        let preface = Preface::read(&document.text);
        let (written, history) = (preface.values(), preface.changes());
        let paper = preface.paper;
        let changes = history.as_ref().or(own.changes.as_ref());
        let last = changes.and_then(|changes| changes.last());
        let of_last = |part: fn(&Change) -> &String| {
            let text = last.map(|last| part(last).trim())?;
            (!text.is_empty()).then(|| text.to_string())
        };
        let usual = |role: Role| match role {
            Role::Title => document.name.rsplit_once('.').map(|(stem, _)| stem.into()),
            Role::Version => of_last(|last| &last.version).or_else(|| {
                let approved = stage == Some(Stage::Approved);
                Some(if approved { "1.0" } else { "0.1" }.into())
            }),
            Role::Date => of_last(|last| &last.date).or_else(|| Some(written_day(day))),
            Role::Status => stage.map(|stage| match stage {
                Stage::Review => "Đang review".into(),
                Stage::Approved => "Đã duyệt".into(),
            }),
            Role::Author => Some(self.fronts.author()).filter(|name| !name.is_empty()),
            _ => None,
        };
        let value = |role: Role| {
            let written = Some(trimmed(&written, role)).filter(|value| !value.is_empty());
            let known = || own.values.get(&role).or_else(|| common.values.get(&role));
            let value = written.map(Into::into).or_else(|| known().cloned());
            Some((role, value.or_else(|| usual(role))?))
        };
        Known {
            values: Role::ALL.into_iter().filter_map(value).collect(),
            document,
            paper,
            written,
            history,
            common,
            own,
            stage,
            day,
            begun,
        }
    }

    /// The copy looks the same, but its history is its own.
    pub fn duplicate(&self, name: &str) -> Result<String> {
        let copy = self.documents.duplicate(name, &self.files)?;
        let file = self.front_file(name);
        if file.exists() {
            let own = Own {
                changes: None,
                recorded: 0,
                ..load(&file)
            };
            store(&self.front_file(&copy), &own)?;
        }
        Ok(copy)
    }

    pub fn front(&self, name: &str) -> Result<Front> {
        let known = self.known(name, None)?;
        Ok(Front {
            chosen: known.chosen(),
            everywhere: !known.paper && known.own.chosen.is_none(),
            changes: known.changes().cloned(),
            written: known.written.keys().copied().collect(),
            history: known.history.is_some(),
            paper: known.paper,
            templates: self.fronts.templates(),
            color: self.documents.look().slide_color,
            first: known.first(),
            next: self.next(&known),
            values: known.values,
        })
    }

    /// What has changed since the last line of the history.
    fn next(&self, known: &Known) -> Next {
        let first = known.first();
        let last = known.changes().and_then(|changes| changes.last());
        let last = last.unwrap_or(&first);
        let Document { name, version, .. } = &known.document;
        let since = match &known.history {
            None => known.own.recorded.max(1),
            // The version in which the history got its present lines.
            Some(history) => {
                let older = (1..*version).rev().take_while(|version| {
                    let older = self.documents.load(name, Some(*version));
                    older.is_ok_and(|older| {
                        Preface::read(&older.text).changes().as_ref() == Some(history)
                    })
                });
                older.last().unwrap_or(*version)
            }
        };
        let altered = self.altered(name, since, Some(*version));
        let version = if last.version.is_empty() {
            trimmed(&known.values, Role::Version)
        } else {
            &last.version
        };
        let base = Change {
            version: next_version(version),
            date: written_day(day(now())),
            author: trimmed(&known.values, Role::Author).into(),
            ..Change::default()
        };
        told(&altered.unwrap_or_default(), &base)
    }

    /// What is known when the user has changed something, but not saved it.
    fn changed(&self, name: &str, new: &NewFront) -> Result<Known> {
        let known = self.known(name, None)?;
        let text = {
            let preface = Preface::read(&known.document.text);
            let changes = new.changes.as_ref().or(known.history.as_ref());
            preface.change(&new.values, changes.map_or(&[][..], |changes| changes))
        };
        let mut changed = Known {
            document: Document {
                text,
                ..known.document
            },
            values: new.values.clone(),
            history: known.history.and(new.changes.clone()),
            ..known
        };
        changed.own.changes.clone_from(&new.changes);
        Ok(changed)
    }

    /// The first pages of the Word file that the user would get.
    pub fn show_front(&self, name: &str, new: &NewFront) -> Result<Shown> {
        let known = self.changed(name, new)?;
        let choices = Some(new.choices.clone());
        let parts = self.parts(&known, &new.chosen, choices, false, PREVIEWED)?;
        parts.show(new.chosen.words(known.stage), new.chosen.hides_words())
    }

    /// Says whether this made a new version of the document.
    pub fn save_front(&self, name: &str, new: &NewFront) -> Result<bool> {
        let design = &new.chosen.design;
        if is_template(design) {
            self.fronts.keep(design, &new.choices)?;
        }
        let known = self.known(name, None)?;
        let changed = self.changed(name, new)?.document.text;
        let rewritten = changed != known.document.text;
        let mut version = known.document.version;
        if rewritten {
            self.documents
                .rewrite(name, version, &changed, &self.files)?;
            version += 1;
        }
        let (mut common, mut own) = (known.common, known.own);
        for role in Role::ALL {
            let value = trimmed(&new.values, role);
            if value == trimmed(&known.values, role) {
                continue;
            }
            let written = known.written.contains_key(&role);
            if written && !value.is_empty() {
                own.values.remove(&role);
            } else if written || !SHARED.contains(&role) {
                own.values.insert(role, value.into());
            } else {
                own.values.remove(&role);
                common.values.insert(role, value.into());
            }
        }
        if known.history.is_none() && new.changes.is_some() && new.changes != own.changes {
            own.changes.clone_from(&new.changes);
            own.recorded = version;
        }
        if new.everywhere && !known.paper {
            common.chosen = Some(new.chosen.clone());
            own.chosen = None;
        } else {
            own.chosen = Some(new.chosen.clone());
        }
        store(&self.fronts.folder.join(FRONT), &common)?;
        store(&self.front_file(name), &own)?;
        Ok(rewritten)
    }

    /// The finished Word, Excel, PowerPoint or PDF file. Sources mean nothing to readers who do not have the files of
    /// the project, such as customers.
    pub fn export(&self, name: &str, version: Option<u32>, sources: bool) -> Result<Vec<u8>> {
        if !name.ends_with(".docx") {
            return self.documents.export(name, version, &self.files, sources);
        }
        let known = self.known(name, version)?;
        let chosen = known.chosen();
        let parts = self.parts(&known, &chosen, None, sources, usize::MAX)?;
        let data = parts.write()?;
        match chosen.words(known.stage) {
            Some(words) => {
                let without = usize::from(chosen.hides_words());
                mark::put(&data, &words, without).map_err(|error| error.to_string())
            }
            None => Ok(data),
        }
    }

    /// `choices` are those of the user for the file of a company, when they are not saved yet. `most` is how many
    /// paragraphs, tables and so on are written.
    fn parts(
        &self,
        known: &Known,
        chosen: &Chosen,
        choices: Option<Choices>,
        sources: bool,
        most: usize,
    ) -> Result<Parts> {
        let look = self.documents.look();
        let text = &known.document.text;
        let text = if sources {
            text.clone()
        } else {
            without_sources(text)
        };
        let preface = Preface::read(&text);
        let mut facts = Facts {
            values: known.values.clone(),
            changes: known.changes().cloned().unwrap_or_default(),
            today: known.day,
        };
        let house = match chosen.cover() {
            Some(design) => Some(self.cover(design, chosen, &facts, &preface, &look)?),
            None if chosen.design.is_empty() => None,
            None => {
                let (data, saved) = self.fronts.template(&chosen.design)?;
                let house = House::open(&data, &choices.unwrap_or(saved));
                Some(house.map_err(|error| format!("{}: {error}", chosen.design))?)
            }
        };
        let Some(house) = house else {
            return Ok(Parts {
                house: None,
                content: word::content(&text, &self.files, &look, None, most)?,
                facts,
                needs: Needs::default(),
                contents: preface.has_contents(),
            });
        };
        let needs = house.needs();
        if chosen.cover().is_none() {
            let status = facts.values.entry(Role::Status);
            status.or_insert_with(|| DRAFT.into());
            if known.changes().is_none() {
                facts.changes.push(known.first());
            }
        }
        let mut title = preface.full_title(&facts.values);
        if needs.roles.contains(&Role::Project) {
            title = trimmed(&facts.values, Role::Title).into();
        }
        if chosen.cover().is_some() {
            title = title_lines(&title);
        }
        facts.values.insert(Role::Title, title);
        for change in &mut facts.changes {
            if change.author.trim().is_empty() {
                change.author = trimmed(&facts.values, Role::Author).into();
            }
        }
        let contents = house.lists_contents();
        let left = preface.leave(&needs, contents);
        let room = chosen.cover().is_none().then(|| house.room());
        Ok(Parts {
            content: word::content(&left, &self.files, &look, room.as_ref(), most)?,
            house: Some(house),
            facts,
            needs,
            contents,
        })
    }

    fn cover(
        &self,
        design: Design,
        chosen: &Chosen,
        facts: &Facts,
        preface: &Preface,
        look: &Look,
    ) -> Result<House> {
        let known = facts.values.iter();
        let known = known.filter(|(_, value)| !value.trim().is_empty());
        let known: BTreeSet<Role> = known.map(|(role, _)| *role).collect();
        let contents = preface.has_contents();
        let title = title_lines(trimmed(&facts.values, Role::Title));
        let letters = title.lines().map(|line| line.chars().count());
        let cover = Cover {
            design,
            look,
            color: match &chosen.color[..] {
                "" => &look.slide_color,
                color => color,
            },
            logo: logo(&self.files, &chosen.logo)?,
            known: &known,
            title: letters.max().unwrap_or_default(),
            history: !facts.changes.is_empty(),
            contents,
        };
        let choices = Choices {
            contents: Some(contents),
            form: true,
            ..Choices::default()
        };
        House::open(&cover.form()?, &choices).map_err(|error| error.to_string())
    }

    /// Word files of companies, for this project and all others.
    pub fn add_template(&self, file: &std::path::Path) -> Result<Template> {
        let place = self.fronts.places().next().unwrap_or(&self.fronts.own);
        let name = place.add(file)?;
        Ok(Template {
            choices: place.choices(&name),
            name,
        })
    }

    pub fn delete_template(&self, name: &str) -> Result<()> {
        self.fronts
            .places()
            .try_for_each(|place| place.delete(name))
    }
}

/// A picture for a cover, if there is one.
fn logo(files: &Files, path: &str) -> Result<Option<(&'static str, Vec<u8>)>> {
    if path.is_empty() {
        return Ok(None);
    }
    let logo = files.picture(path);
    logo.map(Some)
        .map_err(|error| format!("Chưa chèn được logo. {error}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use fuku_template::{Item, read_outline};

    use super::*;

    const SRS: &str = "# Đặc tả yêu cầu phần mềm – Thư viện\n\n| Thông tin | Nội dung |\n|---|---|\n| Dự án | Thư viện |\n| Phiên bản | 0.1 |\n| Người lập | Cần bổ sung |\n\n[TOC]\n\n## Giới thiệu\n\nMô tả việc mượn sách.\n\n## Chức năng\n\n### UC01 – Mượn sách\n\nTối đa 3 cuốn.\n";
    const STEPS: &str = "# Quy trình mượn sách\n\n## Các bước\n\n1. Đưa thẻ\n";
    const PAPER: &str = "**CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM**\n\n**Độc lập – Tự do – Hạnh phúc**\n\n# BIÊN BẢN NGHIỆM THU\n\n## Nội dung\n\nĐạt.\n";

    struct Desk {
        project: Arc<Project>,
        folder: tempfile::TempDir,
    }

    fn desk(documents: &[(&str, &str)]) -> Desk {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        project.configure(&Look::default(), &[], "Hoa");
        let desk = Desk { project, folder };
        for (name, text) in documents {
            desk.save(name, text);
        }
        desk
    }

    impl Desk {
        fn save(&self, name: &str, text: &str) {
            let Project {
                documents, files, ..
            } = &*self.project;
            documents.next_turn();
            documents.save(name, text, files).unwrap();
        }

        fn text(&self, name: &str) -> String {
            self.project.documents.load(name, None).unwrap().text
        }

        /// What the user has before them, to change something and save it.
        fn change(&self, name: &str, change: impl Fn(&mut NewFront)) -> bool {
            let front = self.project.front(name).unwrap();
            let mut new = NewFront {
                chosen: front.chosen,
                everywhere: front.everywhere,
                values: front.values,
                changes: front.changes,
                choices: Choices::default(),
            };
            change(&mut new);
            self.project.save_front(name, &new).unwrap()
        }

        fn value(&self, name: &str, role: Role) -> Option<String> {
            self.project.front(name).unwrap().values.remove(&role)
        }

        fn exported(&self, name: &str) -> Vec<String> {
            lines(&self.project.export(name, None, false).unwrap())
        }
    }

    /// The text of a Word file, with one line for every paragraph and every row.
    fn lines(data: &[u8]) -> Vec<String> {
        fn collect(items: &[Item], found: &mut Vec<String>) {
            for item in items.iter().filter(|item| !item.is_blank()) {
                match item {
                    Item::Table(table) => collect(&table.rows, found),
                    _ => found.push(item.plain()),
                }
            }
        }
        let mut found = Vec::new();
        for part in read_outline(data).unwrap().parts {
            collect(&part.items, &mut found);
        }
        found
    }

    /// Whether words stand behind the text of a Word file.
    fn has_behind(data: &[u8], words: &str) -> bool {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        (0..archive.len()).any(|index| {
            let mut text = String::new();
            let mut part = archive.by_index(index).unwrap();
            let read = std::io::Read::read_to_string(&mut part, &mut text);
            read.is_ok() && text.contains(&format!("string=\"{words}\""))
        })
    }

    fn design(name: &str) -> impl Fn(&mut NewFront) {
        move |new| new.chosen.design = name.into()
    }

    #[test]
    fn facts_come_from_the_text_first() {
        let desk = desk(&[("SRS.docx", SRS)]);
        let front = desk.project.front("SRS.docx").unwrap();
        let value = |role| front.values.get(&role).map(String::as_str);
        assert_eq!(value(Role::Title), Some("Đặc tả yêu cầu phần mềm"));
        assert_eq!(value(Role::Project), Some("Thư viện"));
        assert_eq!(value(Role::Version), Some("0.1"));
        assert_eq!(
            value(Role::Author),
            Some("Hoa"),
            "nobody stands in the text"
        );
        assert_eq!(value(Role::Reviewer), None);
        assert!(front.written.contains(&Role::Project) && !front.written.contains(&Role::Date));
        assert!(front.everywhere && front.changes.is_none());
        assert_eq!(front.chosen, Chosen::default());
    }

    #[test]
    fn documents_of_a_project_share_some_facts() {
        let desk = desk(&[("Quy trình.docx", STEPS), ("SRS.docx", SRS)]);
        let rewritten = desk.change("Quy trình.docx", |new| {
            new.values.insert(Role::Company, "Sao Mai".into());
            new.values.insert(Role::Approver, "Lan".into());
        });
        assert!(!rewritten, "these do not stand in the text");
        assert_eq!(
            desk.value("Quy trình.docx", Role::Approver).as_deref(),
            Some("Lan")
        );
        assert_eq!(
            desk.value("SRS.docx", Role::Company).as_deref(),
            Some("Sao Mai")
        );
        assert_eq!(desk.value("SRS.docx", Role::Approver), None);
    }

    #[test]
    fn facts_in_the_text_are_changed_there() {
        let desk = desk(&[("SRS.docx", SRS)]);
        let rewritten = desk.change("SRS.docx", |new| {
            new.values.insert(Role::Version, "0.2".into());
            new.values.insert(Role::Author, "Lan".into());
        });
        assert!(rewritten);
        let text = desk.text("SRS.docx");
        assert!(text.contains("| Phiên bản | 0.2 |") && text.contains("| Người lập | Lan |"));
        assert_eq!(text.lines().count(), SRS.lines().count());
        assert_eq!(
            desk.value("SRS.docx", Role::Version).as_deref(),
            Some("0.2")
        );
        assert!(!desk.change("SRS.docx", |_| ()), "nothing is different now");
    }

    #[test]
    fn the_history_goes_on_where_it_stands() {
        let history = "**Lịch sử thay đổi**\n\n| Phiên bản | Ngày | Người sửa | Nội dung |\n|---|---|---|---|\n| 0.1 | 01/12/2026 | Hoa | Tạo mới |\n\n[TOC]";
        let desk = desk(&[("SRS.docx", &SRS.replace("[TOC]", history))]);
        let front = desk.project.front("SRS.docx").unwrap();
        assert!(front.history);
        assert_eq!(front.changes.unwrap().len(), 1);
        assert_eq!(front.values[&Role::Date], "01/12/2026");
        let rewritten = desk.change("SRS.docx", |new| {
            let line = Change {
                version: "0.2".into(),
                date: "20/12/2026".into(),
                author: "Lan".into(),
                content: "Thêm UC02".into(),
                ..Change::default()
            };
            new.changes.as_mut().unwrap().push(line);
        });
        assert!(rewritten);
        assert!(
            desk.text("SRS.docx")
                .contains("| 0.2 | 20/12/2026 | Lan | Thêm UC02 |")
        );
    }

    #[test]
    fn the_next_line_tells_what_has_changed() {
        let desk = desk(&[("SRS.docx", SRS)]);
        let first = desk.project.front("SRS.docx").unwrap().first;
        assert_eq!((&first.content[..], &first.version[..]), ("Tạo mới", "0.1"));
        desk.change("SRS.docx", |new| new.changes = Some(vec![first.clone()]));
        let next = desk.project.front("SRS.docx").unwrap().next;
        assert_eq!((next.line.content, next.lines.len()), (String::new(), 0));

        let more = SRS.replace("Tối đa 3 cuốn.", "Tối đa 5 cuốn.");
        let more = more.replace("## Giới thiệu\n\nMô tả việc mượn sách.\n\n", "");
        desk.save(
            "SRS.docx",
            &format!("{more}\n### UC02 – Trả sách\n\nQuét mã.\n"),
        );
        let Next { line, lines } = desk.project.front("SRS.docx").unwrap().next;
        assert_eq!(line.content, "Thêm UC02; sửa UC01; bỏ phần Giới thiệu");
        assert_eq!((&line.version[..], &line.author[..]), ("0.2", "Hoa"));
        let told: Vec<_> = lines
            .iter()
            .map(|line| (line.kind.unwrap(), &line.part[..], &line.content[..]))
            .collect();
        assert_eq!(
            told,
            [
                (Kind::Added, "UC02", "Thêm UC02"),
                (Kind::Modified, "UC01", "Sửa UC01"),
                (Kind::Deleted, "Phần Giới thiệu", "Bỏ phần Giới thiệu"),
            ]
        );
    }

    #[test]
    fn versions_are_counted_on() {
        for (version, next) in [
            ("0.1", "0.2"),
            ("1.9", "1.10"),
            ("v2", "v3"),
            ("2.0-draft", "2.1-draft"),
            ("", "0.2"),
        ] {
            assert_eq!(next_version(version), next);
        }
    }

    #[test]
    fn a_cover_takes_the_facts_out_of_the_text() {
        let desk = desk(&[("SRS.docx", SRS)]);
        let bare = desk.exported("SRS.docx");
        assert_eq!(bare[0], "Đặc tả yêu cầu phần mềm – Thư viện");
        for name in ["plain", "modern", "official"] {
            desk.change("SRS.docx", design(name));
            let lines = desk.exported("SRS.docx");
            let count = |text: &str| {
                let text = text.to_lowercase();
                lines
                    .iter()
                    .filter(|line| line.to_lowercase().contains(&text))
                    .count()
            };
            assert_eq!(count("Đặc tả yêu cầu phần mềm"), 1, "{name}: {lines:?}");
            assert_eq!(count("Mô tả việc mượn sách"), 1);
            assert_eq!(count("Thông tin | Nội dung"), 0);
            assert_eq!(count("Cần bổ sung"), 0);
            let first = lines
                .iter()
                .position(|line| line.contains("Mô tả việc"))
                .unwrap();
            assert!(first > 3, "{name}: the cover comes first");
        }
    }

    #[test]
    fn a_preview_shows_what_the_file_will_have() {
        let desk = desk(&[("SRS.docx", SRS)]);
        let mut new = NewFront {
            values: desk.project.front("SRS.docx").unwrap().values,
            ..NewFront::default()
        };
        let none = desk.project.show_front("SRS.docx", &new).unwrap();
        assert!(none.roles.is_empty() && none.history.is_none() && none.behind.is_none());
        new.chosen.design = "modern".into();
        new.chosen.behind = Behind::Draft;
        new.changes = Some(vec![desk.project.front("SRS.docx").unwrap().first]);
        let shown = desk.project.show_front("SRS.docx", &new).unwrap();
        assert!(shown.roles.contains(&Role::Title) && shown.contents);
        assert_eq!(shown.history.unwrap().len(), 1);
        let sizes = shown.behind.unwrap().sizes;
        assert_eq!(sizes[0], None, "a coloured cover would hide the words");
        assert!(sizes.len() > 1 && sizes[1..].iter().all(Option::is_some));
        assert_eq!(
            desk.project.front("SRS.docx").unwrap().changes,
            None,
            "nothing is saved"
        );
    }

    #[test]
    fn approved_documents_are_no_drafts() {
        let desk = desk(&[("SRS.docx", SRS)]);
        desk.change("SRS.docx", |new| new.chosen.behind = Behind::Draft);
        let data = desk.project.export("SRS.docx", None, false).unwrap();
        assert!(has_behind(&data, DRAFT_BEHIND));
        let documents = &desk.project.documents;
        documents
            .set_stage("SRS.docx", Some(Stage::Approved))
            .unwrap();
        let data = desk.project.export("SRS.docx", None, false).unwrap();
        assert!(!has_behind(&data, DRAFT_BEHIND));
        desk.change("SRS.docx", |new| {
            new.chosen.behind = Behind::Text("  MẬT  ".into())
        });
        let data = desk.project.export("SRS.docx", None, false).unwrap();
        assert!(has_behind(&data, "MẬT"));
    }

    #[test]
    fn the_cover_of_a_project_is_not_for_official_papers() {
        let desk = desk(&[
            ("SRS.docx", SRS),
            ("Biên bản.docx", PAPER),
            ("Quy trình.docx", STEPS),
        ]);
        desk.change("SRS.docx", design("plain"));
        let front = |name: &str| desk.project.front(name).unwrap();
        assert_eq!(front("Quy trình.docx").chosen.design, "plain");
        assert_eq!(front("Biên bản.docx").chosen.design, "");
        assert!(front("Biên bản.docx").paper && !front("Biên bản.docx").everywhere);
        desk.change("Quy trình.docx", |new| {
            new.everywhere = false;
            new.chosen.design = "modern".into();
        });
        assert_eq!(front("Quy trình.docx").chosen.design, "modern");
        assert_eq!(front("SRS.docx").chosen.design, "plain");
    }

    /// The file of a company, in a folder of its own.
    fn form(folder: &Path) -> PathBuf {
        let old = desk(&[(
            "Cũ.docx",
            "# Hồ sơ yêu cầu – Bán vé\n\n| Thông tin | Nội dung |\n|---|---|\n| Dự án | Bán vé |\n| Phiên bản | 2.0 |\n\n## Vé tháng\n\nBán vé tháng.\n",
        )]);
        let file = folder.join("Mẫu công ty.docx");
        fs::write(&file, old.project.export("Cũ.docx", None, false).unwrap()).unwrap();
        file
    }

    #[test]
    fn documents_are_written_into_the_file_of_a_company() {
        let away = tempfile::tempdir().unwrap();
        let desk = desk(&[("SRS.docx", SRS)]);
        let library = Templates::new(away.path().join("library"));
        desk.project.share_templates(Arc::new(library));
        let template = desk.project.add_template(&form(away.path())).unwrap();
        assert_eq!(template.name, "Mẫu công ty.docx");
        desk.change("SRS.docx", design(&template.name));
        let lines = desk.exported("SRS.docx");
        assert_eq!(lines[0], "Đặc tả yêu cầu phần mềm – Thư viện");
        assert!(lines.contains(&"Phiên bản | 0.1".to_string()), "{lines:?}");
        assert!(lines.contains(&"Mô tả việc mượn sách.".to_string()));
        assert!(!lines.iter().any(|line| line.contains("vé")), "{lines:?}");

        // Somebody else opens the project without that library.
        let project = Project::open(desk.folder.path(), None).unwrap();
        let again = project.export("SRS.docx", None, false).unwrap();
        assert_eq!(super::tests::lines(&again), lines);

        desk.project.delete_template(&template.name).unwrap();
        let error = desk.project.export("SRS.docx", None, false).unwrap_err();
        assert!(error.contains("Mẫu công ty.docx"), "{error}");
    }

    #[test]
    fn a_copy_has_its_own_history() {
        let desk = desk(&[("SRS.docx", SRS)]);
        let first = desk.project.front("SRS.docx").unwrap().first;
        desk.change("SRS.docx", |new| {
            new.changes = Some(vec![first.clone()]);
            new.values.insert(Role::Code, "TV-01".into());
        });
        let copy = desk.project.duplicate("SRS.docx").unwrap();
        let front = desk.project.front(&copy).unwrap();
        assert_eq!(front.changes, None);
        assert_eq!(front.values[&Role::Code], "TV-01");
    }
}
