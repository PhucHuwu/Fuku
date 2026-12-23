//! Conversations, kept so that they can be read and continued later, with any engine.

use std::{fs, path::PathBuf, time::UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::Result;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    /// Seconds since 1970.
    pub changed: u64,
    pub entries: Vec<Entry>,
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
    },
    Agent {
        text: String,
    },
    /// Something the agent did.
    Tool {
        action: String,
        target: String,
        ok: bool,
    },
    Error {
        text: String,
    },
    Stopped,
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
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Heading {
    pub id: String,
    pub title: String,
    pub changed: u64,
}

impl Conversation {
    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::Text { text } => match self.entries.last_mut() {
                Some(Entry::Agent { text: known }) => known.push_str(text),
                _ => self.entries.push(Entry::Agent { text: text.clone() }),
            },
            Event::Entry { entry } => self.entries.push(entry.clone()),
            Event::Document { .. } => {}
        }
    }
}

pub struct Conversations {
    folder: PathBuf,
}

impl Conversations {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Heading> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let ids = entries.filter_map(|entry| Some(entry.path().file_stem()?.to_str()?.to_string()));
        let mut headings: Vec<_> = ids
            .filter_map(|id| self.load(&id).ok())
            .map(
                |Conversation {
                     id, title, changed, ..
                 }| Heading { id, title, changed },
            )
            .collect();
        headings.sort_by_key(|heading| std::cmp::Reverse(heading.changed));
        headings
    }

    pub fn load(&self, id: &str) -> Result<Conversation> {
        let data = fs::read(self.file(id)?).map_err(|_| "Không tìm thấy cuộc trò chuyện.")?;
        serde_json::from_slice(&data).map_err(|_| "Cuộc trò chuyện này bị hỏng.".into())
    }

    /// Gives a new conversation its id.
    pub fn save(&self, conversation: &mut Conversation) -> Result<()> {
        if conversation.id.is_empty() {
            conversation.id = format!("{:016x}", rand::random::<u64>());
        }
        conversation.changed = UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs());
        let file = self.file(&conversation.id)?;
        let data = serde_json::to_vec(conversation).map_err(|error| error.to_string())?;
        fs::create_dir_all(&self.folder)
            .and_then(|()| tempfile::NamedTempFile::new_in(&self.folder))
            .and_then(|temporary| {
                fs::write(temporary.path(), data)?;
                temporary.persist(file).map_err(|error| error.error)
            })
            .map(|_| ())
            .map_err(|error| format!("Không lưu được cuộc trò chuyện: {error}"))
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        fs::remove_file(self.file(id)?).map_err(|error| format!("Không xóa được: {error}"))
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        if id.len() != 16 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Không tìm thấy cuộc trò chuyện.".into());
        }
        Ok(self.folder.join(format!("{id}.json")))
    }
}
