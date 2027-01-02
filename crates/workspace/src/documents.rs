//! Documents the agent writes. They are kept as Markdown or LaTeX, one file for each version, and exported to Word,
//! Excel, PowerPoint or PDF.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use fuku_diagram::Diagram;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{
    Comment, Deleted, Files, Kind, Result, Trash, excel,
    files::{changed, not_in_names, unit},
    latex::{self, Printer},
    markdown::{self, Figures},
    powerpoint,
    slides::{Deck, Staging},
    sources::{self, Now, Outdated, Source},
    trace::Known,
    word::{self, Look},
};

#[derive(Clone)]
pub struct Documents {
    folder: PathBuf,
    turn: Arc<Mutex<Turn>>,
    printer: Arc<Printer>,
    look: Arc<Mutex<Look>>,
    /// Held while comments change, as the user and the agent may both write some.
    noting: Arc<Mutex<()>>,
    /// Whether these are the documents as the agent proposes them. What is saved here waits for the user.
    proposing: bool,
}

/// Everything since the user's last message.
#[derive(Default)]
struct Turn {
    /// Documents changed so far. More changes belong to the same version.
    changed: Vec<String>,
    /// Where new versions come from, if that is known.
    origin: Option<Origin>,
}

/// Where a version comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "lowercase")]
pub enum Origin {
    /// The agent wrote it, because of a message in a conversation.
    Agent {
        conversation: String,
        message: String,
    },
    User,
    /// The user brought an old version back.
    Restored {
        from: u32,
    },
}

/// Kinds of documents by the end of their name.
pub(crate) const KINDS: [&str; 4] = [".docx", ".xlsx", SLIDES, PDF];
/// These are written in LaTeX.
pub(crate) const PDF: &str = ".pdf";
pub(crate) const SLIDES: &str = ".pptx";
/// Lies next to the version `0001.md` as `0001.json`.
const SOURCES: &str = "json";
const COMMENTS: &str = "comments.json";
const STANDING: &str = "standing.json";
const ORIGINS: &str = "origins.json";
const LINKS: &str = "links.json";
/// Holds the number of the version that waits for the user. It lies next to the others, but counts as none of them.
const PROPOSAL: &str = "proposal.json";
/// End of the file with a proposal that the user did not want.
const REJECTED: &str = "rejected";
/// Characters of a message that are kept with a version.
const LONGEST_MESSAGE: usize = 160;
const LONGEST_TITLE: usize = 80;
/// Bytes of a document the agent gets at once. More would be cut off on the way.
const PAGE: usize = 36_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    /// Name of the file to export, such as `SRS.docx`.
    pub name: String,
    pub text: String,
    pub version: u32,
    /// The newest version.
    pub latest: u32,
    /// Nothing for a draft.
    pub standing: Option<Standing>,
    /// Where this version comes from, if that is known.
    pub origin: Option<Origin>,
    /// The version that the agent proposes, if the user has not decided about one yet.
    pub proposal: Option<u32>,
}

impl Document {
    /// The text as it is exported without sources, if it names any. Every line stays where it is.
    pub fn bare(&self) -> Option<String> {
        CITATION
            .is_match(&self.text)
            .then(|| markdown::without_sources(&self.text))
    }
}

/// How far a document has come. The user decides that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Somebody has to read it.
    Review,
    Approved,
}

/// What was said about a version. Newer ones are drafts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub stage: Stage,
    pub version: u32,
    /// Seconds since 1970.
    pub since: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Version {
    pub version: u32,
    /// Seconds since 1970, or 0 when the system does not tell.
    pub changed: u64,
    /// Nothing for what was written before Fuku kept this.
    pub origin: Option<Origin>,
}

/// A document in a list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Listed {
    pub name: String,
    /// The newest version.
    pub version: u32,
    /// Seconds since 1970, or 0 when the system does not tell.
    pub changed: u64,
    /// Titles of the first chapters, which tell what it is about.
    pub chapters: Vec<String>,
    /// Nothing for a draft.
    pub standing: Option<Standing>,
}

const CHAPTERS: usize = 8;
const NO_PROPOSAL: &str = "Đề xuất này không còn nữa.";

/// The title of the document itself is left out.
fn chapters(text: &str, latex: bool) -> Vec<String> {
    let mut code = false;
    let title = |line: &str| {
        code ^= line.trim_start().starts_with("```");
        let rest = if latex {
            let rest = line.trim_start().strip_prefix(r"\section")?;
            rest.trim_start_matches('*')
                .strip_prefix('{')?
                .rsplit_once('}')?
                .0
        } else {
            line.strip_prefix("## ")?
        };
        (!code).then(|| CITATION.replace_all(rest, "").trim().to_owned())
    };
    text.lines().filter_map(title).take(CHAPTERS).collect()
}

impl Document {
    pub(crate) fn latex(&self) -> bool {
        self.name.ends_with(PDF)
    }

    /// A long document in parts, as the agent sees it, from line `start`. The first part comes with an outline.
    pub(crate) fn page(&self, start: usize) -> Result<String> {
        if self.text.len() <= PAGE && start <= 1 {
            return Ok(self.text.clone());
        }
        let lines: Vec<&str> = self.text.lines().collect();
        let count = lines.len();
        if start > count {
            return Err(format!("Tài liệu này chỉ có {count} dòng."));
        }
        let first = start.max(1);
        let (mut part, mut last) = (String::new(), first - 1);
        for line in &lines[first - 1..] {
            if !part.is_empty() && part.len() + line.len() > PAGE {
                break;
            }
            part.push_str(line);
            part.push('\n');
            last += 1;
        }
        let mut head = format!("(Lines {first}–{last} of {count}.");
        if last < count {
            let _ = write!(head, " There is more: go on with start = {}.", last + 1);
        }
        head.push_str(" This line and the contents are not part of the document.)\n");
        if start <= 1 {
            head.push_str("Contents, each with the number of its line:\n");
            let mut code = false;
            for (index, line) in lines.iter().enumerate() {
                code ^= line.trim_start().starts_with("```");
                let heading = if self.latex() {
                    line.trim_start_matches('\\')
                        .trim_start_matches("sub")
                        .starts_with("section")
                } else {
                    line.starts_with('#')
                };
                if heading && !code {
                    let _ = writeln!(head, "{}: {line}", index + 1);
                }
            }
        }
        Ok(format!("{head}\n{part}"))
    }

    pub(crate) fn diagrams(&self) -> Vec<markdown::Drawing> {
        if self.latex() {
            latex::diagrams(&self.text)
        } else {
            markdown::figures(&self.text).diagrams
        }
    }
}

/// `[[path:12]]` or `[[path:12-15]]` in the text of a document.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Citation {
    pub path: String,
    pub first: usize,
    pub last: usize,
}

pub(crate) static CITATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[([^\[\]\n]+?):(\d+)(?:\s*[-–]\s*(\d+))?\]\]").unwrap());

impl Citation {
    pub(crate) fn all(text: &str) -> impl Iterator<Item = Self> {
        CITATION.captures_iter(text).map(|found| Self::from(&found))
    }

    pub(crate) fn from(found: &regex::Captures) -> Self {
        let number = |index| {
            found
                .get(index)
                .and_then(|number| number.as_str().parse().ok())
        };
        let first = number(2).unwrap_or(0);
        Self {
            path: found[1].trim().into(),
            first,
            last: number(3).unwrap_or(first),
        }
    }

    fn check(&self, files: &Files) -> Result<()> {
        let reading = files.read(&self.path)?;
        if self.first == 0 || self.last < self.first || self.last > reading.passages.len() {
            let count = reading.passages.len();
            return Err(format!(
                "\"{}\" chỉ có {} 1–{count}.",
                self.path,
                unit(&reading)
            ));
        }
        Ok(())
    }
}

impl Documents {
    pub(crate) fn new(folder: PathBuf, printer: Printer) -> Self {
        Self {
            folder,
            printer: Arc::new(printer),
            turn: Arc::default(),
            look: Arc::default(),
            noting: Arc::default(),
            proposing: false,
        }
    }

    /// The same documents as the agent proposes them.
    pub(crate) fn proposing(&self) -> Self {
        Self {
            proposing: true,
            ..self.clone()
        }
    }

    pub fn list(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let names = entries.map(|entry| entry.file_name().to_string_lossy().to_string());
        let mut names: Vec<_> = names
            .filter(|name| !self.versions(name).is_empty())
            .collect();
        names.sort();
        names
    }

    /// What only the agent proposes is no version yet.
    fn versions(&self, name: &str) -> Vec<u32> {
        let mut versions = self.all_versions(name);
        if !self.proposing
            && let Some(proposal) = self.proposal(name)
        {
            versions.retain(|version| *version != proposal);
        }
        versions
    }

    fn all_versions(&self, name: &str) -> Vec<u32> {
        let entries = fs::read_dir(self.folder.join(name))
            .into_iter()
            .flatten()
            .flatten();
        let number = |entry: fs::DirEntry| {
            let path = entry.path();
            let fits = path.extension()? == language(name);
            fits.then(|| path.file_stem()?.to_str()?.parse().ok())?
        };
        let mut versions: Vec<u32> = entries.filter_map(number).collect();
        versions.sort_unstable();
        versions
    }

    pub fn entries(&self) -> Vec<Listed> {
        let entry = |(name, version): (String, u32)| {
            let file = self.file(&name, version);
            let changed = fs::metadata(&file).map_or(0, |data| changed(&data));
            let text = fs::read_to_string(&file).unwrap_or_default();
            let chapters = chapters(&text, language(&name) != "md");
            Listed {
                standing: self.standing(&name, version),
                name,
                version,
                changed,
                chapters,
            }
        };
        self.newest().into_iter().map(entry).collect()
    }

    /// All documents for the agent, with how far they have come, and what that means for its work.
    pub(crate) fn describe(&self) -> String {
        let (mut approved, mut touched) = (false, false);
        let one = |(name, latest): (String, u32)| {
            let mut notes = Vec::new();
            if let Some(Standing { stage, version, .. }) = self.standing(&name, latest) {
                approved |= stage == Stage::Approved;
                notes.push(match stage {
                    Stage::Review => "waiting for approval".into(),
                    Stage::Approved if version == latest => "approved".into(),
                    Stage::Approved => format!("changed after version {version} was approved"),
                });
            }
            let by_user = match self.origins(&name).get(&latest) {
                Some(Origin::User) => Some("changed by the user".into()),
                Some(Origin::Restored { from }) => {
                    Some(format!("the user went back to version {from}"))
                }
                _ => None,
            };
            touched |= by_user.is_some();
            notes.extend(by_user);
            let comments = self.comments(&name).len();
            if comments > 0 {
                notes.push(format!("{comments} comment(s)"));
            }
            if notes.is_empty() {
                name
            } else {
                format!("{name} ({})", notes.join(", "))
            }
        };
        let names: Vec<String> = self.newest().into_iter().map(one).collect();
        let rule = "\nChange an approved document only when the user asks for a change of that very document. Then remind them to approve the new version.";
        let read = "\nDocuments that the user has changed or taken back to an older version differ from what you wrote last. Read them again before you change them, and do not bring back what the user has removed.";
        [
            &names.join(", ")[..],
            if approved { rule } else { "" },
            if touched { read } else { "" },
        ]
        .concat()
    }

    /// The newest version of every document.
    pub fn newest(&self) -> BTreeMap<String, u32> {
        let newest = |name: String| Some((name.clone(), *self.versions(&name).last()?));
        self.list().into_iter().filter_map(newest).collect()
    }

    /// The newest version, unless another one is asked for.
    pub fn load(&self, name: &str, version: Option<u32>) -> Result<Document> {
        check_name(name)?;
        let proposal = self.proposal(name);
        let latest = match version {
            Some(version) if Some(version) == proposal => proposal,
            _ => self.versions(name).last().copied(),
        };
        let missing = || format!("Không có tài liệu \"{name}\".");
        let latest = latest.ok_or_else(missing)?;
        let version = version.unwrap_or(latest);
        let text = fs::read_to_string(self.file(name, version)).map_err(|_| missing())?;
        Ok(Document {
            name: name.into(),
            text,
            version,
            latest,
            standing: self.standing(name, latest),
            origin: self.origins(name).remove(&version),
            proposal,
        })
    }

    /// The version that waits for the user, if there is one.
    pub fn proposal(&self, name: &str) -> Option<u32> {
        let data = fs::read(self.folder.join(name).join(PROPOSAL)).ok()?;
        serde_json::from_slice(&data).ok()
    }

    fn set_proposal(&self, name: &str, version: Option<u32>) -> Result<()> {
        let file = self.folder.join(name).join(PROPOSAL);
        match version {
            Some(version) => fs::create_dir_all(self.folder.join(name))
                .and_then(|()| fs::write(file, version.to_string())),
            None => fs::remove_file(file),
        }
        .map_err(|error| format!("Không lưu được tài liệu: {error}"))
    }

    /// Nobody writes a version while another one waits. Its number would be the same.
    pub(crate) fn decided(&self, name: &str) -> Result<()> {
        match self.proposal(name) {
            Some(_) => Err(format!(
                "AI đang đề xuất sửa {name}. Hãy đồng ý hoặc từ chối đề xuất đó trước."
            )),
            None => Ok(()),
        }
    }

    /// Makes a proposal the newest version, perhaps with the `text` that the user has left of it.
    pub fn accept(
        &self,
        name: &str,
        version: u32,
        text: Option<&str>,
        files: &Files,
    ) -> Result<()> {
        check_name(name)?;
        if self.proposal(name) != Some(version) {
            return Err(NO_PROPOSAL.into());
        }
        self.set_proposal(name, None)?;
        if let Some(text) = text {
            // It stays the same version.
            *self.lock() = Turn {
                changed: vec![name.into()],
                origin: None,
            };
            self.save(name, text, files)?;
        }
        self.next_turn();
        Ok(())
    }

    pub fn reject(&self, name: &str, version: u32) -> Result<()> {
        check_name(name)?;
        if self.proposal(name) != Some(version) {
            return Err(NO_PROPOSAL.into());
        }
        let file = self.file(name, version);
        fs::rename(&file, file.with_extension(REJECTED))
            .map_err(|error| format!("Không lưu được tài liệu: {error}"))?;
        self.set_proposal(name, None)
    }

    /// The user wants to think about a proposal again, whatever they have said about it.
    pub fn propose_again(&self, name: &str, version: u32) -> Result<()> {
        check_name(name)?;
        let latest = self.all_versions(name).last().copied().unwrap_or(0);
        if self.proposal(name).is_some() || latest > version {
            return Err(NO_PROPOSAL.into());
        }
        let file = self.file(name, version);
        if latest < version {
            // Not before it is marked. It would be a version for a moment.
            let rejected = file.with_extension(REJECTED);
            if !rejected.exists() {
                return Err(NO_PROPOSAL.into());
            }
            self.set_proposal(name, Some(version))?;
            return fs::rename(rejected, file)
                .map_err(|error| format!("Không lưu được tài liệu: {error}"));
        }
        self.set_proposal(name, Some(version))
    }

    /// Takes the proposals of a conversation back that is gone, or only those for some documents.
    pub(crate) fn withdraw(&self, conversation: &str, only: Option<&[&str]>) {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(version) = self.proposal(&name) else {
                continue;
            };
            let own = matches!(
                self.origins(&name).get(&version),
                Some(Origin::Agent { conversation: from, .. }) if from == conversation
            );
            if own && only.is_none_or(|only| only.contains(&&name[..])) {
                let _ = self.reject(&name, version);
            }
        }
    }

    /// All versions, with the oldest one first.
    pub fn history(&self, name: &str) -> Vec<Version> {
        let mut origins = self.origins(name);
        let version = |version| Version {
            version,
            origin: origins.remove(&version),
            changed: self.written(name, version),
        };
        self.versions(name).into_iter().map(version).collect()
    }

    fn standing(&self, name: &str, latest: u32) -> Option<Standing> {
        let data = fs::read(self.folder.join(name).join(STANDING)).ok()?;
        let standing: Standing = serde_json::from_slice(&data).ok()?;
        // Whoever brings the approved text back gets a new version of it.
        let text = |version| fs::read(self.file(name, version)).ok();
        let same = text(standing.version) == text(latest);
        let version = if same { latest } else { standing.version };
        Some(Standing {
            version,
            ..standing
        })
    }

    /// Says how far the newest version has come. Without a stage it is a draft again.
    pub fn set_stage(&self, name: &str, stage: Option<Stage>) -> Result<()> {
        let version = self.load(name, None)?.version;
        let file = self.folder.join(name).join(STANDING);
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let standing = stage.map(|stage| Standing {
            stage,
            version,
            since: now.map_or(0, |time| time.as_secs()),
        });
        let done = match standing {
            Some(standing) => serde_json::to_vec(&standing)
                .map_err(Into::into)
                .and_then(|data| fs::write(&file, data)),
            None if file.exists() => fs::remove_file(&file),
            None => Ok(()),
        };
        done.map_err(|error| format!("Không lưu được trạng thái: {error}"))
    }

    /// Where everything about a document is kept.
    pub(crate) fn folder(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// When a version was saved last, in seconds since 1970.
    pub(crate) fn written(&self, name: &str, version: u32) -> u64 {
        fs::metadata(self.file(name, version)).map_or(0, |data| changed(&data))
    }

    fn file(&self, name: &str, version: u32) -> PathBuf {
        self.folder
            .join(name)
            .join(format!("{version:04}.{}", language(name)))
    }

    /// The user has sent a message. What the agent changes from here on is a new version.
    pub fn next_turn(&self) {
        self.begin(None);
    }

    /// The same, when it is known which message it was.
    pub fn next_message(&self, conversation: &str, message: &str) {
        let line = message.trim().lines().next().unwrap_or_default();
        self.begin(Some(Origin::Agent {
            conversation: conversation.into(),
            message: line.chars().take(LONGEST_MESSAGE).collect(),
        }));
    }

    fn begin(&self, origin: Option<Origin>) {
        *self.lock() = Turn {
            changed: Vec::new(),
            origin,
        };
    }

    fn origins(&self, name: &str) -> BTreeMap<u32, Origin> {
        let data = fs::read(self.folder.join(name).join(ORIGINS));
        data.ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    /// Without it only the history tells less.
    fn save_origin(&self, name: &str, version: u32, origin: Option<&Origin>) {
        let mut origins = self.origins(name);
        // A proposal that nobody wanted may have had the same number.
        let before = origins.remove(&version);
        if let Some(origin) = origin {
            origins.insert(version, origin.clone());
        } else if before.is_none() {
            return;
        }
        if let Ok(data) = serde_json::to_vec(&origins) {
            let _ = fs::write(self.folder.join(name).join(ORIGINS), data);
        }
    }

    /// Saves the whole text. Returns what the agent should correct, if anything.
    pub fn save(&self, name: &str, text: &str, files: &Files) -> Result<Vec<String>> {
        self.save_from(name, text, files, None)
    }

    /// `base` is the version that the text comes from, when it is not the newest one of the same document.
    fn save_from(
        &self,
        name: &str,
        text: &str,
        files: &Files,
        base: Option<(&str, u32)>,
    ) -> Result<Vec<String>> {
        check_name(name)?;
        if text.trim().is_empty() {
            return Err("Tài liệu không có nội dung.".into());
        }
        let latex = name.ends_with(PDF);
        let text = &if latex {
            latex::tidy(text)
        } else {
            text.into()
        };
        let mut turn = self.lock();
        let latest = self.versions(name).last().copied().unwrap_or(0);
        let waiting = self.proposal(name).is_some();
        if !self.proposing {
            self.decided(name)?;
        }
        // A proposal grows until the user has decided.
        let same_turn = if self.proposing {
            waiting
        } else {
            turn.changed.iter().any(|known| known == name)
        };
        let version = if same_turn { latest } else { latest + 1 };
        let (from, base) = base.unwrap_or((name, latest));
        let before = self.load(from, Some(base)).ok();
        let known = before
            .as_ref()
            .map(|before| (&before.text[..], self.sources(from, base)));
        let before = known.as_ref().map(|(text, sources)| (*text, &sources[..]));
        let sources = sources::record(text, files, before);
        if self.proposing && !waiting {
            // Not after it is written. It would be a version for a moment.
            self.set_proposal(name, Some(version))?;
        }
        let file = self.file(name, version);
        let folder = file
            .parent()
            .expect("a version lies in the folder of its document");
        fs::create_dir_all(folder)
            .and_then(|()| tempfile::NamedTempFile::new_in(folder))
            .and_then(|temporary| {
                fs::write(temporary.path(), text)?;
                temporary.persist(&file).map_err(|error| error.error)
            })
            .map_err(|error| format!("Không lưu được tài liệu: {error}"))?;
        self.save_sources(name, version, &sources);
        if self.proposing || !same_turn {
            self.save_origin(name, version, turn.origin.as_ref());
        }
        if !self.proposing && !same_turn {
            turn.changed.push(name.into());
        }
        let mut problems = Vec::new();
        for found in CITATION.captures_iter(text) {
            if let Err(problem) = Citation::from(&found).check(files) {
                let problem = format!("{}: {problem}", &found[0]);
                if !problems.contains(&problem) {
                    problems.push(problem);
                }
            }
        }
        // Those of the others are drawn when the PDF is made.
        let figures = if latex {
            Figures::default()
        } else {
            markdown::figures(text)
        };
        for (kind, text) in figures.diagrams {
            problems.extend(Diagram::parse(kind, &text).err());
        }
        for path in figures.pictures {
            if let Err(problem) = files.picture(&path) {
                problems.push(format!("Ảnh chưa chèn được. {problem}"));
            }
        }
        Ok(problems)
    }

    /// Replaces parts that occur exactly once, all of them or none.
    pub fn edit(&self, name: &str, changes: &[(&str, &str)], files: &Files) -> Result<Vec<String>> {
        let mut text = self.load(name, None)?.text;
        for (index, (old, new)) in changes.iter().enumerate() {
            let old = if name.ends_with(PDF) {
                latex::tidy(old)
            } else {
                old.to_string()
            };
            let problem = match text.matches(&old[..]).count() {
                _ if old.is_empty() => "Hãy cho biết đoạn cần thay.".into(),
                0 => "Không tìm thấy đoạn cần thay. Hãy đọc lại tài liệu và chép đúng từng chữ."
                    .into(),
                1 => {
                    text = text.replacen(&old, new, 1);
                    continue;
                }
                count => {
                    format!("Đoạn này xuất hiện {count} lần. Hãy chép dài hơn để chỉ còn một chỗ.")
                }
            };
            return Err(if changes.len() > 1 {
                format!("Chưa sửa gì. Chỗ thứ {}: {problem}", index + 1)
            } else {
                problem
            });
        }
        self.save(name, &text, files)
    }

    /// Brings an old version back, as a new version.
    pub fn restore(&self, name: &str, version: u32, files: &Files) -> Result<()> {
        let text = self.load(name, Some(version))?.text;
        self.begin(Some(Origin::Restored { from: version }));
        self.save_from(name, &text, files, Some((name, version)))?;
        self.next_turn();
        Ok(())
    }

    /// What the sources said when a version was written.
    fn sources(&self, name: &str, version: u32) -> Vec<Source> {
        let data = fs::read(self.file(name, version).with_extension(SOURCES));
        data.ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    /// Without them only the hint about changes is missing.
    fn save_sources(&self, name: &str, version: u32, sources: &[Source]) {
        if let Ok(data) = serde_json::to_vec(sources) {
            let _ = fs::write(self.file(name, version).with_extension(SOURCES), data);
        }
    }

    /// Sources that have changed since the newest version was written.
    pub fn outdated(&self, name: &str, files: &Files) -> Result<Vec<Outdated>> {
        let version = self.load(name, None)?.version;
        Ok(sources::outdated(self.sources(name, version), files))
    }

    /// The document still says the right thing, although sources have changed.
    pub fn confirm_sources(&self, name: &str, files: &Files) -> Result<()> {
        let Document { text, version, .. } = self.load(name, None)?;
        self.save_sources(name, version, &sources::record(&text, files, None));
        Ok(())
    }

    /// Cites the new places of sources that have only moved. Returns how many there were.
    pub fn follow_sources(&self, name: &str, files: &Files) -> Result<usize> {
        let outdated = self.outdated(name, files)?;
        let moved = outdated
            .iter()
            .filter(|one| matches!(one.now, Now::Moved { .. }))
            .count();
        if moved > 0 {
            let text = self.load(name, None)?.text;
            self.next_turn();
            self.save(name, &sources::follow(&text, &outdated), files)?;
            self.next_turn();
        }
        Ok(moved)
    }

    pub fn comments(&self, name: &str) -> Vec<Comment> {
        let known = check_name(name).ok();
        let data = known.and_then(|()| fs::read(self.folder.join(name).join(COMMENTS)).ok());
        data.and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    /// Links to other documents that the user has looked at.
    pub(crate) fn known_links(&self, name: &str) -> Known {
        let data = fs::read(self.folder.join(name).join(LINKS));
        data.ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save_known_links(&self, name: &str, known: &Known) -> Result<()> {
        self.load(name, None)?;
        let data = serde_json::to_vec(known).map_err(|error| error.to_string())?;
        fs::write(self.folder.join(name).join(LINKS), data)
            .map_err(|error| format!("Không lưu được: {error}"))
    }

    /// Something that is different when the text of a version is.
    pub(crate) fn stamp(&self, name: &str, version: u32) -> Option<(u64, SystemTime)> {
        let data = fs::metadata(self.file(name, version)).ok()?;
        Some((data.len(), data.modified().ok()?))
    }

    /// Replaces all comments on a document.
    pub fn save_comments(&self, name: &str, comments: &[Comment]) -> Result<()> {
        self.note(name, |all| *all = comments.to_vec())
    }

    /// Changes the comments on a document, starting from what others have just written.
    pub(crate) fn note<T>(
        &self,
        name: &str,
        change: impl FnOnce(&mut Vec<Comment>) -> T,
    ) -> Result<T> {
        check_name(name)?;
        if self.all_versions(name).is_empty() {
            return Err(format!("Không có tài liệu \"{name}\"."));
        }
        let _turn = self.noting.lock().unwrap_or_else(PoisonError::into_inner);
        let mut comments = self.comments(name);
        let result = change(&mut comments);
        let data = serde_json::to_vec(&comments).map_err(|error| error.to_string())?;
        fs::write(self.folder.join(name).join(COMMENTS), data)
            .map_err(|error| format!("Không lưu được nhận xét: {error}"))?;
        Ok(result)
    }

    /// Makes a document from something that was said. Returns its name.
    pub fn keep(&self, title: &str, text: &str, files: &Files) -> Result<String> {
        let bad = |char: char| char.is_control() || "\\/:*?\"<>|.".contains(char);
        let title: String = title
            .chars()
            .map(|char| if bad(char) { ' ' } else { char })
            .take(LONGEST_TITLE)
            .collect();
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let title = if title.is_empty() { "Ghi chú" } else { &title };
        let titled = text.trim_start().starts_with("# ");
        let text = if titled {
            text.into()
        } else {
            format!("# {title}\n\n{text}")
        };
        let name = self.free(&format!("{title}.docx"), "");
        self.next_turn();
        self.save(&name, &text, files)?;
        self.next_turn();
        Ok(name)
    }

    /// The name itself, or one like it when there is such a document already.
    fn free(&self, name: &str, word: &str) -> String {
        let (stem, end) = name.rsplit_once('.').expect("documents have a kind");
        let mark = |number: u32| match (number, word) {
            (1, "") => String::new(),
            (1, word) => format!(" ({word})"),
            (number, "") => format!(" ({number})"),
            (number, word) => format!(" ({word} {number})"),
        };
        let mut names = (1..).map(|number| format!("{stem}{}.{end}", mark(number)));
        names
            .find(|name| !self.folder.join(name).exists())
            .expect("there is always another number")
    }

    /// The user has changed the text, starting from `version`.
    pub fn rewrite(&self, name: &str, version: u32, text: &str, files: &Files) -> Result<()> {
        if self.load(name, None)?.version != version {
            return Err(
                "Tài liệu đã có bản mới hơn. Hãy chép phần bạn vừa sửa, đóng khung sửa rồi mở lại."
                    .into(),
            );
        }
        self.begin(Some(Origin::User));
        self.save(name, text, files)?;
        self.next_turn();
        Ok(())
    }

    /// Keeps all versions.
    pub fn rename(&self, name: &str, new: &str) -> Result<()> {
        check_name(name)?;
        check_name(new)?;
        if KINDS
            .iter()
            .any(|end| name.ends_with(end) != new.ends_with(end))
        {
            return Err("Không đổi được loại tài liệu.".into());
        }
        if self.folder.join(new).exists() {
            return Err(format!("Đã có tài liệu tên \"{new}\"."));
        }
        self.next_turn();
        fs::rename(self.folder.join(name), self.folder.join(new))
            .map_err(|error| format!("Không đổi được tên: {error}"))
    }

    /// Copies the newest version. Returns the name of the copy.
    pub fn duplicate(&self, name: &str, files: &Files) -> Result<String> {
        let Document { text, version, .. } = self.load(name, None)?;
        let copy = self.free(name, "bản sao");
        self.next_turn();
        self.save_from(&copy, &text, files, Some((name, version)))?;
        self.next_turn();
        Ok(copy)
    }

    pub(crate) fn delete(&self, name: &str, trash: &Trash) -> Result<String> {
        self.load(name, None)?;
        trash.put(Kind::Document, name, self.folder.join(name))
    }

    /// Returns the name, which is another one when it has been taken since.
    pub(crate) fn bring_back(&self, deleted: &Deleted, trash: &Trash) -> Result<String> {
        check_name(&deleted.name)?;
        let name = if self.folder.join(&deleted.name).exists() {
            self.free(&deleted.name, "khôi phục")
        } else {
            deleted.name.clone()
        };
        trash.bring_back(&deleted.id, self.folder.join(&name))?;
        Ok(name)
    }

    /// The slides of a document as the reader sees them.
    pub(crate) fn deck(
        &self,
        name: &str,
        version: Option<u32>,
        files: &Files,
        sources: bool,
        staging: Option<&Staging>,
    ) -> Result<Deck> {
        let document = self.load(name, version)?;
        let bare = document.bare().filter(|_| !sources);
        let text = bare.as_deref().unwrap_or(&document.text);
        Ok(self.draw(text, files, staging))
    }

    /// The slides of a text that nobody has saved yet.
    pub(crate) fn draw(&self, text: &str, files: &Files, staging: Option<&Staging>) -> Deck {
        Deck::of(text, files, &self.look(), staging)
    }

    /// The finished Word, Excel or PowerPoint file. Sources mean nothing to readers who do not have the files of the
    /// project, such as customers. PDF files need more than the text, see `Project::export`.
    pub fn export(
        &self,
        name: &str,
        version: Option<u32>,
        files: &Files,
        sources: bool,
    ) -> Result<Vec<u8>> {
        let text = self.load(name, version)?.text;
        if sources {
            self.finish(name, &text, files)
        } else {
            self.finish(name, &markdown::without_sources(&text), files)
        }
    }

    pub(crate) fn printer(&self) -> &Printer {
        &self.printer
    }

    pub(crate) fn look(&self) -> Look {
        let look = self.look.lock();
        look.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn set_look(&self, look: Look) {
        *self.look.lock().unwrap_or_else(PoisonError::into_inner) = look;
    }

    fn finish(&self, name: &str, text: &str, files: &Files) -> Result<Vec<u8>> {
        if name.ends_with(".xlsx") {
            excel::write(text, files)
        } else if name.ends_with(SLIDES) {
            powerpoint::write(text, files, &self.look(), None)
        } else {
            word::write(text, files, &self.look())
        }
    }

    fn lock(&self) -> MutexGuard<'_, Turn> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// End of the files that a document is kept in.
fn language(name: &str) -> &'static str {
    if name.ends_with(PDF) { "tex" } else { "md" }
}

/// The name becomes a folder and later a file, so it must be safe on Windows.
pub(crate) fn check_name(name: &str) -> Result<()> {
    let stem = KINDS.iter().find_map(|end| name.strip_suffix(end));
    let stem = stem.ok_or("Tên tài liệu phải kết thúc bằng .docx, .xlsx, .pptx hoặc .pdf.")?;
    if stem.trim().is_empty()
        || stem.starts_with('.')
        || name.contains(not_in_names)
        || name.chars().count() > 120
    {
        return Err("Tên tài liệu không hợp lệ. Không dùng các ký tự \\ / : * ? \" < > |".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(folder: &tempfile::TempDir) -> Documents {
        let own = folder.path().join(".fuku");
        Documents::new(own.join("documents"), Printer::new(None, own.join("cache")))
    }

    #[test]
    fn chapters_tell_what_a_document_is_about() {
        let text =
            "# SRS\n\n## 1. Phạm vi [[a.txt:2]]\n\n```\n## no\n```\n### 1.1\n## 2. Yêu cầu\n";
        assert_eq!(chapters(text, false), ["1. Phạm vi", "2. Yêu cầu"]);
        assert_eq!(
            chapters(
                "\\section{Quy tắc}\n\\subsection{a}\n\\section*{Phụ lục}\n",
                true
            ),
            ["Quy tắc", "Phụ lục"]
        );
    }

    #[test]
    fn what_the_agent_proposes_counts_when_the_user_agrees() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let agent = documents.proposing();
        let name = "a.docx";
        let newest = || Some(documents.load(name, None).ok()?.text);
        documents.next_message("c1", "Viết");
        agent.save(name, "một", &files).unwrap();
        assert!(documents.list().is_empty() && newest().is_none());
        assert_eq!(documents.load(name, Some(1)).unwrap().text, "một");
        documents.accept(name, 1, None, &files).unwrap();
        assert_eq!(newest().unwrap(), "một");

        // It grows over several messages, and nobody else can write meanwhile.
        documents.next_message("c1", "Sửa");
        agent.edit(name, &[("một", "hai")], &files).unwrap();
        documents.next_message("c1", "Sửa nữa");
        agent.save(name, "hai\nba", &files).unwrap();
        assert_eq!(agent.load(name, None).unwrap().version, 2);
        let now = documents.load(name, None).unwrap();
        assert_eq!(
            (&now.text[..], now.latest, now.proposal),
            ("một", 1, Some(2))
        );
        assert_eq!(documents.history(name).len(), 1);
        assert!(documents.save(name, "bốn", &files).is_err());
        assert!(documents.rewrite(name, 1, "bốn", &files).is_err());
        assert!(documents.restore(name, 1, &files).is_err());

        documents.reject(name, 2).unwrap();
        assert!(documents.reject(name, 2).is_err());
        assert_eq!(newest().unwrap(), "một");
        documents.propose_again(name, 2).unwrap();
        documents.accept(name, 2, Some("hai"), &files).unwrap();
        let now = documents.load(name, None).unwrap();
        assert_eq!((&now.text[..], now.version, now.proposal), ("hai", 2, None));
        assert!(matches!(now.origin, Some(Origin::Agent { message, .. }) if message == "Sửa nữa"));
        documents.propose_again(name, 2).unwrap();
        assert_eq!(newest().unwrap(), "một");

        documents.withdraw("c2", None);
        documents.withdraw("c1", Some(&["b.docx"]));
        assert_eq!(documents.proposal(name), Some(2));
        documents.withdraw("c1", None);
        assert_eq!(documents.proposal(name), None);
        // The next version with this number is not from the agent.
        documents.next_turn();
        documents.save(name, "của tôi", &files).unwrap();
        assert_eq!(documents.load(name, None).unwrap().origin, None);
        assert!(documents.propose_again(name, 1).is_err());
    }

    #[test]
    fn versions_follow_the_conversation() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "một\nhai\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let name = "SRS.docx";
        let save = |text: &str| documents.save(name, text, &files).unwrap();
        assert!(save("# SRS\n\nĐặt lịch [[a.txt:2]]\n").is_empty());
        // Still the same answer of the agent.
        assert_eq!(
            documents.edit(name, &[("Đặt lịch", "Hủy lịch")], &files),
            Ok(vec![])
        );
        assert_eq!(documents.load(name, None).unwrap().version, 1);
        let entry = &documents.entries()[0];
        assert!(entry.name == name && entry.version == 1 && entry.changed > 0);

        documents.next_turn();
        assert_eq!(save("x [[a.txt:3]] [[b.txt:1]] [[a.txt:1-2]]").len(), 2);
        assert_eq!(documents.load(name, None).unwrap().version, 2);
        documents.restore(name, 1, &files).unwrap();
        let now = documents.load(name, None).unwrap();
        assert_eq!(
            (now.version, &now.text[..]),
            (3, "# SRS\n\nHủy lịch [[a.txt:2]]\n")
        );
        assert_eq!(documents.list(), [name]);
    }

    #[test]
    fn every_version_tells_where_it_comes_from() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        documents.save("a.docx", "không rõ", &files).unwrap();
        documents.next_message("c1", "  Viết SRS\ncho dự án");
        documents.save("a.docx", "một", &files).unwrap();
        documents.save("a.docx", "một nữa", &files).unwrap();
        documents.rewrite("a.docx", 2, "hai", &files).unwrap();
        documents.restore("a.docx", 2, &files).unwrap();
        documents.rename("a.docx", "b.docx").unwrap();
        let history = documents.history("b.docx").into_iter();
        let origins: Vec<_> = history.map(|version| version.origin).collect();
        let agent = Origin::Agent {
            conversation: "c1".into(),
            message: "Viết SRS".into(),
        };
        let restored = Origin::Restored { from: 2 };
        assert_eq!(
            origins,
            [None, Some(agent), Some(Origin::User), Some(restored)]
        );
    }

    #[test]
    fn the_user_changes_documents_too() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        documents.save("a.docx", "một", &files).unwrap();
        documents.rewrite("a.docx", 1, "hai", &files).unwrap();
        assert!(documents.rewrite("a.docx", 1, "ba", &files).is_err());
        let copies = [(); 2].map(|()| documents.duplicate("a.docx", &files).unwrap());
        assert_eq!(copies, ["a (bản sao).docx", "a (bản sao 2).docx"]);
        for new in ["a (bản sao).docx", "b.xlsx", "../b.docx"] {
            assert!(documents.rename("a.docx", new).is_err(), "{new}");
        }
        documents.rename("a.docx", "b.docx").unwrap();
        let now = documents.load("b.docx", None).unwrap();
        assert_eq!((&now.text[..], now.latest), ("hai", 2));
        assert!(documents.load("a.docx", None).is_err());
    }

    #[test]
    fn the_user_approves_a_version() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let name = "SRS.docx";
        let save = |text: &str| {
            documents.next_turn();
            documents.save(name, text, &files).unwrap();
        };
        let standing = || {
            let standing = documents.load(name, None).unwrap().standing;
            standing.map(|one| (one.stage, one.version))
        };
        save("một");
        documents.save("b.xlsx", "# a", &files).unwrap();
        assert_eq!(
            (standing(), &documents.describe()[..]),
            (None, "SRS.docx, b.xlsx")
        );

        documents.set_stage(name, Some(Stage::Review)).unwrap();
        save("hai");
        assert!(
            documents
                .describe()
                .starts_with("SRS.docx (waiting for approval), b")
        );
        documents.set_stage(name, Some(Stage::Approved)).unwrap();
        assert_eq!(standing(), Some((Stage::Approved, 2)));
        assert!(documents.describe().starts_with("SRS.docx (approved), b"));

        // It holds for the text, not for what is written later.
        save("ba");
        assert_eq!(standing(), Some((Stage::Approved, 2)));
        assert!(
            documents
                .describe()
                .contains("after version 2 was approved")
        );
        documents.restore(name, 2, &files).unwrap();
        assert_eq!(standing(), Some((Stage::Approved, 4)));

        // A copy is a document of its own.
        let copy = documents.duplicate(name, &files).unwrap();
        assert_eq!(documents.load(&copy, None).unwrap().standing, None);
        documents.rename(name, "b.docx").unwrap();
        assert!(documents.load("b.docx", None).unwrap().standing.is_some());
        documents.set_stage("b.docx", None).unwrap();
        documents.set_stage("b.docx", None).unwrap();
        assert_eq!(documents.load("b.docx", None).unwrap().standing, None);
        assert!(documents.set_stage(name, None).is_err());
    }

    #[test]
    fn latex_documents_are_kept_like_the_others() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a_b.txt"), "một\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let name = "SRS.pdf";
        let problems = documents.save(name, "Một [[a\\_b.txt:1]] [[a_b.txt:2]]", &files);
        assert_eq!(problems.unwrap().len(), 1);
        documents
            .edit(
                name,
                &[("Một [[a\\_b.txt:1]]", "Hai [[a\\_b.txt:1]]")],
                &files,
            )
            .unwrap();
        assert_eq!(
            documents.load(name, None).unwrap().text,
            "Hai [[a_b.txt:1]] [[a_b.txt:2]]"
        );
        assert_eq!(documents.list(), [name]);
        assert!(documents.rename(name, "SRS.docx").is_err());
        documents.duplicate(name, &files).unwrap();
    }

    #[test]
    fn slides_are_kept_like_the_others() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "Mỗi ca 20 phút\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let name = "Kickoff.pptx";
        let text = "# Kickoff\n\n## Mỗi ca 20 phút\n\n- Một ý [[a.txt:1]]\n";
        assert_eq!(documents.save(name, text, &files).unwrap(), [""; 0]);
        documents.next_turn();
        documents
            .save(name, "# Kickoff\n\n## Trống\n", &files)
            .unwrap();
        let count = |version| {
            documents
                .deck(name, version, &files, true, None)
                .unwrap()
                .slides
                .len()
        };
        assert_eq!((count(Some(1)), count(None)), (2, 2));
        assert_eq!(
            documents
                .deck(name, None, &files, true, None)
                .unwrap()
                .remarks(),
            ["Slide 2 \"Trống\": chỉ có tiêu đề, chưa có nội dung."]
        );
        // What somebody is typing can be seen as well, and is no version yet.
        let typed = documents.draw(
            "# Kickoff\n\n## Một\n\n- Ý\n\n## Hai\n\n- Ý\n",
            &files,
            None,
        );
        assert_eq!(typed.slides.len(), 3);
        assert_eq!(documents.load(name, None).unwrap().latest, 2);
        let file = |sources| {
            let data = documents.export(name, Some(1), &files, sources).unwrap();
            assert!(data.starts_with(b"PK"));
            String::from_utf8_lossy(&data).contains("notesSlide2.xml")
        };
        // Only the notes say where something comes from.
        assert_eq!((file(true), file(false)), (true, false));
    }

    #[test]
    fn long_documents_are_read_in_parts() {
        let page = |name: &str, text: &str, start| {
            let document = Document {
                name: name.into(),
                version: 1,
                latest: 1,
                standing: None,
                proposal: None,
                origin: None,
                text: text.into(),
            };
            document.page(start)
        };
        assert_eq!(page("a.docx", "# Một\nhai", 0).unwrap(), "# Một\nhai");
        let long = format!("# Một\n{}## Cuối\nhết", "chữ\n".repeat(20_000));
        let first = page("a.docx", &long, 0).unwrap();
        assert!(first.contains("\n1: # Một\n20002: ## Cuối\n"));
        let (mut start, mut whole) = (1, String::new());
        loop {
            let part = page("a.docx", &long, start.max(2)).unwrap();
            let (head, text) = part.split_once("\n\n").unwrap();
            assert!(part.len() < PAGE + 300);
            whole.push_str(text);
            let Some((_, next)) = head.split_once("start = ") else {
                break;
            };
            start = next.split('.').next().unwrap().parse().unwrap();
        }
        assert_eq!(format!("# Một\n{whole}"), long + "\n");
        assert!(page("a.docx", "x", 5).is_err());
        let latex = format!("\\section{{A}}\n{}\\subsection{{B}}", "x\n".repeat(20_000));
        let first = page("a.pdf", &latex, 1).unwrap();
        assert!(first.contains("\n20002: \\subsection{B}\n"));
    }

    #[test]
    fn several_parts_change_together_or_not_at_all() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        documents.save("a.docx", "một hai ba", &files).unwrap();
        let problem = documents.edit("a.docx", &[("một", "1"), ("bốn", "4")], &files);
        assert!(problem.unwrap_err().starts_with("Chưa sửa gì. Chỗ thứ 2:"));
        let text = || documents.load("a.docx", None).unwrap().text;
        assert_eq!(text(), "một hai ba");
        documents
            .edit("a.docx", &[("một", "1"), ("1 hai", "1 2")], &files)
            .unwrap();
        assert_eq!(text(), "1 2 ba");
    }

    #[test]
    fn unsafe_names_and_unclear_edits_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        for name in ["SRS", "../x.docx", ".docx", "a/b.docx", "a:b.xlsx"] {
            assert!(documents.save(name, "x", &files).is_err(), "{name}");
        }
        documents.save("a.docx", "một một", &files).unwrap();
        for old in ["một", "ba", ""] {
            assert!(documents.edit("a.docx", &[(old, "hai")], &files).is_err());
        }
    }

    #[test]
    fn changes_of_sources_are_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let source = |text: &str| fs::write(folder.path().join("a.txt"), text).unwrap();
        source("một\nca 20 phút\nba\n");
        fs::write(folder.path().join("b.txt"), "x\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let name = "SRS.docx";
        let text = "- Ca 20 phút [[a.txt:2]]\n- Ba [[a.txt:3]]\n- X [[b.txt:1]]\n";
        documents.save(name, text, &files).unwrap();
        assert_eq!(documents.outdated(name, &files), Ok(vec![]));

        source("không\nmột\nca 30  phút\nba\n");
        fs::remove_file(folder.path().join("b.txt")).unwrap();
        let now = |documents: &Documents| -> Vec<Now> {
            let outdated = documents.outdated(name, &files).unwrap();
            outdated.into_iter().map(|one| one.now).collect()
        };
        let changed = Now::Changed {
            text: "một".into()
        };
        let moved = Now::Moved { first: 4, last: 4 };
        assert_eq!(now(&documents), [changed.clone(), moved, Now::Missing]);

        // Only the places of what has moved are corrected without the agent.
        assert_eq!(documents.follow_sources(name, &files), Ok(1));
        assert_eq!(documents.follow_sources(name, &files), Ok(0));
        assert_eq!(now(&documents), [changed.clone(), Now::Missing]);
        let text = documents.load(name, None).unwrap();
        assert!(text.version == 2 && text.text.contains("Ba [[a.txt:4]]"));

        // A line that has been written again says what its source says now.
        documents
            .edit(
                name,
                &[("Ca 20 phút [[a.txt:2]]", "Ca 30 phút [[a.txt:3]]")],
                &files,
            )
            .unwrap();
        assert_eq!(now(&documents), [Now::Missing]);
        documents.restore(name, 2, &files).unwrap();
        assert_eq!(now(&documents), [changed, Now::Missing]);
        let copy = documents.duplicate(name, &files).unwrap();
        assert_eq!(documents.outdated(&copy, &files).unwrap().len(), 2);
        documents.confirm_sources(name, &files).unwrap();
        assert_eq!(now(&documents), []);
        assert_eq!(documents.list().len(), 2);
    }

    #[test]
    fn answers_become_documents_and_can_be_commented_on() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let names = ["Câu hỏi: ca/khám?", "Câu hỏi  ca khám", "..."]
            .map(|title| documents.keep(title, "Một\n", &files).unwrap());
        assert_eq!(
            names,
            [
                "Câu hỏi ca khám.docx",
                "Câu hỏi ca khám (2).docx",
                "Ghi chú.docx"
            ]
        );
        let text = documents.load(&names[0], None).unwrap().text;
        assert_eq!(text, "# Câu hỏi ca khám\n\nMột\n");
        documents.keep("a", "# B\nx", &files).unwrap();
        assert_eq!(documents.load("a.docx", None).unwrap().text, "# B\nx");

        let comments = [Comment {
            quote: "B".into(),
            text: "Đổi tên".into(),
            by: None,
            correction: None,
        }];
        assert_eq!(documents.comments("a.docx"), []);
        documents.save_comments("a.docx", &comments).unwrap();
        documents.rename("a.docx", "c.docx").unwrap();
        assert_eq!(documents.comments("c.docx"), comments);
        assert!(documents.save_comments("a.docx", &comments).is_err());
    }
}
