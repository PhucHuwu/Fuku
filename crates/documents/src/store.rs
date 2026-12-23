//! Keeps projects on disk, one folder each.

use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::project::Project;

const FILE: &str = "project.json";

/// The message can be shown to the user as is.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Không tìm thấy tài liệu này.")]
    Missing,
    #[error("Không đọc được tài liệu đã lưu: {0}")]
    Broken(serde_json::Error),
    #[error("Không lưu được: {0}")]
    Disk(#[from] io::Error),
    #[error("{0}")]
    Refused(String),
}

/// For the list of documents.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub changed: u64,
    pub written: usize,
    pub total: usize,
}

pub struct Store {
    folder: PathBuf,
    /// The agent and the user may change a project at the same time.
    busy: Mutex<()>,
}

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            busy: Mutex::new(()),
        }
    }

    pub fn create(&self, project: Project) -> Result<Project, StoreError> {
        let id = format!("{:016x}", rand::random::<u64>());
        let project = Project { id, ..project };
        fs::create_dir_all(self.folder.join(&project.id))?;
        self.write(project)
    }

    pub fn load(&self, id: &str) -> Result<Project, StoreError> {
        let data = match fs::read(self.path(id)?.join(FILE)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(StoreError::Missing);
            }
            data => data?,
        };
        serde_json::from_slice(&data).map_err(StoreError::Broken)
    }

    /// Changes a project. Nothing is saved when `change` fails.
    pub fn update<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut Project) -> Result<T, String>,
    ) -> Result<T, StoreError> {
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let mut project = self.load(id)?;
        let result = change(&mut project).map_err(StoreError::Refused)?;
        self.write(project)?;
        Ok(result)
    }

    /// Projects that can be opened, the last changed first.
    pub fn list(&self, total: impl Fn(&Project) -> usize) -> Result<Vec<Summary>, StoreError> {
        let folders = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            folders => folders?,
        };
        let mut found = Vec::new();
        for folder in folders {
            if let Ok(project) = self.load(&folder?.file_name().to_string_lossy()) {
                found.push(Summary {
                    total: total(&project),
                    written: project.sections.len(),
                    id: project.id,
                    name: project.name,
                    changed: project.changed,
                });
            }
        }
        found.sort_by_key(|summary| std::cmp::Reverse(summary.changed));
        Ok(found)
    }

    pub fn delete(&self, id: &str) -> Result<(), StoreError> {
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.path(id)?;
        if !folder.join(FILE).is_file() {
            return Err(StoreError::Missing);
        }
        Ok(fs::remove_dir_all(folder)?)
    }

    /// Ids come from the user interface, so they must not lead out of the folder.
    fn path(&self, id: &str) -> Result<PathBuf, StoreError> {
        let valid = id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit());
        valid
            .then(|| self.folder.join(id))
            .ok_or(StoreError::Missing)
    }

    /// Replaces the file in one step, so that a crash cannot leave half of it.
    fn write(&self, mut project: Project) -> Result<Project, StoreError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        project.changed = now.map_or(0, |time| time.as_secs());
        let folder = self.path(&project.id)?;
        let mut file = NamedTempFile::new_in(&folder)?;
        file.write_all(&serde_json::to_vec(&project).map_err(StoreError::Broken)?)?;
        file.as_file().sync_all()?;
        file.persist(folder.join(FILE))
            .map_err(|error| error.error)?;
        Ok(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_saved_listed_and_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::new(folder.path().join("projects"));
        assert!(store.list(|_| 0).unwrap().is_empty());
        let project = store
            .create(Project {
                name: "Đặt lịch".into(),
                ..Project::default()
            })
            .unwrap();
        store
            .update(&project.id, |project| {
                project.name = "Đặt lịch khám".into();
                Ok(())
            })
            .unwrap();
        let refused = store.update(&project.id, |project| {
            project.name = "Không lưu".into();
            Err::<(), _>("không được".into())
        });
        assert_eq!(refused.unwrap_err().to_string(), "không được");
        let list = store.list(|_| 5).unwrap();
        assert_eq!(
            (list.len(), list[0].name.as_str(), list[0].total),
            (1, "Đặt lịch khám", 5)
        );
        assert!(matches!(
            store.load("../../etc/passwd"),
            Err(StoreError::Missing)
        ));
        store.delete(&project.id).unwrap();
        assert!(matches!(store.load(&project.id), Err(StoreError::Missing)));
    }
}
