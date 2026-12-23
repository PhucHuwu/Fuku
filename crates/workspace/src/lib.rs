//! A project folder the user chats about: its files, the documents written from them, and the conversations.

mod agent;
mod checks;
mod conversation;
mod documents;
mod excel;
mod files;
mod markdown;
mod reading;
mod skills;
mod word;

use std::{io, path::Path, sync::Arc};

pub use agent::{Chat, Message};
pub use conversation::{Conversation, Conversations, Entry, Event, Heading};
pub use documents::{Citation, Document, Documents};
pub use files::{Files, Found};
pub use reading::{Passage, Reading, ReadingError};
pub use skills::{Skill, Skills};

/// Folder inside the project where Fuku keeps its own files.
const OWN: &str = ".fuku";

/// Messages for the user or the agent, in Vietnamese.
pub type Result<T, E = String> = std::result::Result<T, E>;

pub struct Project {
    pub files: Files,
    pub documents: Documents,
    pub conversations: Conversations,
}

impl Project {
    pub fn open(folder: &Path) -> Result<Arc<Self>> {
        let files = Files::open(folder)?;
        let own = files.root().join(OWN);
        let prepare = || -> io::Result<()> {
            std::fs::create_dir_all(&own)?;
            // Conversations and drafts must not end up in the project's repository by accident.
            std::fs::write(own.join(".gitignore"), "*\n")
        };
        prepare().map_err(|error| format!("Không ghi được vào thư mục này: {error}"))?;
        Ok(Arc::new(Self {
            documents: Documents::new(own.join("documents")),
            conversations: Conversations::new(own.join("conversations")),
            files,
        }))
    }
}
