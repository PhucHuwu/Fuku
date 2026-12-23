//! A project folder the user chats about: its files, the documents written from them, and the conversations.

mod agent;
mod checks;
mod conversation;
mod documents;
mod excel;
mod files;
mod latex;
mod markdown;
mod reading;
mod skills;
mod word;

use std::{io, path::Path, sync::Arc};

pub use agent::{Chat, Message};
pub use conversation::{Conversation, Conversations, Entry, Event, Heading, Hit};
pub use documents::{Citation, Document, Documents, Preview};
pub use files::{Files, Found};
pub use fuku_diagram::UseCases;
pub use fuku_latex::{Latex, Problem};
pub use reading::{Passage, Reading, ReadingError};
pub use skills::{Skill, Skills};

use latex::Printer;

/// Folder inside the project where Fuku keeps its own files.
const OWN: &str = ".fuku";
const INSTRUCTIONS: &str = "instructions.md";
/// The agent reads them with every conversation.
const LONGEST_INSTRUCTIONS: usize = 10_000;

/// Messages for the user or the agent, in Vietnamese.
pub type Result<T, E = String> = std::result::Result<T, E>;

pub struct Project {
    pub files: Files,
    pub documents: Documents,
    pub conversations: Conversations,
}

impl Project {
    /// Without `latex`, documents in LaTeX can be written but not turned into PDF files.
    pub fn open(folder: &Path, latex: Option<Arc<Latex>>) -> Result<Arc<Self>> {
        let files = Files::open(folder)?;
        let own = files.root().join(OWN);
        let prepare = || -> io::Result<()> {
            std::fs::create_dir_all(&own)?;
            // Conversations and drafts must not end up in the project's repository by accident.
            std::fs::write(own.join(".gitignore"), "*\n")
        };
        prepare().map_err(|error| format!("Không ghi được vào thư mục này: {error}"))?;
        Ok(Arc::new(Self {
            documents: Documents::new(
                own.join("documents"),
                Printer::new(latex, own.join("cache")),
            ),
            conversations: Conversations::new(own.join("conversations")),
            files,
        }))
    }

    /// What the user wants the agent to keep to in this project.
    pub fn instructions(&self) -> String {
        std::fs::read_to_string(self.files.root().join(OWN).join(INSTRUCTIONS)).unwrap_or_default()
    }

    pub fn save_instructions(&self, text: &str) -> Result<()> {
        if text.chars().count() > LONGEST_INSTRUCTIONS {
            return Err(format!(
                "Quy ước dài quá {LONGEST_INSTRUCTIONS} chữ. Hãy để phần dài trong một file của dự án."
            ));
        }
        std::fs::write(self.files.root().join(OWN).join(INSTRUCTIONS), text)
            .map_err(|error| format!("Không lưu được quy ước: {error}"))
    }
}
