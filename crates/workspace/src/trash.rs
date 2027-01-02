//! Deleted documents, conversations and test runs. They can be brought back for some weeks.

use std::{cmp::Reverse, fs, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Result, conversation::now};

const DAYS: u64 = 30;
const ABOUT: &str = "about.json";
const CONTENT: &str = "content";

pub struct Trash {
    folder: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Document,
    Conversation,
    Run,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deleted {
    pub id: String,
    pub kind: Kind,
    /// Of the document or the conversation.
    pub name: String,
    /// Seconds since 1970.
    pub deleted: u64,
}

impl Trash {
    /// Throws away what has been here for too long.
    pub(crate) fn open(folder: PathBuf) -> Self {
        let trash = Self { folder };
        for deleted in trash.list() {
            if deleted.deleted + DAYS * 24 * 60 * 60 < now() {
                let _ = trash.delete(&deleted.id);
            }
        }
        trash
    }

    /// Moves a file or a folder here. Returns the id to bring it back with.
    pub(crate) fn put(&self, kind: Kind, name: &str, from: PathBuf) -> Result<String> {
        let deleted = Deleted {
            id: format!("{:016x}", rand::random::<u64>()),
            kind,
            name: name.into(),
            deleted: now(),
        };
        let folder = self.folder.join(&deleted.id);
        let about = serde_json::to_vec(&deleted).map_err(|error| error.to_string())?;
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(ABOUT), about))
            .and_then(|()| fs::rename(from, folder.join(CONTENT)))
            .map_err(|error| {
                let _ = fs::remove_dir_all(&folder);
                format!("Không xóa được: {error}")
            })?;
        Ok(deleted.id)
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Deleted> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut found: Vec<Deleted> = entries
            .filter_map(|entry| {
                let about = fs::read(entry.path().join(ABOUT)).ok()?;
                let deleted: Deleted = serde_json::from_slice(&about).ok()?;
                (entry.file_name().to_str() == Some(&deleted.id)).then_some(deleted)
            })
            .collect();
        found.sort_by_key(|deleted| Reverse(deleted.deleted));
        found
    }

    pub(crate) fn find(&self, id: &str) -> Result<Deleted> {
        let found = self.list().into_iter().find(|deleted| deleted.id == id);
        found.ok_or_else(|| "Không còn mục này trong thùng rác.".into())
    }

    pub(crate) fn bring_back(&self, id: &str, to: PathBuf) -> Result<()> {
        let folder = self.folder.join(self.find(id)?.id);
        let parent = to.parent().expect("everything lies in a folder");
        fs::create_dir_all(parent)
            .and_then(|()| fs::rename(folder.join(CONTENT), &to))
            .map_err(|error| format!("Không khôi phục được: {error}"))?;
        let _ = fs::remove_dir_all(folder);
        Ok(())
    }

    /// For good.
    pub fn delete(&self, id: &str) -> Result<()> {
        fs::remove_dir_all(self.folder.join(self.find(id)?.id))
            .map_err(|error| format!("Không xóa được: {error}"))
    }

    pub fn empty(&self) -> Result<()> {
        self.list()
            .iter()
            .try_for_each(|deleted| self.delete(&deleted.id))
    }
}
