//! Conversations, kept so that they can be read and continued later, with any engine.

use std::{cmp::Reverse, fs, path::PathBuf, time::UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::{Result, files::fold};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    /// Seconds since 1970.
    pub changed: u64,
    /// Kept at the top of the list.
    #[serde(default)]
    pub pinned: bool,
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
    pub pinned: bool,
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
            Event::Entry { entry } => self.entries.push(entry.clone()),
            Event::Document { .. } => {}
        }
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
        }
        self.entries.truncate(index);
        Ok(())
    }

    /// The first place with the words, which are folded already.
    fn find(&self, wanted: &str) -> Option<Option<String>> {
        let texts = self.entries.iter().filter_map(|entry| match entry {
            Entry::User { text, .. } | Entry::Agent { text } => Some(text),
            _ => None,
        });
        let line = texts
            .flat_map(|text| text.lines())
            .find(|line| fold(line).contains(wanted));
        match line {
            Some(line) => Some(Some(excerpt(line, wanted))),
            None => fold(&self.title).contains(wanted).then_some(None),
        }
    }
}

const BEFORE: usize = 30;
const EXCERPT: usize = 120;

fn excerpt(line: &str, wanted: &str) -> String {
    // Folding keeps the number of letters, apart from rare ones where the excerpt starts a little off.
    let folded = fold(line);
    let at = folded
        .find(wanted)
        .map_or(0, |at| folded[..at].chars().count());
    let start = at.saturating_sub(BEFORE);
    let mut text: String = line.nfc().skip(start).take(EXCERPT).collect();
    if start > 0 {
        text.insert(0, '…');
    }
    if line.nfc().count() > start + EXCERPT {
        text.push('…');
    }
    text
}

pub struct Conversations {
    folder: PathBuf,
}

impl Conversations {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn all(&self) -> impl Iterator<Item = Conversation> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let ids = entries.filter_map(|entry| Some(entry.path().file_stem()?.to_str()?.to_string()));
        ids.filter_map(|id| self.load(&id).ok())
    }

    /// Conversations with the words in their title or text, newest first. Accents may be left out.
    pub fn search(&self, wanted: &str) -> Vec<Hit> {
        let wanted = fold(wanted.trim());
        if wanted.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<_> = self
            .all()
            .filter_map(|conversation| Some((conversation.find(&wanted)?, conversation)))
            .collect();
        found.sort_by_key(|(_, conversation)| Reverse(conversation.changed));
        let hit = |(excerpt, Conversation { id, title, .. })| Hit { id, title, excerpt };
        found.into_iter().map(hit).collect()
    }

    /// Pinned ones first, then newest first.
    pub fn list(&self) -> Vec<Heading> {
        let mut headings: Vec<_> = self
            .all()
            .map(
                |Conversation {
                     id,
                     title,
                     changed,
                     pinned,
                     ..
                 }| Heading {
                    id,
                    title,
                    changed,
                    pinned,
                },
            )
            .collect();
        headings.sort_by_key(|heading| Reverse((heading.pinned, heading.changed)));
        headings
    }

    pub fn load(&self, id: &str) -> Result<Conversation> {
        let data = fs::read(self.file(id)?).map_err(|_| "Không tìm thấy cuộc trò chuyện.")?;
        serde_json::from_slice(&data).map_err(|_| "Cuộc trò chuyện này bị hỏng.".into())
    }

    /// Something was said just now.
    pub fn save(&self, conversation: &mut Conversation) -> Result<()> {
        conversation.changed = UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn user(text: &str) -> Entry {
        Entry::User {
            text: text.into(),
            files: vec![],
            quote: None,
            skill: None,
        }
    }

    fn agent(text: &str) -> Entry {
        Entry::Agent { text: text.into() }
    }

    #[test]
    fn conversations_are_found_without_accents_and_pinned_ones_come_first() {
        let folder = tempfile::tempdir().unwrap();
        let conversations = Conversations::new(folder.path().into());
        let mut first = Conversation {
            title: "Viết SRS".into(),
            entries: vec![
                user("Viết SRS"),
                agent("Xong.\nBệnh nhân được ĐỔI lịch khám."),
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
    fn excerpts_show_the_words() {
        let line = format!("{} Đăng nhập {}", "ă".repeat(200), "b".repeat(200));
        let text = excerpt(&line, "dang nhap");
        assert!(text.starts_with('…') && text.contains("Đăng nhập") && text.ends_with('…'));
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
}
