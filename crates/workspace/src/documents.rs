//! Documents the agent writes. They are kept as Markdown or LaTeX, one file for each version, and exported to Word,
//! Excel or PDF.

use std::{
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use fuku_diagram::UseCases;
use regex::Regex;
use serde::Serialize;

use crate::{
    Files, Problem, Result, excel,
    files::unit,
    latex::{self, Printer},
    markdown, word,
};

pub struct Documents {
    folder: PathBuf,
    /// Documents changed since the user's last message. More changes belong to the same version.
    changed: Mutex<Vec<String>>,
    printer: Printer,
}

/// Kinds of documents by the end of their name.
const KINDS: [&str; 3] = [".docx", ".xlsx", PDF];
/// These are written in LaTeX.
const PDF: &str = ".pdf";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    /// Name of the file to export, such as `SRS.docx`.
    pub name: String,
    pub text: String,
    pub version: u32,
    /// The newest version.
    pub latest: u32,
}

impl Document {
    pub(crate) fn latex(&self) -> bool {
        self.name.ends_with(PDF)
    }

    pub(crate) fn diagrams(&self) -> Vec<String> {
        if self.latex() {
            latex::diagrams(&self.text)
        } else {
            markdown::diagrams(&self.text)
        }
    }
}

/// What a document in LaTeX looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub pdf: Vec<u8>,
    /// Paths of the cited files. The first one is number 1 in the document.
    pub sources: Vec<String>,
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
    pub(crate) fn new(folder: PathBuf, printer: Printer) -> Self {
        Self {
            folder,
            printer,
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
        let number = |entry: fs::DirEntry| {
            let path = entry.path();
            let fits = path.extension()? == language(name);
            fits.then(|| path.file_stem()?.to_str()?.parse().ok())?
        };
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
        self.folder
            .join(name)
            .join(format!("{version:04}.{}", language(name)))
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
        let latex = name.ends_with(PDF);
        let text = &if latex {
            latex::tidy(text)
        } else {
            text.into()
        };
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
        // Those of the others are drawn when the PDF is made.
        let diagrams = if latex {
            Vec::new()
        } else {
            markdown::diagrams(text)
        };
        for diagram in diagrams {
            if let Err(problem) = UseCases::parse(&diagram) {
                problems.push(format!("Sơ đồ use case chưa vẽ được. {problem}"));
            }
        }
        Ok(problems)
    }

    /// Replaces a part that occurs exactly once.
    pub fn edit(&self, name: &str, old: &str, new: &str, files: &Files) -> Result<Vec<String>> {
        let text = self.load(name, None)?.text;
        let tidy = |part: &str| {
            if name.ends_with(PDF) {
                latex::tidy(part)
            } else {
                part.into()
            }
        };
        let old = &tidy(old)[..];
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
        if KINDS
            .iter()
            .any(|end| name.ends_with(end) != new.ends_with(end))
        {
            return Err("Không đổi được loại tài liệu.".into());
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

    /// A document in LaTeX as the reader sees it. The first time takes a few seconds.
    pub fn preview(
        &self,
        name: &str,
        version: Option<u32>,
        files: &Files,
    ) -> Result<Preview, Vec<Problem>> {
        let failed = |text: String| vec![Problem::new(None, text)];
        let document = self.load(name, version).map_err(failed)?;
        let prepared = latex::read(&document.text, files)?;
        let pdf = self.printer.print(&prepared)?;
        Ok(Preview {
            pdf: pdf.data.clone(),
            sources: prepared.sources,
        })
    }

    /// What the agent should correct in a document that it has just saved, found by making the PDF.
    pub fn proofread(&self, name: &str, files: &Files) -> Vec<String> {
        if !name.ends_with(PDF) {
            return Vec::new();
        }
        let printed = self
            .load(name, None)
            .map_err(|text| vec![Problem::new(None, text)])
            .and_then(|document| latex::read(&document.text, files))
            .and_then(|prepared| self.printer.print(&prepared));
        let problems = match printed {
            Ok(pdf) => pdf.remarks.clone(),
            Err(problems) => problems,
        };
        problems.iter().map(ToString::to_string).collect()
    }

    /// Everything that another LaTeX program needs, as a zip file.
    pub fn export_latex(&self, name: &str, version: Option<u32>, files: &Files) -> Result<Vec<u8>> {
        let document = self.load(name, version)?;
        if !document.latex() {
            return Err("Tài liệu này không viết bằng LaTeX.".into());
        }
        latex::archive(&latex::read(&document.text, files).map_err(told)?)
    }

    /// The finished Word, Excel or PDF file.
    pub fn export(&self, name: &str, version: Option<u32>, files: &Files) -> Result<Vec<u8>> {
        if name.ends_with(PDF) {
            return self
                .preview(name, version, files)
                .map(|preview| preview.pdf)
                .map_err(told);
        }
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

/// End of the files that a document is kept in.
fn language(name: &str) -> &'static str {
    if name.ends_with(PDF) { "tex" } else { "md" }
}

fn told(problems: Vec<Problem>) -> String {
    let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    format!(
        "Tài liệu còn lỗi nên chưa dựng được PDF.\n{}",
        problems.join("\n")
    )
}

/// The name becomes a folder and later a file, so it must be safe on Windows.
fn check_name(name: &str) -> Result<()> {
    let stem = KINDS.iter().find_map(|end| name.strip_suffix(end));
    let stem = stem.ok_or("Tên tài liệu phải kết thúc bằng .docx, .xlsx hoặc .pdf.")?;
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

    fn open(folder: &tempfile::TempDir) -> Documents {
        let own = folder.path().join(".fuku");
        Documents::new(own.join("documents"), Printer::new(None, own.join("cache")))
    }

    #[test]
    fn versions_follow_the_conversation() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "một\nhai\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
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
        let documents = open(&folder);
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
    fn latex_documents_are_kept_like_the_others() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a_b.txt"), "một\n").unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        let name = "SRS.pdf";
        let problems = documents.save(name, "Một [[a\\_b.txt:1]] [[a_b.txt:2]]", &files);
        assert_eq!(problems.unwrap().len(), 1);
        documents
            .edit(name, "Một [[a\\_b.txt:1]]", "Hai [[a\\_b.txt:1]]", &files)
            .unwrap();
        assert_eq!(
            documents.load(name, None).unwrap().text,
            "Hai [[a_b.txt:1]] [[a_b.txt:2]]"
        );
        assert_eq!(documents.list(), [name]);
        assert!(documents.rename(name, "SRS.docx").is_err());
        documents.duplicate(name, &files).unwrap();
        documents.next_turn();
        documents.save(name, "\\foo", &files).unwrap();
        assert!(documents.proofread(name, &files)[0].starts_with("Dòng 1: Lệnh \\foo"));
        assert!(
            documents
                .export(name, None, &files)
                .unwrap_err()
                .contains("Dòng 1")
        );
        assert!(
            documents
                .export_latex(name, Some(1), &files)
                .unwrap()
                .starts_with(b"PK")
        );
        documents.save("a.docx", "a", &files).unwrap();
        assert!(documents.export_latex("a.docx", None, &files).is_err());
        assert!(documents.proofread("a.docx", &files).is_empty());
    }

    #[test]
    fn unsafe_names_and_unclear_edits_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let documents = open(&folder);
        for name in ["SRS", "../x.docx", ".docx", "a/b.docx", "a:b.xlsx"] {
            assert!(documents.save(name, "x", &files).is_err(), "{name}");
        }
        documents.save("a.docx", "một một", &files).unwrap();
        for old in ["một", "ba", ""] {
            assert!(documents.edit("a.docx", old, "hai", &files).is_err());
        }
    }
}
