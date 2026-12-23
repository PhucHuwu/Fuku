//! Documents the agent writes. They are kept as Markdown, one file for each version, and exported to Word or Excel.

use std::{
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use fuku_diagram::UseCases;
use regex::Regex;
use serde::Serialize;

use crate::{Files, Result, excel, files::unit, markdown::diagrams, word};

pub struct Documents {
    folder: PathBuf,
    /// Documents changed since the user's last message. More changes belong to the same version.
    changed: Mutex<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    /// Name of the file to export, such as `SRS.docx`.
    pub name: String,
    pub text: String,
    pub version: u32,
    /// The newest version.
    pub latest: u32,
}

/// `[[path:12]]` or `[[path:12-15]]` in the text of a document.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Citation {
    pub path: String,
    pub first: usize,
    pub last: usize,
}

pub(crate) static CITATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[([^\[\]\n]+?):(\d+)(?:\s*[-–]\s*(\d+))?\]\]").unwrap());

impl Citation {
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
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            changed: Mutex::default(),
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

    fn versions(&self, name: &str) -> Vec<u32> {
        let entries = fs::read_dir(self.folder.join(name))
            .into_iter()
            .flatten()
            .flatten();
        let number = |entry: fs::DirEntry| entry.path().file_stem()?.to_str()?.parse().ok();
        let mut versions: Vec<u32> = entries.filter_map(number).collect();
        versions.sort_unstable();
        versions
    }

    /// The newest version, unless another one is asked for.
    pub fn load(&self, name: &str, version: Option<u32>) -> Result<Document> {
        check_name(name)?;
        let latest = self.versions(name).last().copied();
        let missing = || format!("Không có tài liệu \"{name}\".");
        let latest = latest.ok_or_else(missing)?;
        let version = version.unwrap_or(latest);
        let text = fs::read_to_string(self.file(name, version)).map_err(|_| missing())?;
        Ok(Document {
            name: name.into(),
            text,
            version,
            latest,
        })
    }

    fn file(&self, name: &str, version: u32) -> PathBuf {
        self.folder.join(name).join(format!("{version:04}.md"))
    }

    /// The user has sent a message. What the agent changes from here on is a new version.
    pub fn next_turn(&self) {
        self.lock().clear();
    }

    /// Saves the whole text. Returns what the agent should correct, if anything.
    pub fn save(&self, name: &str, text: &str, files: &Files) -> Result<Vec<String>> {
        check_name(name)?;
        if text.trim().is_empty() {
            return Err("Tài liệu không có nội dung.".into());
        }
        let mut changed = self.lock();
        let latest = self.versions(name).last().copied().unwrap_or(0);
        let same_turn = changed.iter().any(|known| known == name);
        let version = if same_turn { latest } else { latest + 1 };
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
        if !same_turn {
            changed.push(name.into());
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
        for diagram in diagrams(text) {
            if let Err(problem) = UseCases::parse(&diagram) {
                problems.push(format!("Sơ đồ use case chưa vẽ được. {problem}"));
            }
        }
        Ok(problems)
    }

    /// Replaces a part that occurs exactly once.
    pub fn edit(&self, name: &str, old: &str, new: &str, files: &Files) -> Result<Vec<String>> {
        let text = self.load(name, None)?.text;
        match text.matches(old).count() {
            _ if old.is_empty() => Err("Hãy cho biết đoạn cần thay.".into()),
            0 => Err(
                "Không tìm thấy đoạn cần thay. Hãy đọc lại tài liệu và chép đúng từng chữ.".into(),
            ),
            1 => self.save(name, &text.replacen(old, new, 1), files),
            count => Err(format!(
                "Đoạn này xuất hiện {count} lần. Hãy chép dài hơn để chỉ còn một chỗ."
            )),
        }
    }

    /// Brings an old version back, as a new version.
    pub fn restore(&self, name: &str, version: u32, files: &Files) -> Result<()> {
        let text = self.load(name, Some(version))?.text;
        self.next_turn();
        self.save(name, &text, files)?;
        self.next_turn();
        Ok(())
    }

    /// The user has changed the text, starting from `version`.
    pub fn rewrite(&self, name: &str, version: u32, text: &str, files: &Files) -> Result<()> {
        if self.load(name, None)?.version != version {
            return Err(
                "Tài liệu đã có bản mới hơn. Hãy chép phần bạn vừa sửa, đóng khung sửa rồi mở lại."
                    .into(),
            );
        }
        self.next_turn();
        self.save(name, text, files)?;
        self.next_turn();
        Ok(())
    }

    /// Keeps all versions.
    pub fn rename(&self, name: &str, new: &str) -> Result<()> {
        check_name(name)?;
        check_name(new)?;
        if name.ends_with(".docx") != new.ends_with(".docx") {
            return Err("Không đổi được giữa Word và Excel.".into());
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
        let text = self.load(name, None)?.text;
        let (stem, end) = name.rsplit_once('.').expect("the name has been checked");
        let names = (1..).map(|number| match number {
            1 => format!("{stem} (bản sao).{end}"),
            _ => format!("{stem} (bản sao {number}).{end}"),
        });
        let copy = names
            .into_iter()
            .find(|copy| !self.folder.join(copy).exists())
            .expect("there is always another number");
        self.save(&copy, &text, files)?;
        self.next_turn();
        Ok(copy)
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        check_name(name)?;
        fs::remove_dir_all(self.folder.join(name))
            .map_err(|error| format!("Không xóa được: {error}"))
    }

    /// The finished Word or Excel file.
    pub fn export(&self, name: &str, version: Option<u32>, files: &Files) -> Result<Vec<u8>> {
        let document = self.load(name, version)?;
        if name.ends_with(".xlsx") {
            excel::write(&document.text, files)
        } else {
            word::write(&document.text, files)
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        self.changed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The name becomes a folder and later a file, so it must be safe on Windows.
fn check_name(name: &str) -> Result<()> {
    let stem = name
        .strip_suffix(".docx")
        .or_else(|| name.strip_suffix(".xlsx"));
    let stem = stem.ok_or("Tên tài liệu phải kết thúc bằng .docx hoặc .xlsx.")?;
    let bad = |char: char| char.is_control() || "\\/:*?\"<>|".contains(char);
    if stem.trim().is_empty()
        || stem.starts_with('.')
        || name.contains(bad)
        || name.chars().count() > 120
    {
        return Err("Tên tài liệu không hợp lệ. Không dùng các ký tự \\ / : * ? \" < > |".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_follow_the_conversation() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "một\nhai\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = Documents::new(folder.path().join(".fuku/documents"));
        let name = "SRS.docx";
        let save = |text: &str| documents.save(name, text, &files).unwrap();
        assert!(save("# SRS\n\nĐặt lịch [[a.txt:2]]\n").is_empty());
        // Still the same answer of the agent.
        assert_eq!(
            documents.edit(name, "Đặt lịch", "Hủy lịch", &files),
            Ok(vec![])
        );
        assert_eq!(documents.load(name, None).unwrap().version, 1);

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
    fn the_user_changes_documents_too() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = Documents::new(folder.path().join("d"));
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
    fn unsafe_names_and_unclear_edits_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = Documents::new(folder.path().join("d"));
        for name in ["SRS", "../x.docx", ".docx", "a/b.docx", "a:b.xlsx"] {
            assert!(documents.save(name, "x", &files).is_err(), "{name}");
        }
        documents.save("a.docx", "một một", &files).unwrap();
        for old in ["một", "ba", ""] {
            assert!(documents.edit("a.docx", old, "hai", &files).is_err());
        }
    }
}
