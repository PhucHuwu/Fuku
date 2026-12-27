//! The files of a project. The agent can see nothing outside the folder the user opened, except in folders for reference
//! that the user has added. Nothing here changes any of these files.

use std::{
    collections::HashMap,
    ffi::OsStr,
    fmt::Write as _,
    fs::{self, Metadata},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use fuku_engine::Answer;
use percent_encoding::percent_decode_str;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use walkdir::{DirEntry, WalkDir};

use crate::{
    OWN, Reading, Result, pictures,
    reading::{self, SAME},
};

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
    /// Files and folders that the user keeps from the agent, folded. A `*` stands for anything.
    private: Mutex<Vec<String>>,
    references: Mutex<Vec<Reference>>,
}

/// A folder outside of the project. Its files have paths such as `@Quy định/a.docx`.
#[derive(Clone, Debug, PartialEq)]
struct Reference {
    /// Begins with [`MARK`].
    name: String,
    /// As the user gave it. It can be on a drive that is not always there.
    place: PathBuf,
}

/// Begins the paths of files in folders for reference.
const MARK: char = '@';
const ABOUT_REFERENCES: &str = "\nFolders outside of the project that the user lets you read. Read, search and cite them like files of the project, with the name of the folder in the path, for example @Name/a.docx:\n";
const NOT_THERE: &str = "Không mở được thư mục tham khảo";

type Known = HashMap<PathBuf, (Stamp, Result<Arc<Reading>>)>;
type Stamp = (u64, Option<SystemTime>);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    /// Relative to the project, with forward slashes.
    pub path: String,
    pub size: u64,
    /// Seconds since 1970, or 0 when the system does not tell.
    pub changed: u64,
}

pub(crate) fn changed(data: &Metadata) -> u64 {
    let time = data.modified().ok();
    time.and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs())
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
            private: Mutex::default(),
            references: Mutex::default(),
        })
    }

    /// The same files with what is known about them now.
    pub(crate) fn again(&self) -> Self {
        fn known<T: Clone>(lock: &Mutex<T>) -> Mutex<T> {
            Mutex::new(lock.lock().unwrap_or_else(PoisonError::into_inner).clone())
        }
        Self {
            root: self.root.clone(),
            read: Mutex::default(),
            private: known(&self.private),
            references: known(&self.references),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn set_private(&self, patterns: &[String]) {
        let patterns = patterns.iter().map(|pattern| {
            let pattern = fold(pattern.trim()).replace('\\', "/");
            pattern.trim_matches('/').to_string()
        });
        let patterns = patterns.filter(|pattern| !pattern.is_empty()).collect();
        *self.private.lock().unwrap_or_else(PoisonError::into_inner) = patterns;
    }

    /// Folders outside of the project that the agent may read as well, with their names.
    pub fn set_references(&self, folders: &[(String, PathBuf)]) {
        let mut references: Vec<Reference> = Vec::new();
        for (title, place) in folders {
            // These signs have a meaning in paths and where a source is cited.
            let clean = title.replace(['/', '\\', ':', '[', ']', '|', '\n'], " ");
            let clean = format!("{MARK}{}", clean.trim().trim_matches('.'));
            let mut name = clean.clone();
            let mut number = 2;
            while references.iter().any(|one| fold(&one.name) == fold(&name))
                || self.root.join(&name).exists()
            {
                name = format!("{clean} {number}");
                number += 1;
            }
            let place = place.clone();
            references.push(Reference { name, place });
        }
        *self
            .references
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = references;
    }

    fn references(&self) -> Vec<Reference> {
        let references = self.references.lock();
        references.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The folder for reference that a path lies in, and the rest of the path.
    fn referred<'a>(&self, path: &'a str) -> Option<(Reference, &'a str)> {
        if !path.starts_with(MARK) {
            return None;
        }
        let (name, rest) = path.split_once(['/', '\\']).unwrap_or((path, ""));
        let same = |one: &Reference| one.name.nfc().eq(name.nfc());
        Some((self.references().into_iter().find(same)?, rest))
    }

    /// Whether the user keeps this file, or a folder it lies in, from the agent.
    fn is_private(&self, path: &str) -> bool {
        let patterns = self.private.lock().unwrap_or_else(PoisonError::into_inner);
        if patterns.is_empty() {
            return false;
        }
        let path = fold(path);
        let ends = path.match_indices('/').map(|(at, _)| at);
        let folders: Vec<&str> = ends.map(|at| &path[..at]).chain([&path[..]]).collect();
        patterns.iter().any(|pattern| {
            folders.iter().any(|folder| {
                let name = folder.rsplit('/').next().unwrap_or(folder);
                matches(pattern, folder) || matches(pattern, name)
            })
        })
    }

    /// The files of the project itself.
    pub fn list(&self) -> Vec<Found> {
        self.list_in(&self.root, "")
    }

    /// The files of each folder for reference, by the place the user gave. `None` if it cannot be opened now.
    pub fn list_references(&self) -> Vec<(PathBuf, Option<Vec<Found>>)> {
        let list = |one: Reference| {
            let files = self.list_reference(&one);
            (one.place, files)
        };
        self.references().into_iter().map(list).collect()
    }

    fn list_reference(&self, Reference { name, place }: &Reference) -> Option<Vec<Found>> {
        let root = place.canonicalize().ok().filter(|root| root.is_dir())?;
        // Those are files of the project already.
        if root.starts_with(&self.root) {
            return Some(Vec::new());
        }
        Some(self.list_in(&root, name))
    }

    fn list_in(&self, root: &Path, name: &str) -> Vec<Found> {
        let named = |path: &Path| {
            let path = relative(root, path);
            if name.is_empty() {
                path
            } else {
                format!("{name}/{path}")
            }
        };
        let visible = |entry: &DirEntry| {
            entry.depth() == 0
                || !(hidden(entry)
                    || self.is_private(&relative(root, entry.path()))
                    || self.is_private(named(entry.path()).trim_start_matches(MARK))
                    || entry.path() == self.root)
        };
        let entries = WalkDir::new(root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(visible)
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_file());
        entries
            .take(MOST_FILES)
            .map(|entry| {
                let data = entry.metadata().ok();
                Found {
                    path: named(entry.path()),
                    size: data.as_ref().map_or(0, Metadata::len),
                    changed: data.as_ref().map_or(0, changed),
                }
            })
            .collect()
    }

    /// Finds a file of the project or of a folder for reference. Anything else, also through links, is refused.
    fn resolve(&self, path: &str) -> Result<PathBuf> {
        let missing = || format!("Không có file \"{path}\" trong dự án.");
        let referred = self.referred(path);
        let (root, rest) = match &referred {
            Some((one, rest)) => {
                let root = one.place.canonicalize();
                let root = root.map_err(|_| format!("{NOT_THERE} {}.", one.name))?;
                (root, *rest)
            }
            None => (self.root.clone(), path.trim_start_matches("./")),
        };
        let found = match root.join(rest).canonicalize() {
            Ok(found) => found,
            // Letters with accents can be written in two ways, and files from a Mac use the other one.
            Err(_) => {
                let wanted: String = rest.replace('\\', "/").nfc().collect();
                let same = |found: &Found| found.path.nfc().eq(wanted.chars());
                let found = self.list_in(&root, "").into_iter().find(same);
                root.join(found.ok_or_else(missing)?.path)
            }
        };
        let inside = found.strip_prefix(&root).map_err(|_| missing())?;
        let refused = if referred.is_some() {
            // The user does not see hidden files, so they are not what the user meant to show.
            let hidden = |part: &OsStr| part.to_string_lossy().starts_with('.');
            inside.iter().any(hidden)
        } else {
            inside.starts_with(OWN) && !inside.starts_with(Path::new(OWN).join(ATTACHED))
        };
        if !found.is_file() || refused {
            return Err(missing());
        }
        let name = found.file_name().unwrap_or_default().to_string_lossy();
        if secret(&name) {
            return Err(format!(
                "\"{path}\" thường chứa mật khẩu hoặc khóa nên Fuku không đọc."
            ));
        }
        let inside = relative(&root, &found);
        let named = referred
            .is_some_and(|(one, _)| self.is_private(&format!("{}/{inside}", &one.name[1..])));
        if named || self.is_private(&inside) {
            return Err(format!(
                "\"{path}\" nằm trong danh sách file riêng tư nên AI không được đọc."
            ));
        }
        Ok(found)
    }

    fn picture_file(&self, path: &str) -> Result<Vec<u8>> {
        // Written the way addresses of web pages are.
        let file = self.resolve(path).or_else(|error| {
            self.resolve(&percent_decode_str(path).decode_utf8_lossy())
                .map_err(|_| error)
        })?;
        let data = fs::metadata(&file)
            .and_then(|data| {
                let small = data.len() <= LARGEST_PICTURE;
                small.then(|| fs::read(&file)).transpose()
            })
            .map_err(|error| format!("Không đọc được ảnh: {error}"))?;
        data.ok_or_else(|| format!("Ảnh \"{path}\" lớn hơn 20 MB."))
    }

    /// A picture for a document: `png` or `jpg`, and the content.
    pub fn picture(&self, path: &str) -> Result<(&'static str, Vec<u8>)> {
        pictures::for_document(self.picture_file(path)?)
            .ok_or_else(|| format!("\"{path}\" không phải ảnh PNG hoặc JPG."))
    }

    /// What the agent gets when it opens a file: a page of text, or a picture that it can look at.
    pub fn show(&self, path: &str, start: usize) -> Result<Answer> {
        let text = self.page(path, start)?;
        if !pictures::is_picture(path) {
            return Ok(text.into());
        }
        let pictures = pictures::for_agent(&self.picture_file(path)?)
            .ok_or("Không đọc được ảnh này. File có thể bị hỏng.")?;
        let text = match pictures.len() {
            1 => text,
            count => format!("{text}Ảnh dài nên được cắt thành {count} phần, từ trên xuống."),
        };
        Ok(Answer { text, pictures })
    }

    /// Keeps a picture that the user pasted. Returns its path in the project.
    pub fn paste(&self, name: &str, data: &[u8]) -> Result<String> {
        if name.is_empty() || name.starts_with('.') || name.contains(not_in_names) {
            return Err("Tên ảnh không hợp lệ.".into());
        }
        if data.len() as u64 > LARGEST_PICTURE {
            return Err("Ảnh lớn hơn 20 MB.".into());
        }
        let (end, data) = pictures::for_document(data.into())
            .filter(|(_, data)| pictures::size(data).is_some())
            .ok_or("Không đọc được ảnh vừa dán.")?;
        self.keep(name, end, &data)
    }

    /// Keeps a long text that the user pasted, under the name of its first line. Returns its path in the project.
    pub fn paste_text(&self, text: &str) -> Result<String> {
        const LONGEST: usize = 40;
        if text.len() as u64 > LARGEST_SEARCHED {
            return Err("Đoạn dán dài hơn 2 MB. Hãy lưu thành file trong thư mục dự án.".into());
        }
        let line = text.lines().find(|line| !line.trim().is_empty());
        // Sources are written in brackets.
        let bad = |char| not_in_names(char) || "[]".contains(char);
        let line = line.unwrap_or_default().replace(bad, " ");
        let mut name = String::new();
        for word in line.split_whitespace() {
            if name.chars().count() + word.chars().count() > LONGEST {
                break;
            }
            name = format!("{name} {word}");
        }
        let name = name.trim_matches([' ', '.']);
        let name = match name {
            "" => "Đoạn dán".into(),
            _ => format!("{name} (đoạn dán)"),
        };
        if self.is_private(&name) {
            return Err("Đoạn dán có tên nằm trong danh sách riêng tư ở Cài đặt.".into());
        }
        self.keep(&name, "txt", text.as_bytes())
    }

    /// Saves something for the agent to read, and never over something else.
    fn keep(&self, name: &str, end: &str, data: &[u8]) -> Result<String> {
        let folder = self.root.join(OWN).join(ATTACHED);
        let names = (1..).map(|number| match number {
            1 => format!("{name}.{end}"),
            _ => format!("{name} ({number}).{end}"),
        });
        let name = names
            .into_iter()
            .find(|name| !folder.join(name).exists())
            .expect("there is always another number");
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(&name), data))
            .map_err(|error| format!("Không lưu được phần vừa dán: {error}"))?;
        Ok(format!("{OWN}/{ATTACHED}/{name}"))
    }

    pub fn read(&self, path: &str) -> Result<Arc<Reading>> {
        self.read_file(&self.resolve(path)?)
    }

    /// Where a file is, for other programs. They do not know how Windows writes long paths.
    pub fn place(&self, path: &str) -> Result<PathBuf> {
        let place = self.resolve(path)?;
        let text = place.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return Ok(format!(r"\\{rest}").into());
        }
        let short = text.strip_prefix(r"\\?\").map(PathBuf::from);
        Ok(short.unwrap_or(place))
    }

    /// A file as it is.
    pub(crate) fn content(&self, path: &str) -> Result<Vec<u8>> {
        whole(&self.resolve(path)?)
    }

    fn read_file(&self, file: &Path) -> Result<Arc<Reading>> {
        let data = small(file)?;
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

    /// Copies a file into a folder for reference, in place of an older one with this name. Files that the agent can
    /// read already stay where they are. Returns whether it was copied.
    pub fn copy_for_reference(&self, file: &Path, to: &Path) -> Result<bool> {
        let file = file.canonicalize().map_err(|_| "Không tìm thấy file.")?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if file.starts_with(&self.root) {
            return Err(format!(
                "\"{name}\" nằm trong dự án nên AI đọc được sẵn rồi."
            ));
        }
        let roots = self.references().into_iter();
        let mut roots = roots.filter_map(|one| one.place.canonicalize().ok());
        if roots.any(|root| file.starts_with(root)) {
            return Ok(false);
        }
        self.copy_into(&file, to)?;
        Ok(true)
    }

    fn copy_into(&self, file: &Path, folder: &Path) -> Result<()> {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if secret(&name) || name.starts_with('.') {
            return Err(format!(
                "\"{name}\" thường chứa mật khẩu hoặc khóa nên Fuku không đọc."
            ));
        }
        if self.is_private(&name) {
            return Err(format!(
                "\"{name}\" nằm trong danh sách riêng tư ở Cài đặt."
            ));
        }
        // Reading it first tells the user right away when a file is of no use.
        self.read_file(file)
            .map_err(|error| format!("{name}: {error}"))?;
        fs::create_dir_all(folder)
            .and_then(|()| fs::copy(file, folder.join(&*name)))
            .map_err(|error| format!("Không chép được \"{name}\": {error}"))?;
        Ok(())
    }

    /// Makes a file readable for the agent, and returns its path in the project.
    pub fn attach(&self, file: &Path) -> Result<String> {
        let file = file.canonicalize().map_err(|_| "Không tìm thấy file.")?;
        if file.starts_with(&self.root) {
            let path = relative(&self.root, &file);
            return self.resolve(&path).map(|_| path);
        }
        if file.is_dir() {
            return Err("Đây là một thư mục. Hãy thêm nó ở Tài liệu, phần Tham khảo.".into());
        }
        for one in self.references() {
            let root = one.place.canonicalize().ok();
            if let Some(root) = root.filter(|root| file.starts_with(root)) {
                let path = format!("{}/{}", one.name, relative(&root, &file));
                return self.resolve(&path).map(|_| path);
            }
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if self.is_private(&name) {
            return Err("File này nằm trong danh sách riêng tư ở Cài đặt.".into());
        }
        // Reading it first tells the user right away when a file is of no use.
        self.read_file(&file)?;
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
        let referred = self.referred(folder).map(|(one, _)| one);
        let listed = match &referred {
            Some(one) => match self.list_reference(one) {
                Some(files) => files,
                None => return format!("{NOT_THERE} {} lúc này.", one.name),
            },
            None => self.list(),
        };
        // The folder itself has no slash behind its name.
        let files: Vec<_> = listed
            .into_iter()
            .filter(|file| inside(&file.path))
            .collect();
        let mut text = overview(&files, folder, most);
        let references = self.references();
        if folder.is_empty() && !references.is_empty() {
            text.push_str(ABOUT_REFERENCES);
            for one in references {
                let count = match self.list_reference(&one) {
                    Some(files) => format!("{} file", files.len()),
                    None => "cannot be opened right now".into(),
                };
                let _ = writeln!(text, "{}/ ({count})", one.name);
            }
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
                let _ = writeln!(text, "{last}| {}", shorten(&passage.line(), LONGEST_LINE));
            }
        }
        if text.contains(SAME) {
            let _ = writeln!(text, "({SAME} là ô gộp với ô ở dòng trên)");
        }
        let unit = unit(&reading);
        let more = if last < count {
            format!("\nThere is more. Go on with start = {}.", last + 1)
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
        let references = self.list_references().into_iter();
        let references = references.filter_map(|(_, files)| files).flatten();
        for file in self.list().into_iter().chain(references) {
            let office = ["docx", "xlsx", "xls", "pptx", "pdf"]
                .iter()
                .any(|end| file.path.ends_with(end));
            if (file.size > LARGEST_SEARCHED && !office) || pictures::is_picture(&file.path) {
                continue;
            }
            let Ok(reading) = self.read(&file.path) else {
                continue;
            };
            for (index, passage) in reading.passages.iter().enumerate() {
                let line = format!("{}{}", passage.mark, passage.text);
                if line
                    .nfc()
                    .collect::<String>()
                    .to_lowercase()
                    .contains(&wanted)
                {
                    matches += 1;
                    if matches <= MOST_MATCHES {
                        let line = shorten(line.trim(), 300).replace('\n', " ");
                        let _ = writeln!(text, "{}:{}| {line}", file.path, index + 1);
                    }
                }
            }
        }
        if matches > MOST_MATCHES {
            let _ = writeln!(
                text,
                "{} more matches. Search for something more exact.",
                matches - MOST_MATCHES
            );
        }
        if matches == 0 {
            text = "Không tìm thấy.".into();
        }
        Ok((text, matches))
    }
}

/// What is known about a file, unless it is too large to be read.
fn small(file: &Path) -> Result<Metadata> {
    let data = fs::metadata(file).map_err(|error| format!("Không đọc được file: {error}"))?;
    if data.len() > LARGEST {
        return Err("File lớn hơn 50 MB.".into());
    }
    Ok(data)
}

/// All of a file, wherever the user has it.
pub fn whole(file: &Path) -> Result<Vec<u8>> {
    small(file)?;
    fs::read(file).map_err(|error| format!("Không đọc được file: {error}"))
}

/// The files in a folder, or what lies directly in it when they are too many.
fn overview(files: &[Found], folder: &str, most: usize) -> String {
    if files.is_empty() {
        return "Không có file nào.\n".into();
    }
    let mut text = String::new();
    if files.len() <= most {
        for file in files {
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
    for file in files {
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

/// Characters that a system does not allow in the name of a file.
pub(crate) fn not_in_names(char: char) -> bool {
    char.is_control() || "\\/:*?\"<>|".contains(char)
}

fn relative(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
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
    match reading {
        Reading { lines: true, .. } => "dòng",
        Reading { picture: true, .. } => "ảnh",
        _ => "đoạn",
    }
}

/// Where passages are, in words that help to find them in the program the file was made with.
pub(crate) fn whereabouts(reading: Option<&Reading>, first: usize, last: usize) -> String {
    let range = |first: usize, last: usize| {
        if last > first {
            format!("{first}–{last}")
        } else {
            first.to_string()
        }
    };
    let find = |number: usize| {
        let passage = reading?.passages.get(number.checked_sub(1)?)?;
        Some((passage.place.as_deref()?, passage.row))
    };
    match (find(first), find(last)) {
        (Some((sheet, Some(top))), Some((end, Some(bottom)))) if sheet == end => {
            format!(
                "sheet {sheet}, dòng {}",
                range(top as usize, bottom as usize)
            )
        }
        (Some((sheet, Some(top))), Some((end, Some(bottom)))) => {
            format!("sheet {sheet}, dòng {top} đến sheet {end}, dòng {bottom}")
        }
        (Some((page, None)), Some((end, None))) if page == end => page.into(),
        (Some((page, None)), Some((end, None))) => format!("{page} đến {end}"),
        _ => format!("{} {}", reading.map_or("đoạn", unit), range(first, last)),
    }
}

fn hidden(entry: &DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    // Word creates ~$ files while a document is open.
    name.starts_with('.')
        || name.starts_with("~$")
        || secret(&name)
        || (entry.file_type().is_dir() && SKIPPED.contains(&&*name))
}

/// Whether a text is what a pattern stands for. Both are folded.
fn matches(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let mut last = None;
    for part in parts {
        if let Some(before) = last.replace(part) {
            let Some(at) = rest.find(before) else {
                return false;
            };
            rest = &rest[at + before.len()..];
        }
    }
    match last {
        Some(end) => rest.ends_with(end),
        None => rest.is_empty(),
    }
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
    use image::ImageFormat;

    use super::*;
    use crate::pictures::tests::sample;

    #[test]
    fn private_files_stay_away_from_the_agent() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        fs::create_dir_all(root.join("Nhân sự/2026")).unwrap();
        for path in ["Nhân sự/2026/a.txt", "luong-t12.txt", "Biên bản.txt"] {
            fs::write(root.join(path), "bí mật").unwrap();
        }
        let files = Files::open(root).unwrap();
        files.set_private(&["nhan su/".into(), "*LUONG*.txt".into(), "  ".into()]);
        let names = |files: &Files| files.list().into_iter().map(|file| file.path);
        assert_eq!(names(&files).collect::<Vec<_>>(), ["Biên bản.txt"]);
        assert!(
            files
                .read("Nhân sự/2026/a.txt")
                .unwrap_err()
                .contains("riêng tư")
        );
        assert!(files.read("luong-t12.txt").is_err());
        assert_eq!(files.search("bí mật").unwrap().1, 1);
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("Bảng luong.txt"), "x").unwrap();
        assert!(files.attach(&other.path().join("Bảng luong.txt")).is_err());
        files.set_private(&[]);
        assert_eq!(names(&files).count(), 3);
    }

    #[test]
    fn stars_stand_for_anything() {
        for (pattern, text, fits) in [
            ("a*c", "abc", true),
            ("a*c", "ac", true),
            ("a*c", "abcd", false),
            ("*b*", "abc", true),
            ("a*b*c", "a-c-b", false),
            ("ab*b", "ab", false),
            ("abc", "abcd", false),
        ] {
            assert_eq!(matches(pattern, text), fits, "{pattern} {text}");
        }
    }

    #[test]
    fn places_can_be_found_in_the_file() {
        let passage = |place: Option<&str>, row| crate::Passage {
            place: place.map(Into::into),
            row,
            ..Default::default()
        };
        let reading = |passages| Reading {
            lines: false,
            picture: false,
            passages,
        };
        let book = reading(vec![
            passage(Some("Kết quả"), Some(1)),
            passage(Some("Kết quả"), Some(4)),
            passage(Some("Lỗi"), Some(2)),
        ]);
        let place = |first, last| whereabouts(Some(&book), first, last);
        assert_eq!(place(2, 2), "sheet Kết quả, dòng 4");
        assert_eq!(place(1, 2), "sheet Kết quả, dòng 1–4");
        assert_eq!(place(1, 3), "sheet Kết quả, dòng 1 đến sheet Lỗi, dòng 2");
        assert_eq!(place(0, 9), "đoạn 0–9");
        let pages = ["trang 1", "trang 1", "trang 2"].map(|page| passage(Some(page), None));
        let paper = reading(pages.to_vec());
        assert_eq!(whereabouts(Some(&paper), 1, 2), "trang 1");
        assert_eq!(whereabouts(Some(&paper), 2, 3), "trang 1 đến trang 2");
        assert_eq!(whereabouts(None, 3, 3), "đoạn 3");
    }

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
    fn folders_for_reference_are_read_like_the_project() {
        let (folder, files) = project();
        let shared = folder.path().join("Quy định");
        for path in ["a/luat.txt", "luong.txt", ".git/config", ".env"] {
            let file = shared.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "Giữ hồ sơ 10 năm").unwrap();
        }
        files.set_private(&["luong.txt".into()]);
        let gone = folder.path().join("ổ mạng");
        files.set_references(&[
            ("Quy định".into(), shared.clone()),
            ("quy định".into(), gone.clone()),
            ("src".into(), files.root().join("src")),
        ]);
        let listed = files.list_references();
        let paths = |at: usize| {
            let files: &Option<Vec<Found>> = &listed[at].1;
            let files = files.as_ref().map(|files| files.iter());
            files.map(|files| files.map(|file| &file.path[..]).collect::<Vec<_>>())
        };
        assert_eq!(paths(0), Some(vec!["@Quy định/a/luat.txt"]));
        assert_eq!((&listed[1].0, paths(1)), (&gone, None));
        assert_eq!(paths(2), Some(vec![]));
        assert_eq!(files.list().len(), 3);
        assert_eq!(
            files.search("hồ sơ").unwrap().0,
            "@Quy định/a/luat.txt:1| Giữ hồ sơ 10 năm\n"
        );
        let page = files.page("@Quy định/a/luat.txt", 1).unwrap();
        assert!(page.contains("1| Giữ hồ sơ"));
        let other: String = "@Quy định/a/luat.txt".nfd().collect();
        assert!(files.page(&other, 1).is_ok());
        let text = files.describe("", 99);
        assert!(text.contains("\n@Quy định/ (1 file)\n"), "{text}");
        assert!(text.contains("\n@quy định 2/ (cannot be opened right now)\n"));
        assert!(files.describe("@Quy định/", 9).contains("a/luat.txt"));
        for path in [
            "@Quy định/../ngoài.txt",
            "@Quy định/luong.txt",
            "@Quy định/.git/config",
            "@Quy định/.env",
            "@Quy định",
            "@quy định 2/a.txt",
            "@Không có/a.txt",
        ] {
            assert!(files.page(path, 1).is_err(), "{path}");
        }
        // It stays where it is instead of being copied.
        let path = files.attach(&shared.join("a/luat.txt")).unwrap();
        assert_eq!(path, "@Quy định/a/luat.txt");
        assert!(files.attach(&gone).is_err() && files.attach(&shared).is_err());
        files.set_references(&[]);
        assert!(files.page(&path, 1).is_err());
    }

    #[test]
    fn single_files_are_copied_for_reference() {
        let (folder, files) = project();
        let place = folder.path().join("fuku").join("File đã thêm");
        let rules = folder.path().join("luat.txt");
        fs::write(&rules, "Giữ 5 năm").unwrap();
        assert_eq!(files.copy_for_reference(&rules, &place), Ok(true));
        files.set_references(&[("File đã thêm".into(), place.clone())]);
        let path = "@File đã thêm/luat.txt";
        assert!(files.page(path, 1).unwrap().contains("5 năm"));
        // A newer one takes its place.
        fs::write(&rules, "Giữ hồ sơ 10 năm").unwrap();
        assert_eq!(files.copy_for_reference(&rules, &place), Ok(true));
        assert!(files.page(path, 1).unwrap().contains("10 năm"));
        assert_eq!(
            files.copy_for_reference(&place.join("luat.txt"), &place),
            Ok(false)
        );
        assert!(rules.exists());

        for name in [".env", "id_rsa", "luong.txt"] {
            fs::write(folder.path().join(name), "bí mật").unwrap();
        }
        files.set_private(&["luong.txt".into()]);
        for name in [".env", "id_rsa", "luong.txt", "không có.txt", "fuku"] {
            let file = folder.path().join(name);
            assert!(files.copy_for_reference(&file, &place).is_err(), "{name}");
        }
        let own = files.root().join("Biên bản.txt");
        assert!(files.copy_for_reference(&own, &place).is_err());
        assert_eq!(fs::read_dir(&place).unwrap().count(), 1);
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

    #[test]
    fn pictures_can_be_pasted_and_looked_at() {
        let (_folder, files) = project();
        let data = sample(40, 30, ImageFormat::Png);
        let path = files.paste("Ảnh 1", &data).unwrap();
        assert_eq!(path, ".fuku/attached/Ảnh 1.png");
        let other = files.paste("Ảnh 1", &sample(9, 9, ImageFormat::WebP));
        assert_eq!(other.unwrap(), ".fuku/attached/Ảnh 1 (2).png");
        let shown = files.show(&path, 0).unwrap();
        assert_eq!(shown.pictures[0].data, data);
        assert_eq!(
            shown.text,
            ".fuku/attached/Ảnh 1.png, ảnh 1–1 trên 1\n1| Ảnh 40 × 30, 1 KB\n"
        );
        assert!(files.show("Biên bản.txt", 0).unwrap().pictures.is_empty());
        let spaced = files.picture(".fuku/attached/%E1%BA%A2nh%201.png");
        assert_eq!(spaced.unwrap(), ("png", data));
        for (name, data) in [
            ("../a", &b"x"[..]),
            ("a", b"x"),
            ("a", b"\x89PNG\r\n\x1a\n"),
        ] {
            assert!(files.paste(name, data).is_err(), "{name}");
        }
        fs::write(files.root().join("hỏng.png"), "x").unwrap();
        assert!(files.show("hỏng.png", 0).is_err() && files.picture("Biên bản.txt").is_err());
    }

    #[test]
    fn long_texts_are_kept_under_their_first_line() {
        let (_folder, files) = project();
        let text =
            "\n  Họp [lần 2]: chốt lịch/ca khám của phòng khám đa khoa An Tâm\nMỗi ca 20 phút\n";
        let path = files.paste_text(text).unwrap();
        let name = ".fuku/attached/Họp lần 2 chốt lịch ca khám của phòng";
        assert_eq!(path, format!("{name} (đoạn dán).txt"));
        let kept = std::fs::read_to_string(files.root.join(&path)).unwrap();
        assert_eq!(kept, text);
        let again = files.paste_text(text).unwrap();
        assert_eq!(again, format!("{name} (đoạn dán) (2).txt"));
        let nameless = files.paste_text(&"a".repeat(50)).unwrap();
        assert_eq!(nameless, ".fuku/attached/Đoạn dán.txt");
        assert!(files.paste_text(&"a ".repeat(2_000_000)).is_err());
        files.set_private(&["họp*".into()]);
        assert!(files.paste_text(text).is_err());
    }
}
