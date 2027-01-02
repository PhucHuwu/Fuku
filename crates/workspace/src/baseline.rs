//! A baseline keeps all documents of a project as they were on one day, for example when the customer agreed to them.
//! Later the user sees what has changed since, by the ids of the requirements.

use std::{
    cmp::Reverse,
    collections::BTreeMap,
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::{
    Document, Project, Result,
    conversation::now,
    documents::Documents,
    excel::{self, Sheet},
    front::{FRONT, TEMPLATES},
    latex::Printer,
    markdown::without_sources,
    trace::{Altered, Told, differences},
};

/// Folders of Fuku in the project.
const BASELINES: &str = "baselines";
const DOCUMENTS: &str = "documents";
const ABOUT: &str = "about.json";
const LONGEST_NAME: usize = 80;
const LONGEST_NOTE: usize = 1000;
/// Letters that the agent reads about one changed part.
const TOLD: usize = 600;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline {
    pub id: String,
    pub name: String,
    pub note: String,
    /// Seconds since 1970.
    pub made: u64,
    pub documents: Vec<Kept>,
}

/// A document in a baseline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub name: String,
    pub version: u32,
    /// What the document is called now, as the user can have renamed it.
    pub now: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fate {
    Same,
    Changed,
    New,
    Gone,
}

/// What became of a document since a baseline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Shift {
    /// The name that it has now.
    pub name: String,
    /// The name that it had, when that was another one.
    pub was: Option<String>,
    pub fate: Fate,
    /// Nothing for a new document.
    pub before: Option<u32>,
    /// Nothing for one that is gone.
    pub now: Option<u32>,
    pub altered: Vec<Altered>,
}

/// Where one side of a comparison comes from: the project or a baseline.
struct Side {
    project: Arc<Project>,
    /// Names that belong together, with the names in this place.
    names: BTreeMap<String, String>,
}

impl Side {
    fn read(&self, key: &str) -> Option<Document> {
        let name = self.names.get(key)?;
        self.project.documents.load(name, None).ok()
    }
}

impl Baseline {
    fn names(&self) -> BTreeMap<String, String> {
        let names = self.documents.iter();
        names
            .map(|kept| (kept.now.clone(), kept.name.clone()))
            .collect()
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// What the user types, in one line for a name.
fn checked(text: &str, most: usize, what: &str) -> Result<String> {
    let text = text.trim();
    if text.chars().count() > most {
        return Err(format!("{what} dài quá {most} chữ."));
    }
    Ok(text.into())
}

impl Project {
    fn own(&self) -> PathBuf {
        self.files.root().join(crate::OWN)
    }

    /// Newest first.
    pub fn baselines(&self) -> Vec<Baseline> {
        let entries = fs::read_dir(self.own().join(BASELINES));
        let entries = entries.into_iter().flatten().flatten();
        let mut found: Vec<Baseline> = entries
            .filter_map(|entry| {
                let about = fs::read(entry.path().join(ABOUT)).ok()?;
                let one: Baseline = serde_json::from_slice(&about).ok()?;
                (entry.file_name().to_str() == Some(&one.id)).then_some(one)
            })
            .collect();
        found.sort_by_key(|one| Reverse(one.made));
        found
    }

    fn baseline(&self, id: &str) -> Result<Baseline> {
        let found = self.baselines().into_iter().find(|one| one.id == id);
        found.ok_or_else(|| "Không còn baseline này.".into())
    }

    fn write_baseline(&self, baseline: &Baseline) -> Result<()> {
        let data = serde_json::to_vec_pretty(baseline).map_err(|error| error.to_string())?;
        let file = self.own().join(BASELINES).join(&baseline.id).join(ABOUT);
        fs::write(file, data).map_err(|error| format!("Không lưu được baseline: {error}"))
    }

    /// Keeps all documents as they are now, with their history and their covers.
    pub fn make_baseline(&self, name: &str, note: &str) -> Result<Baseline> {
        let name = checked(name, LONGEST_NAME, "Tên baseline")?;
        let note = checked(note, LONGEST_NOTE, "Ghi chú")?;
        if name.is_empty() {
            return Err("Hãy đặt tên cho baseline.".into());
        }
        if self.baselines().iter().any(|one| one.name == name) {
            return Err(format!("Đã có baseline tên \"{name}\"."));
        }
        let newest = self.documents.newest();
        if newest.is_empty() {
            return Err("Dự án chưa có tài liệu nào.".into());
        }
        let documents = newest.into_iter().map(|(name, version)| Kept {
            now: name.clone(),
            name,
            version,
        });
        let baseline = Baseline {
            id: format!("{:016x}", rand::random::<u64>()),
            name,
            note,
            made: now(),
            documents: documents.collect(),
        };
        let own = self.own();
        let folder = own.join(BASELINES).join(&baseline.id);
        let keep = || -> io::Result<()> {
            for kept in &baseline.documents {
                let from = own.join(DOCUMENTS).join(&kept.name);
                copy(&from, &folder.join(DOCUMENTS).join(&kept.name))?;
            }
            if own.join(TEMPLATES).is_dir() {
                copy(&own.join(TEMPLATES), &folder.join(TEMPLATES))?;
            }
            if own.join(FRONT).is_file() {
                fs::copy(own.join(FRONT), folder.join(FRONT))?;
            }
            Ok(())
        };
        // It counts only once this is written.
        let made = keep()
            .map_err(|error| format!("Không lưu được baseline: {error}"))
            .and_then(|()| self.write_baseline(&baseline));
        if let Err(error) = made {
            let _ = fs::remove_dir_all(folder);
            return Err(error);
        }
        Ok(baseline)
    }

    pub fn change_baseline(&self, id: &str, name: &str, note: &str) -> Result<()> {
        let mut baseline = self.baseline(id)?;
        let name = checked(name, LONGEST_NAME, "Tên baseline")?;
        if name.is_empty() {
            return Err("Hãy đặt tên cho baseline.".into());
        }
        let mut others = self.baselines().into_iter().filter(|one| one.id != id);
        if others.any(|one| one.name == name) {
            return Err(format!("Đã có baseline tên \"{name}\"."));
        }
        baseline.name = name;
        baseline.note = checked(note, LONGEST_NOTE, "Ghi chú")?;
        self.write_baseline(&baseline)
    }

    /// For good. The documents of the project stay.
    pub fn delete_baseline(&self, id: &str) -> Result<()> {
        let folder = self.own().join(BASELINES).join(self.baseline(id)?.id);
        fs::remove_dir_all(folder).map_err(|error| format!("Không xóa được: {error}"))
    }

    /// Baselines go on to know a document by its new name.
    pub(crate) fn follow_name(&self, name: &str, new: &str) -> Result<()> {
        for mut baseline in self.baselines() {
            let mut documents = baseline.documents.iter_mut();
            if let Some(kept) = documents.find(|kept| kept.now == name) {
                kept.now = new.into();
                self.write_baseline(&baseline)?;
            }
        }
        Ok(())
    }

    /// The project as it was, to read and export its documents.
    pub fn open_baseline(&self, id: &str) -> Result<Arc<Self>> {
        let own = self.own().join(BASELINES).join(self.baseline(id)?.id);
        let latex = self.documents.printer().latex();
        let documents = Documents::new(
            own.join(DOCUMENTS),
            Printer::new(latex, self.own().join("cache")),
        );
        documents.set_look(self.documents.look());
        Ok(Arc::new(Self {
            files: self.files.again().into(),
            documents,
            conversations: crate::Conversations::new(own.join("conversations")).into(),
            trash: crate::Trash::open(own.join("trash")).into(),
            seen: crate::trace::Seen::default().into(),
            runs: crate::Runs::new(&own).into(),
            fronts: self.fronts.at(own).into(),
        }))
    }

    /// What has changed from a baseline to another one, or to now.
    pub fn compare_baseline(self: &Arc<Self>, id: &str, to: Option<&str>) -> Result<Vec<Shift>> {
        let side = |id: &str| -> Result<Side> {
            Ok(Side {
                project: self.open_baseline(id)?,
                names: self.baseline(id)?.names(),
            })
        };
        let before = side(id)?;
        let after = match to {
            Some(id) => side(id)?,
            None => Side {
                project: Arc::clone(self),
                names: { self.documents.list().into_iter() }
                    .map(|name| (name.clone(), name))
                    .collect(),
            },
        };
        let mut keys: Vec<&String> = before.names.keys().chain(after.names.keys()).collect();
        keys.sort();
        keys.dedup();
        let shift = |key: &String| {
            let (old, new) = (before.read(key), after.read(key));
            let mut altered = Vec::new();
            let fate = match (&old, &new) {
                (None, None) => return None,
                (None, _) => Fate::New,
                (_, None) => Fate::Gone,
                (Some(old), Some(new))
                    if without_sources(&old.text) == without_sources(&new.text) =>
                {
                    Fate::Same
                }
                (Some(old), Some(new)) => {
                    altered = self.altered_between(old.clone(), new.clone());
                    Fate::Changed
                }
            };
            let was = old.as_ref().filter(|old| old.name != *key);
            Some(Shift {
                name: key.clone(),
                was: was.map(|old| old.name.clone()),
                fate,
                before: old.map(|old| old.version),
                now: new.map(|new| new.version),
                altered,
            })
        };
        Ok(keys.into_iter().filter_map(shift).collect())
    }

    /// The list of changes as an Excel file, for those who have to agree to them.
    pub fn export_changes(self: &Arc<Self>, id: &str, to: Option<&str>) -> Result<Vec<u8>> {
        let shifts = self.compare_baseline(id, to)?;
        let before = self.baseline(id)?.name;
        let after = match to {
            Some(id) => self.baseline(id)?.name,
            None => "Hiện tại".into(),
        };
        excel::write_sheets(&sheets(&shifts, &before, &after), &self.files)
    }

    /// Baselines and what has changed since one of them, for the agent.
    pub(crate) fn describe_changes(self: &Arc<Self>, name: Option<&str>) -> Result<String> {
        let all = self.baselines();
        let Some(newest) = all.first() else {
            return Ok("The project has no baseline yet. The user creates one on the page \"Tài liệu\", section \"Baseline\" (\"Documents\", \"Baselines\" in the English interface).".into());
        };
        let list = || {
            let names = all.iter().map(|one| format!("\"{}\"", one.name));
            names.collect::<Vec<_>>().join(", ")
        };
        let chosen = match name.map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => { all.iter().find(|one| one.name == name) }
                .ok_or_else(|| format!("Không có baseline \"{name}\". Đang có: {}.", list()))?,
            None => newest,
        };
        let mut report = format!(
            "Các baseline, mới nhất trước: {}.\nThay đổi từ baseline \"{}\" tới hiện tại:\n",
            list(),
            chosen.name
        );
        for shift in self.compare_baseline(&chosen.id, None)? {
            let _ = writeln!(report, "\n{}: {}", shift.name, shift.told());
            for part in &shift.altered {
                let (before, now) = part.lines();
                let title = format!("{} {}", part.id, part.name);
                let _ = writeln!(report, "- {}: {}", part.kind(), title.trim());
                for (word, text) in [("trước", before), ("nay", now)] {
                    if !text.is_empty() {
                        let _ = writeln!(report, "  {word}: {}", shortened(&text));
                    }
                }
            }
        }
        Ok(report)
    }
}

fn shortened(text: &str) -> String {
    let text = text.replace('\n', " / ");
    match text.char_indices().nth(TOLD) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

impl Shift {
    fn told(&self) -> String {
        let version = |version: Option<u32>| version.map(|version| format!("bản {version}"));
        let (before, now) = (version(self.before), version(self.now));
        let was = self.was.as_ref();
        let was = was.map_or_else(String::new, |was| format!(", trước tên là {was}"));
        match self.fate {
            Fate::Same => format!("không đổi{was}"),
            Fate::New => "tài liệu mới".into(),
            Fate::Gone => "không còn".into(),
            Fate::Changed => format!(
                "đã đổi, {} → {}{was}",
                before.unwrap_or_default(),
                now.unwrap_or_default()
            ),
        }
    }
}

impl Altered {
    fn kind(&self) -> &'static str {
        match (&self.before, &self.now) {
            (None, _) => "Thêm",
            (_, None) => "Bỏ",
            _ => "Sửa",
        }
    }

    /// The lines that are different, or everything when it is new or gone.
    fn lines(&self) -> (String, String) {
        let text = |told: &Option<Told>| told.as_ref().map(Told::lines).unwrap_or_default();
        let (before, now) = (text(&self.before), text(&self.now));
        if self.before.is_none() || self.now.is_none() {
            return (before, now);
        }
        let (before, now) = differences(&before, &now);
        (before.join("\n"), now.join("\n"))
    }
}

fn sheets(shifts: &[Shift], before: &str, after: &str) -> Vec<Sheet> {
    let row =
        |cells: &[&str]| -> Vec<String> { cells.iter().map(|cell| cell.to_string()).collect() };
    let version = |version: Option<u32>| version.map_or_else(String::new, |one| one.to_string());
    let mut documents = vec![row(&[
        "Tài liệu",
        &format!("Bản ở {before}"),
        &format!("Bản ở {after}"),
        "Thay đổi",
        "Thêm",
        "Sửa",
        "Bỏ",
    ])];
    let mut changes = vec![row(&[
        "STT",
        "Tài liệu",
        "Mã",
        "Mục",
        "Thay đổi",
        "Trước",
        "Nay",
    ])];
    for shift in shifts {
        let count = |kind: &str| {
            let parts = shift.altered.iter().filter(|part| part.kind() == kind);
            parts.count().to_string()
        };
        documents.push(row(&[
            &shift.name,
            &version(shift.before),
            &version(shift.now),
            match shift.fate {
                Fate::Same => "Không đổi",
                Fate::Changed => "Đã đổi",
                Fate::New => "Tài liệu mới",
                Fate::Gone => "Không còn",
            },
            &count("Thêm"),
            &count("Sửa"),
            &count("Bỏ"),
        ]));
        for part in &shift.altered {
            let (before, now) = part.lines();
            changes.push(row(&[
                &changes.len().to_string(),
                &shift.name,
                &part.id,
                &part.name,
                part.kind(),
                &before,
                &now,
            ]));
        }
    }
    let sheets = [("Tài liệu", documents), ("Thay đổi", changes)];
    let sheets = sheets.into_iter().filter(|(_, rows)| rows.len() > 1);
    sheets
        .map(|(name, rows)| Sheet {
            name: name.into(),
            rows,
            ..Sheet::default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRS: &str = "# SRS\n\n## Yêu cầu\n\n| Mã | Nội dung |\n|---|---|\n| FR01 | Đăng ký bằng số điện thoại |\n| FR02 | Hủy lịch trước 2 giờ |\n";

    fn project() -> (tempfile::TempDir, Arc<Project>) {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        save(&project, "SRS.docx", SRS);
        save(
            &project,
            "Test.xlsx",
            "# Test\n\n| Mã | Tên |\n|---|---|\n| TC01 | Đăng ký |\n",
        );
        (folder, project)
    }

    fn save(project: &Project, name: &str, text: &str) {
        project.documents.next_turn();
        project.documents.save(name, text, &project.files).unwrap();
    }

    fn text_of(name: &str, data: &[u8]) -> String {
        let passages = crate::reading::read(name, data).unwrap().passages;
        let lines = passages.into_iter().map(|passage| passage.text);
        lines.collect::<Vec<_>>().join("\n")
    }

    fn told(shifts: &[Shift]) -> Vec<String> {
        let one = |shift: &Shift| format!("{}: {}", shift.name, shift.told());
        shifts.iter().map(one).collect()
    }

    #[test]
    fn what_changed_since_a_baseline_is_listed_by_id() {
        let (_folder, project) = project();
        let first = project
            .make_baseline(" Chốt lần 1 ", "Khách đã ký")
            .unwrap();
        assert_eq!(first.name, "Chốt lần 1");
        assert_eq!(
            told(&project.compare_baseline(&first.id, None).unwrap()),
            ["SRS.docx: không đổi", "Test.xlsx: không đổi"]
        );

        let changed = SRS.replace("2 giờ", "4 giờ") + "| FR03 | Nhắc lịch |\n";
        save(&project, "SRS.docx", &changed);
        save(&project, "Mới.docx", "# Mới\n\nNội dung.\n");
        project.rename_document("SRS.docx", "Đặc tả.docx").unwrap();
        project.delete_document("Test.xlsx").unwrap();
        let shifts = project.compare_baseline(&first.id, None).unwrap();
        assert_eq!(
            told(&shifts),
            [
                "Mới.docx: tài liệu mới",
                "Test.xlsx: không còn",
                "Đặc tả.docx: đã đổi, bản 1 → bản 2, trước tên là SRS.docx",
            ]
        );
        let parts: Vec<_> = { shifts[2].altered.iter() }
            .map(|part| (part.kind(), &*part.id))
            .collect();
        assert_eq!(parts, [("Sửa", "FR02"), ("Thêm", "FR03")]);

        // The second baseline is compared with the first one, whatever happens later.
        let second = project.make_baseline("Chốt lần 2", "").unwrap();
        project.delete_document("Đặc tả.docx").unwrap();
        let between = project.compare_baseline(&first.id, Some(&second.id));
        assert_eq!(between.unwrap(), shifts);
        let names = project.baselines().into_iter().map(|one| one.name);
        assert_eq!(names.count(), 2);
    }

    #[test]
    fn a_baseline_is_exported_as_it_was() {
        let (_folder, project) = project();
        let made = project.make_baseline("Chốt", "").unwrap();
        save(&project, "SRS.docx", &SRS.replace("2 giờ", "4 giờ"));
        project.delete_document("Test.xlsx").unwrap();
        let old = project.open_baseline(&made.id).unwrap();
        let (data, problems) = old.export_all(false).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let mut zip = zip::ZipArchive::new(io::Cursor::new(data)).unwrap();
        let mut names: Vec<_> = { zip.file_names() }
            .map(|name| name.unwrap().to_string())
            .collect();
        names.sort();
        assert_eq!(names, ["SRS.docx", "Test.xlsx"]);
        let mut srs = Vec::new();
        io::Read::read_to_end(&mut zip.by_name("SRS.docx").unwrap(), &mut srs).unwrap();
        assert!(text_of("a.docx", &srs).contains("Hủy lịch trước 2 giờ"));

        let changes = project.export_changes(&made.id, None).unwrap();
        let text = text_of("a.xlsx", &changes);
        assert!(text.contains("Hủy lịch trước 4 giờ"), "{text}");
        assert!(
            project
                .describe_changes(None)
                .unwrap()
                .contains("- Sửa: FR02")
        );
    }

    #[test]
    fn baselines_need_a_name_of_their_own() {
        let (_folder, project) = project();
        assert!(project.make_baseline("  ", "").is_err());
        let first = project.make_baseline("Một", "").unwrap();
        assert!(project.make_baseline("Một", "").is_err());
        let second = project.make_baseline("Hai", "").unwrap();
        assert!(project.change_baseline(&second.id, "Một", "").is_err());
        project
            .change_baseline(&second.id, "Ba", "Ghi chú")
            .unwrap();
        project.delete_baseline(&first.id).unwrap();
        assert!(project.delete_baseline("../documents").is_err());
        let left = project.baselines();
        assert_eq!((&*left[0].name, left.len()), ("Ba", 1));
        assert_eq!(project.documents.list().len(), 2);
    }
}
