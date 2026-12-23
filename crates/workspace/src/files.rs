//! The files of a project. The agent can see nothing outside the folder the user opened.

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::SystemTime,
};

use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use walkdir::{DirEntry, WalkDir};

use crate::{OWN, Reading, Result, reading};

/// Folders that programs fill by themselves.
const SKIPPED: [&str; 16] = [
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "bin",
    "obj",
    "vendor",
    "venv",
    "__pycache__",
    "coverage",
    "Pods",
    "DerivedData",
    "$RECYCLE.BIN",
    "System Volume Information",
    OWN,
];
/// Attached files that lie outside the project are copied here.
const ATTACHED: &str = "attached";
const MOST_FILES: usize = 5000;
const LARGEST: u64 = 50 * 1024 * 1024;
const LARGEST_PICTURE: u64 = 20 * 1024 * 1024;
/// Text files above this are data rather than something to search.
const LARGEST_SEARCHED: u64 = 2 * 1024 * 1024;
/// Characters the agent gets at once.
const PAGE: usize = 24_000;
const LONGEST_LINE: usize = 2000;
const MOST_MATCHES: usize = 60;

pub struct Files {
    root: PathBuf,
    /// Reading office files takes a while, and searching reads all of them.
    read: Mutex<Known>,
}

type Known = HashMap<PathBuf, (Stamp, Result<Arc<Reading>>)>;
type Stamp = (u64, Option<SystemTime>);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    /// Relative to the project, with forward slashes.
    pub path: String,
    pub size: u64,
}

impl Files {
    pub fn open(folder: &Path) -> Result<Self> {
        let root = folder
            .canonicalize()
            .ok()
            .filter(|root| root.is_dir())
            .ok_or("Không mở được thư mục này.")?;
        Ok(Self {
            root,
            read: Mutex::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn list(&self) -> Vec<Found> {
        let visible = |entry: &DirEntry| entry.depth() == 0 || !hidden(entry);
        let entries = WalkDir::new(&self.root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(visible)
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_file());
        entries
            .take(MOST_FILES)
            .map(|entry| Found {
                path: self.relative(entry.path()),
                size: entry.metadata().map_or(0, |data| data.len()),
            })
            .collect()
    }

    fn relative(&self, path: &Path) -> String {
        let path = path.strip_prefix(&self.root).unwrap_or(path);
        let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
        parts.join("/")
    }

    /// Finds a file of the project. Anything else, also through links, is refused.
    fn resolve(&self, path: &str) -> Result<PathBuf> {
        let missing = || format!("Không có file \"{path}\" trong dự án.");
        let direct = self.root.join(path.trim_start_matches("./"));
        let found = match direct.canonicalize() {
            Ok(found) => found,
            // Letters with accents can be written in two ways, and files from a Mac use the other one.
            Err(_) => {
                let wanted: String = path.replace('\\', "/").nfc().collect();
                let same = |found: &Found| found.path.nfc().eq(wanted.chars());
                let found = self.list().into_iter().find(same).ok_or_else(missing)?;
                self.root.join(found.path)
            }
        };
        let inside = found.strip_prefix(&self.root).map_err(|_| missing())?;
        let attached = Path::new(OWN).join(ATTACHED);
        if !found.is_file() || (inside.starts_with(OWN) && !inside.starts_with(attached)) {
            return Err(missing());
        }
        let name = found.file_name().unwrap_or_default().to_string_lossy();
        if secret(&name) {
            return Err(format!(
                "\"{path}\" thường chứa mật khẩu hoặc khóa nên Fuku không đọc."
            ));
        }
        Ok(found)
    }

    /// The kind and the content of a picture.
    pub(crate) fn picture(&self, path: &str) -> Result<(String, Vec<u8>)> {
        let file = self.resolve(path)?;
        let data = fs::metadata(&file)
            .and_then(|data| {
                let small = data.len() <= LARGEST_PICTURE;
                small.then(|| fs::read(&file)).transpose()
            })
            .map_err(|error| format!("Không đọc được ảnh: {error}"))?;
        let data = data.ok_or_else(|| format!("Ảnh \"{path}\" lớn hơn 20 MB."))?;
        let kind = if data.starts_with(b"\x89PNG") {
            "png"
        } else if data.starts_with(b"\xff\xd8\xff") {
            "jpg"
        } else {
            return Err(format!("\"{path}\" không phải ảnh PNG hoặc JPG."));
        };
        Ok((kind.into(), data))
    }

    pub fn read(&self, path: &str) -> Result<Arc<Reading>> {
        self.read_file(&self.resolve(path)?)
    }

    fn read_file(&self, file: &Path) -> Result<Arc<Reading>> {
        let data = fs::metadata(file).map_err(|error| format!("Không đọc được file: {error}"))?;
        if data.len() > LARGEST {
            return Err("File lớn hơn 50 MB.".into());
        }
        let stamp = (data.len(), data.modified().ok());
        let known = |files: &Known| {
            files
                .get(file)
                .filter(|(known, _)| *known == stamp)
                .map(|(_, reading)| reading.clone())
        };
        if let Some(reading) = known(&self.read.lock().unwrap_or_else(PoisonError::into_inner)) {
            return reading;
        }
        let content = fs::read(file).map_err(|error| format!("Không đọc được file: {error}"))?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let reading = reading::read(&name, &content)
            .map(Arc::new)
            .map_err(|error| error.to_string());
        let mut files = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        files.insert(file.into(), (stamp, reading.clone()));
        reading
    }

    /// Makes a file readable for the agent, and returns its path in the project.
    pub fn attach(&self, file: &Path) -> Result<String> {
        let file = file.canonicalize().map_err(|_| "Không tìm thấy file.")?;
        if file.starts_with(&self.root) {
            let path = self.relative(&file);
            return self.resolve(&path).map(|_| path);
        }
        // Reading it first tells the user right away when a file is of no use.
        self.read_file(&file)?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let folder = self.root.join(OWN).join(ATTACHED);
        let copied =
            fs::create_dir_all(&folder).and_then(|()| fs::copy(&file, folder.join(&*name)));
        copied.map_err(|error| format!("Không chép được file: {error}"))?;
        Ok(format!("{OWN}/{ATTACHED}/{name}"))
    }

    /// The list of files as the agent sees it.
    pub fn describe(&self, folder: &str, most: usize) -> String {
        let folder = folder.trim_matches(['/', '.']);
        let inside = |path: &str| {
            folder.is_empty()
                || path
                    .strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let files: Vec<_> = self
            .list()
            .into_iter()
            .filter(|file| inside(&file.path))
            .collect();
        if files.is_empty() {
            return "Không có file nào.".into();
        }
        let mut text = String::new();
        if files.len() <= most {
            for file in &files {
                let _ = writeln!(text, "{} ({})", file.path, size(file.size));
            }
            return text;
        }
        // Too many to name: show what lies directly in this folder.
        let start = if folder.is_empty() {
            0
        } else {
            folder.len() + 1
        };
        let mut folders: Vec<(&str, usize)> = Vec::new();
        for file in &files {
            match file.path[start..].split_once('/') {
                None => {
                    let _ = writeln!(text, "{} ({})", file.path, size(file.size));
                }
                Some((name, _)) => {
                    let name = &file.path[..start + name.len()];
                    match folders.last_mut().filter(|(last, _)| *last == name) {
                        Some((_, count)) => *count += 1,
                        None => folders.push((name, 1)),
                    }
                }
            }
        }
        for (name, count) in folders {
            let _ = writeln!(text, "{name}/ ({count} file)");
        }
        text
    }

    /// Part of a file as the agent sees it, from passage `start`.
    pub fn page(&self, path: &str, start: usize) -> Result<String> {
        let reading = self.read(path)?;
        let count = reading.passages.len();
        let start = start.max(1);
        if start > count {
            return Err(format!("File này chỉ có {count} {}.", unit(&reading)));
        }
        let (mut text, mut last, mut place) = (String::new(), start, None);
        for (index, passage) in reading.passages.iter().enumerate().skip(start - 1) {
            if text.len() > PAGE {
                break;
            }
            last = index + 1;
            if passage.place != place {
                place.clone_from(&passage.place);
                let _ = writeln!(text, "[{}]", place.as_deref().unwrap_or("-"));
            }
            if !passage.text.trim().is_empty() {
                let mark = if passage.heading { "# " } else { "" };
                let _ = writeln!(
                    text,
                    "{last}| {mark}{}",
                    shorten(&passage.text, LONGEST_LINE)
                );
            }
        }
        let unit = unit(&reading);
        let more = if last < count {
            format!("\nCòn nữa. Đọc tiếp với start = {}.", last + 1)
        } else {
            String::new()
        };
        Ok(format!(
            "{path}, {unit} {start}–{last} trên {count}\n{text}{more}"
        ))
    }

    /// Finds text in all files, ignoring case.
    pub fn search(&self, wanted: &str) -> Result<(String, usize)> {
        let wanted = wanted.trim().nfc().collect::<String>().to_lowercase();
        if wanted.is_empty() {
            return Err("Hãy cho biết cần tìm gì.".into());
        }
        let (mut text, mut matches) = (String::new(), 0);
        for file in self.list() {
            let office = ["docx", "xlsx", "xls", "pdf"]
                .iter()
                .any(|end| file.path.ends_with(end));
            if file.size > LARGEST_SEARCHED && !office {
                continue;
            }
            let Ok(reading) = self.read(&file.path) else {
                continue;
            };
            for (index, passage) in reading.passages.iter().enumerate() {
                if passage
                    .text
                    .nfc()
                    .collect::<String>()
                    .to_lowercase()
                    .contains(&wanted)
                {
                    matches += 1;
                    if matches <= MOST_MATCHES {
                        let line = shorten(passage.text.trim(), 300).replace('\n', " ");
                        let _ = writeln!(text, "{}:{}| {line}", file.path, index + 1);
                    }
                }
            }
        }
        if matches > MOST_MATCHES {
            let _ = writeln!(
                text,
                "Còn {} kết quả nữa. Hãy tìm cụ thể hơn.",
                matches - MOST_MATCHES
            );
        }
        if matches == 0 {
            text = "Không tìm thấy.".into();
        }
        Ok((text, matches))
    }
}

/// Without case and accents, so that "dat lich" finds "Đặt lịch".
pub(crate) fn fold(text: &str) -> String {
    text.to_lowercase()
        .nfd()
        .filter(|char| !unicode_normalization::char::is_combining_mark(*char))
        .map(|char| if char == 'đ' { 'd' } else { char })
        .collect()
}

pub(crate) fn unit(reading: &Reading) -> &'static str {
    if reading.lines { "dòng" } else { "đoạn" }
}

fn hidden(entry: &DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    // Word creates ~$ files while a document is open.
    name.starts_with('.')
        || name.starts_with("~$")
        || secret(&name)
        || (entry.file_type().is_dir() && SKIPPED.contains(&&*name))
}

/// Files that usually hold passwords or keys, which must not be sent to an AI service.
fn secret(name: &str) -> bool {
    let name = name.to_lowercase();
    let ends = [".pem", ".key", ".pfx", ".p12", ".jks", ".keystore", ".kdbx"];
    name.starts_with(".env")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || name == ".npmrc"
        || name == "credentials.json"
        || ends.iter().any(|end| name.ends_with(end))
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{} KB", bytes / 1024),
        _ => format!("{} MB", bytes / 1_048_576),
    }
}

fn shorten(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (tempfile::TempDir, Files) {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("Dự án khám bệnh");
        for (path, text) in [
            ("Biên bản.txt", "Mở đầu\nMỗi ca 20 PHÚT\n"),
            ("src/lich.ts", "const PHUT = 20;\n"),
            ("src/khac/a.ts", "x\n"),
            ("node_modules/x/i.js", "20 phút\n"),
            (".env", "KEY=1\n"),
            ("server.pem", "KEY\n"),
            (".fuku/conversations/1.json", "{}\n"),
        ] {
            let file = root.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        fs::write(folder.path().join("ngoài.txt"), "bí mật bên ngoài").unwrap();
        let files = Files::open(&root).unwrap();
        (folder, files)
    }

    #[test]
    fn only_useful_files_are_listed_and_searched() {
        let (_folder, files) = project();
        let paths: Vec<_> = files.list().into_iter().map(|file| file.path).collect();
        assert_eq!(paths, ["Biên bản.txt", "src/khac/a.ts", "src/lich.ts"]);
        assert_eq!(
            files.search("20 phút").unwrap(),
            ("Biên bản.txt:2| Mỗi ca 20 PHÚT\n".into(), 1)
        );
        assert_eq!(
            files.describe("src", 9),
            "src/khac/a.ts (2 B)\nsrc/lich.ts (17 B)\n"
        );
        assert_eq!(
            files.describe("src", 1),
            "src/lich.ts (17 B)\nsrc/khac/ (1 file)\n"
        );
        assert_eq!(
            files.describe("", 1),
            "Biên bản.txt (30 B)\nsrc/ (2 file)\n"
        );
    }

    #[test]
    fn nothing_outside_the_project_can_be_read() {
        let (folder, files) = project();
        let outside = folder.path().join("ngoài.txt");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, files.root().join("link.txt")).unwrap();
        for path in [
            "../ngoài.txt",
            outside.to_str().unwrap(),
            "link.txt",
            ".env",
            "server.pem",
            ".fuku/conversations/1.json",
            "src",
            "",
        ] {
            assert!(files.page(path, 1).is_err(), "{path}");
        }
        // Unless the user attaches it.
        let path = files.attach(&outside).unwrap();
        assert!(files.page(&path, 1).unwrap().contains("bí mật"));
    }

    #[test]
    fn long_files_are_read_in_pages() {
        let (_folder, files) = project();
        fs::write(files.root().join("dài.txt"), "một dòng chữ\n".repeat(3000)).unwrap();
        let first = files.page("dài.txt", 1).unwrap();
        let next: usize = first
            .rsplit("start = ")
            .next()
            .unwrap()
            .trim_end_matches('.')
            .parse()
            .unwrap();
        assert!(
            files
                .page("dài.txt", next)
                .unwrap()
                .contains(&format!("\n{next}| "))
        );
        assert!(files.page("dài.txt", 3001).is_err());
        // The same name written the way a Mac does.
        let other: String = "Biên bản.txt".nfd().collect();
        assert!(files.page(&other, 2).unwrap().contains("2| Mỗi ca"));
    }
}
