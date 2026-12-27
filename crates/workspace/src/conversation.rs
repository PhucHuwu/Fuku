//! Conversations, kept so that they can be read and continued later, with any engine.

use std::{
    cmp::Reverse,
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use fuku_diagram::KINDS;
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Call, Deleted, Kind, Memory, Outline, Result, Trash,
    markdown::seen,
    pictures::is_picture,
    search::{Words, search},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    /// Seconds since 1970.
    pub changed: u64,
    /// Kept at the top of the list.
    #[serde(default)]
    pub pinned: bool,
    /// Put away until something new is said.
    #[serde(default)]
    pub archived: bool,
    pub entries: Vec<Entry>,
    /// How full the model's memory was after the last answer.
    #[serde(default)]
    pub context: Option<Memory>,
    /// What the user has taken back and may still want again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverted: Option<Reverted>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reverted {
    pub entries: Vec<Entry>,
    /// Documents that went back as well.
    #[serde(default)]
    pub documents: Vec<Undone>,
    /// How much the model had in mind.
    #[serde(default)]
    pub context: Option<Memory>,
}

/// A document as it was before the user went back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Undone {
    pub name: String,
    pub version: u32,
    /// Where it lies in the trash, when it did not exist at the time the user went back to.
    pub trash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Entry {
    User {
        text: String,
        #[serde(default)]
        files: Vec<String>,
        /// Part of the document that the message is about.
        #[serde(default)]
        quote: Option<String>,
        /// Title of the skill the user picked.
        #[serde(default)]
        skill: Option<String>,
        /// The newest version of every document when the message was sent, to go back to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        versions: Option<BTreeMap<String, u32>>,
    },
    Agent {
        text: String,
    },
    /// Stands for everything before it when the agent goes on.
    Summary {
        text: String,
    },
    /// Something the agent did.
    Tool {
        action: String,
        target: String,
        ok: bool,
    },
    /// The agent wants the user to choose. The answer is the next message.
    Question {
        questions: Vec<Question>,
    },
    /// What the agent would write. The user approves it, perhaps with changes, in the next message.
    Outline(Outline),
    /// The agent thinks that a service would help. Only the user can connect it.
    Offer {
        title: String,
        address: String,
        reason: String,
    },
    /// What the agent is going to do, and how far it is.
    Plan {
        steps: Vec<Step>,
    },
    /// A version of a document that only counts when the user agrees.
    Proposal {
        document: String,
        version: u32,
        state: Verdict,
        /// The agent knows what the user has decided.
        #[serde(default)]
        told: bool,
    },
    /// Something that the agent may only do when the user agrees.
    Approval {
        tool: String,
        action: String,
        target: String,
        input: Value,
        state: Verdict,
    },
    Error {
        text: String,
    },
    Stopped,
    /// What the answer before it has taken.
    Usage(Spent),
}

/// What the user has said about something that the agent wants to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Waiting,
    Accepted,
    Rejected,
    /// Something else has taken its place.
    Gone,
}

/// What one answer has taken, in tokens.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spent {
    pub model: String,
    /// All that the model has read, over and over with each use of a tool.
    pub input: u64,
    /// The part of `input` that the server still knew.
    pub cached: u64,
    pub output: u64,
    /// How often the model was called, or 0 when nobody has told.
    pub calls: u64,
    pub seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Question {
    /// A short question in plain words, in the language of the user
    pub question: String,
    /// 2 to 5 short options, the recommended one first. The user can always write something else, so no option "Other" is needed
    #[serde(default)]
    pub options: Vec<String>,
    /// true if several options can be chosen
    #[serde(default)]
    pub multiple: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Step {
    /// What to do, in a few words, in the language of the user
    pub text: String,
    pub state: State,
}

/// todo: not started, doing: in progress, done: finished
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Todo,
    Doing,
    Done,
}

/// What happens while the agent answers.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    /// The next words of the answer.
    Text {
        text: String,
    },
    Entry {
        entry: Entry,
    },
    /// A document has a new text.
    Document {
        name: String,
    },
    /// Something was noted beside a document.
    Comments {
        name: String,
    },
    Context {
        context: Memory,
    },
    /// The agent sums up the conversation, which takes a while.
    Compacting,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Heading {
    pub id: String,
    pub title: String,
    pub changed: u64,
    pub pinned: bool,
    pub archived: bool,
}

impl From<Conversation> for Heading {
    fn from(conversation: Conversation) -> Self {
        Self {
            id: conversation.id,
            title: conversation.title,
            changed: conversation.changed,
            pinned: conversation.pinned,
            archived: conversation.archived,
        }
    }
}

/// A conversation in which some words were found.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    pub id: String,
    pub title: String,
    /// The words with some text around them. Nothing when only the title fits.
    pub excerpt: Option<String>,
}

impl Conversation {
    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::Text { text } => match self.entries.last_mut() {
                Some(Entry::Agent { text: known }) => known.push_str(text),
                _ => self.entries.push(Entry::Agent { text: text.clone() }),
            },
            Event::Entry { entry } => {
                self.archived &= !matches!(entry, Entry::User { .. });
                if let Entry::Proposal { document, .. } = entry {
                    // One card for a document, at the end.
                    self.entries.retain(|one| {
                        !matches!(one, Entry::Proposal { document: known, state: Verdict::Waiting, .. } if known == document)
                    });
                }
                if matches!(entry, Entry::Approval { .. }) && self.answer().any(|one| one == entry)
                {
                    return;
                }
                match self.plan().filter(|_| matches!(entry, Entry::Plan { .. })) {
                    Some(plan) => *plan = entry.clone(),
                    None => self.entries.push(entry.clone()),
                }
            }
            Event::Context { context } => self.context = Some(context.clone()),
            Event::Document { .. } | Event::Comments { .. } | Event::Compacting => {}
        }
        if let Event::Entry {
            entry: Entry::Summary { .. },
        } = event
        {
            self.context = None;
        }
    }

    /// What has come since the last message of the user, with the newest first.
    fn answer(&self) -> impl Iterator<Item = &Entry> {
        let answer = self.entries.iter().rev();
        answer.take_while(|entry| !matches!(entry, Entry::User { .. }))
    }

    /// The user has decided about a proposal, or wants to think again.
    pub fn decide(&mut self, name: &str, number: u32, verdict: Verdict) {
        // Another proposal can have had the same number before.
        for entry in self.entries.iter_mut().rev() {
            if let Entry::Proposal {
                document,
                version,
                state,
                told,
            } = entry
                && (&document[..], *version) == (name, number)
            {
                (*state, *told) = (verdict, false);
                return;
            }
        }
    }

    /// The user sends a message. What still waits for permission is only done when its entry is among the `approved`.
    /// Returns that, and what the agent has to know about the decisions of the user.
    pub fn settle(&mut self, approved: &[usize]) -> (Vec<Call>, String) {
        let (mut calls, mut news) = (Vec::new(), String::new());
        for (at, entry) in self.entries.iter_mut().enumerate() {
            match entry {
                Entry::Approval {
                    tool,
                    target,
                    input,
                    state,
                    ..
                } if *state == Verdict::Waiting => {
                    if approved.contains(&at) {
                        *state = Verdict::Accepted;
                        calls.push(Call {
                            tool: tool.clone(),
                            input: input.clone(),
                        });
                    } else {
                        *state = Verdict::Rejected;
                        let _ = writeln!(
                            news,
                            "(The user has not allowed {tool} {target}. It was not done.)"
                        );
                    }
                }
                Entry::Proposal {
                    document,
                    state,
                    told,
                    ..
                } if !*told => {
                    *told = *state != Verdict::Waiting;
                    let _ = writeln!(news, "({})", decision(document, *state));
                }
                _ => {}
            }
        }
        (calls, news)
    }

    /// The list of steps in the answer to the last message. It is brought up to date where it is.
    fn plan(&mut self) -> Option<&mut Entry> {
        let answer = self.entries.iter_mut().rev();
        let mut answer = answer.take_while(|entry| !matches!(entry, Entry::User { .. }));
        answer.find(|entry| matches!(entry, Entry::Plan { .. }))
    }

    /// A new conversation that goes on after the entry at `index`. This one stays as it is.
    pub fn fork(&self, index: usize) -> Result<Self> {
        let entries = self
            .entries
            .get(..=index)
            .ok_or("Không tìm thấy tin nhắn này.")?;
        Ok(Self {
            title: format!("{} (nhánh)", self.title.trim_end_matches(" (nhánh)")),
            entries: entries.into(),
            ..Self::default()
        })
    }

    /// What was said, as a document in Markdown.
    pub(crate) fn document(&self) -> String {
        let mut text = format!("# {}\n", literal(&self.title));
        let mut agent = false;
        for entry in &self.entries {
            let speaks = matches!(
                entry,
                Entry::Agent { .. } | Entry::Question { .. } | Entry::Outline(_)
            );
            if speaks && !agent {
                text.push_str("\n**Fuku**\n");
                agent = true;
            }
            match entry {
                Entry::User {
                    text: said,
                    files,
                    quote,
                    ..
                } => {
                    agent = false;
                    text.push_str("\n**Bạn**\n\n");
                    if let Some(drawing) = quote.as_ref().filter(|quote| is_drawing(quote)) {
                        let _ = writeln!(text, "*Về hình này:*\n\n{drawing}\n");
                    } else if let Some(quote) = quote {
                        let _ = writeln!(text, "> *Về đoạn:* {}\n>", quoted(quote));
                    }
                    let _ = writeln!(text, "> {}", quoted(said));
                    for path in files.iter().filter(|path| is_picture(path)) {
                        let _ = writeln!(text, "\n![{}]({path})", literal(path));
                    }
                    if !files.is_empty() {
                        let names: Vec<_> = files.iter().map(|path| literal(path)).collect();
                        let _ = writeln!(text, "\nĐính kèm: {}", names.join(", "));
                    }
                }
                Entry::Agent { text: said } => {
                    let _ = writeln!(text, "\n{}", HEADING.replace_all(said, "##$0"));
                }
                Entry::Question { questions } => {
                    for Question {
                        question, options, ..
                    } in questions
                    {
                        let _ = writeln!(text, "\n{}\n", literal(question));
                        for option in options {
                            let _ = writeln!(text, "- {}", literal(option));
                        }
                    }
                }
                Entry::Outline(outline) => {
                    let name = literal(&outline.document);
                    let _ = write!(text, "\nDàn ý cho {name}\n\n{}", outline.list(literal));
                }
                Entry::Tool {
                    action,
                    target,
                    ok: true,
                } if action == "write" || action == "edit" => {
                    let _ = writeln!(text, "\n*Đã sửa tài liệu {}*", literal(target));
                }
                Entry::Proposal {
                    document,
                    state: Verdict::Accepted,
                    ..
                } => {
                    let _ = writeln!(text, "\n*Đã sửa tài liệu {}*", literal(document));
                }
                _ => {}
            }
        }
        text
    }

    /// Takes a message of the user back, with everything after it. When that is more than its answer, the old
    /// conversation stays as it is and this becomes a new one.
    pub fn rewind(&mut self, index: usize) -> Result<()> {
        if !matches!(self.entries.get(index), Some(Entry::User { .. })) {
            return Err("Không tìm thấy tin nhắn này.".into());
        }
        let later = &self.entries[index + 1..];
        if later
            .iter()
            .any(|entry| matches!(entry, Entry::User { .. }))
        {
            self.id.clear();
            self.pinned = false;
            self.archived = false;
        }
        self.entries.truncate(index);
        self.context = None;
        Ok(())
    }

    /// Names of the documents that the agent wrote or changed from the entry at `index` on.
    pub(crate) fn written(&self, index: usize) -> Vec<&str> {
        let mut names = Vec::new();
        for entry in self.entries.iter().skip(index) {
            let name = match entry {
                Entry::Tool {
                    action,
                    target,
                    ok: true,
                } if action == "write" || action == "edit" => &target[..],
                Entry::Proposal {
                    document,
                    state: Verdict::Accepted,
                    ..
                } => document,
                _ => continue,
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The first place with the words. Nothing around them when only the title has them.
    fn find(&self, words: &Words) -> Option<Option<String>> {
        fn line<'a>(text: &'a str, words: &Words) -> Option<&'a str> {
            text.lines().find(|line| words.are_in(line))
        }
        let line = self.entries.iter().find_map(|entry| match entry {
            Entry::User { text, .. } => line(text, words).map(Into::into),
            Entry::Agent { text } => line(text, words).map(seen),
            _ => None,
        });
        match line {
            Some(line) => Some(Some(words.excerpt(&line))),
            None => words.are_in(&self.title).then_some(None),
        }
    }
}

/// What the agent has to know about a proposal.
pub(crate) fn decision(document: &str, state: Verdict) -> String {
    match state {
        Verdict::Waiting => {
            format!("The user has not decided about your proposal for {document} yet.")
        }
        Verdict::Accepted => format!(
            "The user has accepted your proposal for {document}, perhaps without some of the changes. Read the document again before you change it."
        ),
        Verdict::Rejected => format!(
            "The user has rejected your proposal for {document}. The document is as it was before."
        ),
        Verdict::Gone => format!("Your proposal for {document} is gone."),
    }
}

/// Headings of an answer lie below the title of the conversation.
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^#{1,4} ").unwrap());

/// Words that must not be taken for Markdown.
fn literal(text: &str) -> String {
    let mut safe = String::new();
    for char in text.chars() {
        if char.is_ascii_punctuation() && !".,:;?!/%()\"'".contains(char) {
            safe.push('\\');
        }
        safe.push(char);
    }
    safe
}

/// A message can be about a drawing instead of some words.
fn is_drawing(quote: &str) -> bool {
    let first = quote.lines().next();
    let kind = first.and_then(|line| line.strip_prefix("```"));
    kind.is_some_and(|kind| KINDS.contains(&kind))
}

/// Every line of a message stays a line.
fn quoted(text: &str) -> String {
    let lines: Vec<_> = text.trim().lines().map(literal).collect();
    lines.join("  \n> ")
}

/// Seconds since 1970.
pub(crate) fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs())
}

/// When a file was changed, and its size.
type Stamp = (SystemTime, u64);

pub struct Conversations {
    folder: PathBuf,
    /// What stands in files that have not changed since. There can be hundreds, and the list is wanted all the time.
    known: Mutex<BTreeMap<String, (Stamp, Heading)>>,
}

impl Conversations {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            known: Mutex::default(),
        }
    }

    fn known(&self) -> MutexGuard<'_, BTreeMap<String, (Stamp, Heading)>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The id and the stamp of each.
    fn files(&self) -> impl Iterator<Item = (String, Stamp)> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        entries.filter_map(|entry| {
            let id = entry.path().file_stem()?.to_str()?.to_string();
            let data = entry.metadata().ok()?;
            Some((id, (data.modified().ok()?, data.len())))
        })
    }

    /// Conversations with the words in their title or text, newest first.
    pub fn search(&self, wanted: &str) -> Vec<Hit> {
        let all = self.files().filter_map(|(id, _)| self.load(&id).ok());
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|conversation| Reverse(conversation.changed));
        search(wanted, |words| {
            let hit = |one: &Conversation| {
                Some(Hit {
                    excerpt: one.find(words)?,
                    id: one.id.clone(),
                    title: one.title.clone(),
                })
            };
            all.iter().filter_map(hit).collect()
        })
    }

    /// Pinned ones first, then newest first.
    pub fn list(&self) -> Vec<Heading> {
        let mut known = self.known();
        let read = |(id, stamp): (String, Stamp)| {
            let heading = match known.remove(&id) {
                Some((before, heading)) if before == stamp => heading,
                _ => self.load(&id).ok()?.into(),
            };
            Some((id, (stamp, heading)))
        };
        let found = self.files().filter_map(read).collect();
        *known = found;
        let headings = known.values().map(|(_, heading)| heading.clone());
        let mut headings: Vec<_> = headings.collect();
        headings.sort_by_key(|heading| Reverse((heading.pinned, heading.changed)));
        headings
    }

    pub fn load(&self, id: &str) -> Result<Conversation> {
        let data = fs::read(self.file(id)?).map_err(|_| "Không tìm thấy cuộc trò chuyện.")?;
        serde_json::from_slice(&data).map_err(|_| "Cuộc trò chuyện này bị hỏng.".into())
    }

    /// Something was said just now.
    pub fn save(&self, conversation: &mut Conversation) -> Result<()> {
        conversation.changed = now();
        self.store(conversation)
    }

    /// Gives a new conversation its id.
    pub fn store(&self, conversation: &mut Conversation) -> Result<()> {
        if conversation.id.is_empty() {
            conversation.id = format!("{:016x}", rand::random::<u64>());
        }
        let file = self.file(&conversation.id)?;
        let data = serde_json::to_vec(conversation).map_err(|error| error.to_string())?;
        fs::create_dir_all(&self.folder)
            .and_then(|()| tempfile::NamedTempFile::new_in(&self.folder))
            .and_then(|temporary| {
                fs::write(temporary.path(), data)?;
                temporary.persist(file).map_err(|error| error.error)
            })
            .map_err(|error| format!("Không lưu được cuộc trò chuyện: {error}"))?;
        // Some systems only tell the time in seconds, in which more than one thing can happen.
        self.known().remove(&conversation.id);
        Ok(())
    }

    pub(crate) fn delete(&self, id: &str, trash: &Trash) -> Result<String> {
        let title = self.load(id).map_or_else(|_| id.into(), |one| one.title);
        trash.put(Kind::Conversation, &title, self.file(id)?)
    }

    /// Returns the id.
    pub(crate) fn bring_back(&self, deleted: &Deleted, trash: &Trash) -> Result<String> {
        let id = format!("{:016x}", rand::random::<u64>());
        trash.bring_back(&deleted.id, self.file(&id)?)?;
        let mut conversation = self.load(&id)?;
        conversation.id.clone_from(&id);
        self.store(&mut conversation)?;
        Ok(id)
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        if id.len() != 16 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Không tìm thấy cuộc trò chuyện.".into());
        }
        Ok(self.folder.join(format!("{id}.json")))
    }
}

#[cfg(test)]
mod tests {
    use crate::Section;

    use super::*;

    fn user(text: &str) -> Entry {
        Entry::User {
            text: text.into(),
            files: vec![],
            quote: None,
            skill: None,
            versions: None,
        }
    }

    fn agent(text: &str) -> Entry {
        Entry::Agent { text: text.into() }
    }

    #[test]
    fn the_user_decides_about_what_waits() {
        let proposal = |version| Entry::Proposal {
            document: "a.docx".into(),
            version,
            state: Verdict::Waiting,
            told: false,
        };
        let approval = |text: &str| Entry::Approval {
            tool: "service_create".into(),
            action: "change".into(),
            target: "Jira".into(),
            input: serde_json::json!({ "text": text }),
            state: Verdict::Waiting,
        };
        let mut talk = Conversation::default();
        for entry in [
            proposal(2),
            approval("a"),
            approval("b"),
            approval("a"),
            proposal(2),
        ] {
            talk.apply(&Event::Entry { entry });
        }
        assert_eq!(talk.entries, [approval("a"), approval("b"), proposal(2)]);
        talk.decide("a.docx", 2, Verdict::Rejected);
        let (calls, news) = talk.settle(&[1, 2]);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].input["text"], "b");
        assert!(news.contains("not allowed service_create") && news.contains("rejected"));
        // Nothing is done or told twice.
        assert_eq!(talk.settle(&[0, 1, 2]), (vec![], String::new()));
        talk.apply(&Event::Entry { entry: proposal(2) });
        assert_eq!(talk.entries.len(), 4);
        talk.decide("a.docx", 2, Verdict::Accepted);
        assert_eq!(talk.written(0), ["a.docx"]);
        assert!(talk.settle(&[]).1.contains("accepted"));
    }

    #[test]
    fn conversations_are_found_without_accents_and_pinned_ones_come_first() {
        let folder = tempfile::tempdir().unwrap();
        let conversations = Conversations::new(folder.path().into());
        let mut first = Conversation {
            title: "Viết SRS".into(),
            entries: vec![
                user("Viết SRS"),
                agent("Xong.\n- Bệnh nhân được **ĐỔI** lịch khám."),
            ],
            ..Conversation::default()
        };
        conversations.save(&mut first).unwrap();
        first.changed = 5;
        first.pinned = true;
        conversations.store(&mut first).unwrap();
        let mut second = Conversation {
            title: "Đổi mẫu".into(),
            ..Conversation::default()
        };
        conversations.save(&mut second).unwrap();

        let titles = |list: Vec<Heading>| list.into_iter().map(|one| one.title).collect::<Vec<_>>();
        assert_eq!(titles(conversations.list()), ["Viết SRS", "Đổi mẫu"]);
        let found = conversations.search(" doi ");
        assert_eq!(found[0].excerpt, None);
        let excerpt = found[1].excerpt.as_deref();
        assert_eq!(excerpt, Some("Bệnh nhân được ĐỔI lịch khám."));
        assert!(conversations.search("doi mat khau").is_empty());
        assert!(conversations.search(" ").is_empty());
    }

    #[test]
    fn the_list_only_reads_what_has_changed() {
        let folder = tempfile::tempdir().unwrap();
        let conversations = Conversations::new(folder.path().into());
        let titles = || {
            let list = conversations.list().into_iter();
            list.map(|one| one.title).collect::<Vec<_>>()
        };
        let mut srs = Conversation {
            title: "SRS 1".into(),
            ..Conversation::default()
        };
        conversations.save(&mut srs).unwrap();
        assert_eq!(titles(), ["SRS 1"]);
        let file = conversations.file(&srs.id).unwrap();
        let time = fs::metadata(&file).unwrap().modified().unwrap();
        let set_time = |time| {
            let file = fs::File::options().write(true).open(&file).unwrap();
            file.set_modified(time).unwrap();
        };

        // Fuku knows what it has changed, even when the file does not tell.
        srs.title = "SRS 2".into();
        conversations.store(&mut srs).unwrap();
        set_time(time);
        assert_eq!(titles(), ["SRS 2"]);

        // Someone else has changed it.
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replace("SRS 2", "SRS 3")).unwrap();
        set_time(time);
        assert_eq!(titles(), ["SRS 2"]);
        set_time(time + std::time::Duration::from_secs(2));
        assert_eq!(titles(), ["SRS 3"]);
        fs::remove_file(&file).unwrap();
        assert!(titles().is_empty());
    }

    #[test]
    fn taking_back_an_old_message_keeps_the_old_conversation() {
        let conversation = Conversation {
            id: "a".into(),
            entries: vec![user("1"), agent("x"), user("2"), agent("y")],
            ..Conversation::default()
        };
        let mut last = conversation.clone();
        last.rewind(2).unwrap();
        assert_eq!((&last.id[..], last.entries.len()), ("a", 2));
        let mut first = conversation.clone();
        first.rewind(0).unwrap();
        assert_eq!((&first.id[..], first.entries.len()), ("", 0));
        assert!(conversation.clone().rewind(1).is_err());
        assert!(conversation.clone().rewind(9).is_err());
    }

    #[test]
    fn a_plan_is_brought_up_to_date_where_it_is() {
        let plan = |state| Entry::Plan {
            steps: vec![Step {
                text: "Đọc biên bản".into(),
                state,
            }],
        };
        let mut conversation = Conversation::default();
        let entries = [
            user("Một"),
            plan(State::Doing),
            agent("Đang đọc."),
            plan(State::Done),
            user("Hai"),
            plan(State::Todo),
        ];
        for entry in entries {
            conversation.apply(&Event::Entry { entry });
        }
        let expected = [
            user("Một"),
            plan(State::Done),
            agent("Đang đọc."),
            user("Hai"),
            plan(State::Todo),
        ];
        assert_eq!(conversation.entries, expected);
    }

    #[test]
    fn a_new_message_takes_a_conversation_out_of_the_archive() {
        let mut conversation = Conversation {
            archived: true,
            ..Conversation::default()
        };
        let entry = agent("Xong.");
        conversation.apply(&Event::Entry { entry });
        assert!(conversation.archived);
        let entry = user("Làm tiếp");
        conversation.apply(&Event::Entry { entry });
        assert!(!conversation.archived);
    }

    #[test]
    fn a_conversation_can_go_on_in_two_ways() {
        let conversation = Conversation {
            id: "a".into(),
            title: "SRS".into(),
            pinned: true,
            archived: true,
            entries: vec![user("Một"), agent("1"), user("Hai"), agent("2")],
            ..Conversation::default()
        };
        let fork = conversation.fork(1).unwrap();
        assert_eq!(fork.title, "SRS (nhánh)");
        assert!(fork.id.is_empty() && !fork.pinned && !fork.archived);
        assert_eq!(fork.entries, conversation.entries[..2]);
        assert_eq!(fork.fork(0).unwrap().title, "SRS (nhánh)");
        assert!(conversation.fork(4).is_err());
    }

    #[test]
    fn a_conversation_reads_well_as_a_document() {
        let conversation = Conversation {
            title: "Viết #1".into(),
            entries: vec![
                Entry::User {
                    text: "# Sửa *mục* 2\nvà 3".into(),
                    files: vec!["anh_1.png".into()],
                    quote: Some("cũ".into()),
                    skill: None,
                    versions: None,
                },
                Entry::Question {
                    questions: vec![Question {
                        question: "Loại nào?".into(),
                        options: vec!["Word".into()],
                        multiple: false,
                    }],
                },
                Entry::Outline(Outline {
                    document: "SRS_1.docx".into(),
                    sections: vec![
                        Section {
                            title: "Quy tắc *".into(),
                            level: 1,
                            note: "lấy từ biên bản".into(),
                        },
                        Section {
                            title: "Đổi lịch".into(),
                            level: 2,
                            note: String::new(),
                        },
                    ],
                }),
                agent("# Kết quả\n**Xong**"),
                Entry::User {
                    text: "Thêm actor".into(),
                    files: vec![],
                    quote: Some("```usecase\nA: B\n```".into()),
                    skill: None,
                    versions: None,
                },
            ],
            ..Conversation::default()
        };
        let expected = "# Viết \\#1

**Bạn**

> *Về đoạn:* cũ
>
> \\# Sửa \\*mục\\* 2  
> và 3

![anh\\_1.png](anh_1.png)

Đính kèm: anh\\_1.png

**Fuku**

Loại nào?

- Word

Dàn ý cho SRS\\_1.docx

- Quy tắc \\*: lấy từ biên bản
  - Đổi lịch

### Kết quả
**Xong**

**Bạn**

*Về hình này:*

```usecase
A: B
```

> Thêm actor
";
        assert_eq!(conversation.document(), expected);
    }
}
