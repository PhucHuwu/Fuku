//! Going back to an earlier message, together with the documents that were written since, and changing one's mind
//! about that.

use serde::Serialize;

use crate::{Conversation, Entry, Project, Result, Undone};

/// What going back does to a document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub name: String,
    /// The version that comes back. Nothing when the document did not exist yet, so that it goes to the trash.
    pub version: Option<u32>,
}

impl Project {
    /// Documents that change when the user goes back to the moment before a message.
    pub fn changes_since(&self, conversation: &Conversation, index: usize) -> Vec<Change> {
        let Some(Entry::User {
            versions: Some(versions),
            ..
        }) = conversation.entries.get(index)
        else {
            return Vec::new();
        };
        let newest = self.documents.newest();
        let written = conversation.written(index).into_iter();
        let changed = written.filter_map(|name| {
            let version = versions.get(name).copied();
            // It may have been renamed or deleted since.
            let latest = *newest.get(name)?;
            (version != Some(latest)).then(|| Change {
                name: name.into(),
                version,
            })
        });
        changed.collect()
    }

    /// Takes a message of the user and everything after it back.
    pub fn revert(
        &self,
        conversation: &mut Conversation,
        index: usize,
        documents: bool,
    ) -> Result<()> {
        if !matches!(conversation.entries.get(index), Some(Entry::User { .. })) {
            return Err("Không tìm thấy tin nhắn này.".into());
        }
        let changes = if documents {
            self.changes_since(conversation, index)
        } else {
            Vec::new()
        };
        let mut reverted = conversation.reverted.take().unwrap_or_default();
        let newest = self.documents.newest();
        for Change { name, version } in changes {
            let trash = match version {
                Some(version) => {
                    self.documents.restore(&name, version, &self.files)?;
                    None
                }
                None => Some(self.delete_document(&name)?),
            };
            // Going back twice still ends where the user was at first.
            let known = reverted.documents.iter_mut().find(|one| one.name == name);
            match known {
                Some(known) => known.trash = trash.or(known.trash.take()),
                None => reverted.documents.push(Undone {
                    version: newest.get(&name).copied().unwrap_or(1),
                    name,
                    trash,
                }),
            }
        }
        reverted
            .entries
            .splice(..0, conversation.entries.split_off(index));
        reverted.context = reverted.context.or(conversation.context.take());
        conversation.reverted = Some(reverted);
        Ok(())
    }

    /// Brings back what was taken back.
    pub fn unrevert(&self, conversation: &mut Conversation) -> Result<()> {
        let reverted = conversation
            .reverted
            .clone()
            .ok_or("Không còn gì để khôi phục.")?;
        for Undone {
            name,
            version,
            trash,
        } in reverted.documents
        {
            if let Some(id) = trash {
                self.bring_back(&id)?;
            }
            // The user may have renamed or deleted it in the meantime.
            if let Ok(document) = self.documents.load(&name, None)
                && document.latest != version
            {
                self.documents.restore(&name, version, &self.files)?;
            }
        }
        conversation.entries.extend(reverted.entries);
        conversation.context = reverted.context;
        conversation.reverted = None;
        Ok(())
    }

    /// The conversation goes on without what was taken back. The whole of it stays in the trash for a while.
    pub fn let_go(&self, conversation: &mut Conversation) -> Result<()> {
        let Some(reverted) = conversation.reverted.take() else {
            return Ok(());
        };
        let mut whole = Conversation {
            title: format!("{} (phần đã bỏ)", conversation.title),
            entries: [conversation.entries.clone(), reverted.entries].concat(),
            ..Conversation::default()
        };
        self.conversations.save(&mut whole)?;
        self.delete_conversation(&whole.id)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user asks, and the agent writes documents.
    fn turn(project: &Project, conversation: &mut Conversation, text: &str, wrote: &[&str]) {
        conversation.entries.push(Entry::User {
            text: text.into(),
            files: vec![],
            quote: None,
            skill: None,
            versions: Some(project.documents.newest()),
        });
        project.documents.next_turn();
        for name in wrote {
            let written = format!("# {name}\n{text}");
            project
                .documents
                .save(name, &written, &project.files)
                .unwrap();
            conversation.entries.push(Entry::Tool {
                action: "write".into(),
                target: (*name).into(),
                ok: true,
            });
        }
        conversation.entries.push(Entry::Agent {
            text: format!("Xong {text}"),
        });
    }

    fn text(project: &Project, name: &str) -> Option<String> {
        let text = project.documents.load(name, None).ok()?.text;
        Some(text.lines().last()?.into())
    }

    #[test]
    fn going_back_takes_documents_along_and_can_be_undone() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let mut conversation = Conversation {
            title: "SRS".into(),
            ..Conversation::default()
        };
        turn(&project, &mut conversation, "một", &["a.docx"]);
        turn(&project, &mut conversation, "hai", &["a.docx", "b.docx"]);
        turn(&project, &mut conversation, "ba", &["b.docx"]);
        let (used, size) = (9000, Some(200_000));
        conversation.context = Some(crate::Memory {
            context: fuku_engine::Context { used, size },
            parts: Vec::new(),
        });
        let whole = conversation.clone();

        let second = 3;
        let change = |name: &str, version| Change {
            name: name.into(),
            version,
        };
        let changes = project.changes_since(&conversation, second);
        assert_eq!(changes, [change("a.docx", Some(1)), change("b.docx", None)]);
        assert!(project.revert(&mut conversation, 1, true).is_err());

        // First back to the third message, then further to the second.
        let third = whole.entries.len() - 3;
        project.revert(&mut conversation, third, true).unwrap();
        assert_eq!(text(&project, "b.docx").unwrap(), "hai");
        project.revert(&mut conversation, second, true).unwrap();
        assert_eq!(conversation.entries, whole.entries[..second]);
        assert_eq!(text(&project, "a.docx").unwrap(), "một");
        assert_eq!(text(&project, "b.docx"), None);

        project.unrevert(&mut conversation).unwrap();
        assert_eq!(conversation, whole);
        assert_eq!(text(&project, "a.docx").unwrap(), "hai");
        assert_eq!(text(&project, "b.docx").unwrap(), "ba");
        assert!(project.unrevert(&mut conversation).is_err());
    }

    #[test]
    fn documents_can_stay_and_nothing_is_lost() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let mut conversation = Conversation::default();
        turn(&project, &mut conversation, "một", &["a.docx"]);
        project.revert(&mut conversation, 0, false).unwrap();
        assert_eq!(text(&project, "a.docx").unwrap(), "một");
        project.let_go(&mut conversation).unwrap();
        assert_eq!(
            (conversation.entries.len(), &conversation.reverted),
            (0, &None)
        );
        let kept = project.trash.list();
        let (_, id) = project.bring_back(&kept[0].id).unwrap();
        assert_eq!(project.conversations.load(&id).unwrap().entries.len(), 3);
    }
}
