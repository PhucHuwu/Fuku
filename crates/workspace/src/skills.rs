//! Skills: instructions for one kind of document each, in the common SKILL.md format.
//! Some come with Fuku. The user can add more, or let the agent write one from a sample document.

use std::{
    fs,
    io::{Cursor, Read as _, Write as _},
    path::{Component, Path, PathBuf},
};

use serde::Serialize;
use walkdir::WalkDir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::Result;

const MAIN: &str = "SKILL.md";
const LARGEST: u64 = 20 * 1024 * 1024;
const MOST_FILES: usize = 500;

macro_rules! built_in {
    ($id:literal) => {
        (
            $id,
            include_str!(concat!("../../../skills/", $id, "/SKILL.md")),
        )
    };
}

const BUILT_IN: &[(&str, &str)] = &[
    built_in!("srs"),
    built_in!("diagrams"),
    built_in!("use-case-diagram"),
    built_in!("user-stories"),
    built_in!("clarify-requirements"),
    built_in!("process-description"),
    built_in!("state-diagram"),
    built_in!("change-impact"),
    built_in!("code-to-spec"),
    built_in!("review-requirements"),
    built_in!("test-plan"),
    built_in!("test-cases"),
    built_in!("test-data"),
    built_in!("traceability"),
    built_in!("bug-report"),
    built_in!("test-report"),
    built_in!("meeting-minutes"),
    built_in!("user-guide"),
    built_in!("learn-sample"),
];

pub struct Skills {
    folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Skill {
    pub id: String,
    pub title: String,
    /// Tells the agent when to use the skill.
    pub description: String,
    /// `ba`, `tester` or `common`.
    pub role: String,
    /// Start of a message that uses the skill.
    pub example: String,
    pub instructions: String,
    /// Whether the user added it.
    pub own: bool,
}

impl Skills {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The user's skills first. They replace the ones of Fuku with the same id.
    pub fn list(&self) -> Vec<Skill> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut skills: Vec<Skill> = entries
            .filter_map(|entry| {
                let text = fs::read_to_string(entry.path().join(MAIN)).ok()?;
                parse(&entry.file_name().to_string_lossy(), &text, true)
            })
            .collect();
        skills.sort_by(|a, b| a.title.cmp(&b.title));
        for (id, text) in BUILT_IN {
            if !skills.iter().any(|skill| skill.id == *id) {
                skills.extend(parse(id, text, false));
            }
        }
        skills
    }

    pub fn load(&self, id: &str) -> Result<Skill> {
        let found = self.list().into_iter().find(|skill| skill.id == id);
        found.ok_or_else(|| format!("Không có kỹ năng \"{id}\"."))
    }

    /// Instructions as the agent sees them, with the names of the files that belong to them.
    pub fn instructions(&self, id: &str) -> Result<String> {
        let skill = self.load(id)?;
        let files = if skill.own {
            self.files(id)
        } else {
            Vec::new()
        };
        let mut text = skill.instructions;
        if !files.is_empty() {
            text += "\n\nFile kèm theo kỹ năng, đọc bằng use_skill với file:\n";
            text += &files.join("\n");
        }
        Ok(text)
    }

    fn files(&self, id: &str) -> Vec<String> {
        let root = self.folder.join(id);
        let entries = WalkDir::new(&root)
            .sort_by_file_name()
            .into_iter()
            .flatten();
        entries
            .filter(|entry| entry.file_type().is_file())
            .filter_map(|entry| Some(slashes(entry.path().strip_prefix(&root).ok()?)))
            .filter(|path| path != MAIN)
            .collect()
    }

    /// A file that comes with a skill, such as an example.
    pub fn read(&self, id: &str, file: &str) -> Result<String> {
        if !self.files(id).iter().any(|known| known == file) {
            return Err(format!("Kỹ năng này không có file \"{file}\"."));
        }
        let data = fs::read(self.folder.join(id).join(file)).map_err(|error| error.to_string())?;
        let reading = crate::reading::read(file, &data).map_err(|error| error.to_string())?;
        let lines: Vec<_> = reading
            .passages
            .into_iter()
            .map(|passage| passage.text)
            .collect();
        Ok(lines.join("\n"))
    }

    /// A skill with its files as a zip file, for `install` on another computer.
    pub fn export(&self, id: &str) -> Result<Vec<u8>> {
        let failed = |error: &dyn std::fmt::Display| format!("Không tạo được file zip: {error}");
        let skill = self.load(id)?;
        let built_in = BUILT_IN.iter().find(|(known, _)| *known == id);
        let mut files = Vec::new();
        if skill.own {
            for file in std::iter::once(MAIN.to_string()).chain(self.files(id)) {
                let data = fs::read(self.folder.join(id).join(&file));
                files.push((file, data.map_err(|error| failed(&error))?));
            }
        } else if let Some((_, text)) = built_in {
            files.push((MAIN.into(), text.as_bytes().into()));
        }
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (file, data) in files {
            zip.start_file(format!("{id}/{file}"), SimpleFileOptions::default())
                .map_err(|error| failed(&error))?;
            zip.write_all(&data).map_err(|error| failed(&error))?;
        }
        Ok(zip.finish().map_err(|error| failed(&error))?.into_inner())
    }

    pub fn save(&self, title: &str, description: &str, instructions: &str) -> Result<Skill> {
        let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (title, description) = (line(title), line(description));
        if title.is_empty() || description.is_empty() || instructions.trim().is_empty() {
            return Err("Kỹ năng cần có tên, mô tả và hướng dẫn.".into());
        }
        let id = id_of(&title);
        let text = format!(
            "---\nname: {id}\ntitle: {title}\ndescription: {description}\n---\n\n{}\n",
            instructions.trim()
        );
        let folder = self.folder.join(&id);
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(MAIN), text))
            .map_err(|error| format!("Không lưu được kỹ năng: {error}"))?;
        self.load(&id)
    }

    /// Adds the skills in a folder or a zip file. Returns their titles.
    pub fn install(&self, from: &Path) -> Result<Vec<String>> {
        let files = if from.is_dir() {
            read_folder(from)?
        } else {
            read_zip(from)?
        };
        let mut titles = Vec::new();
        for (path, data) in &files {
            if path.file_name().is_none_or(|name| name != MAIN) {
                continue;
            }
            let root = path.parent().unwrap_or(Path::new(""));
            let name = root.file_name().or(from.file_stem()).unwrap_or_default();
            let text = String::from_utf8_lossy(data);
            let Some(skill) = parse(&id_of(&name.to_string_lossy()), &text, true) else {
                continue;
            };
            let folder = self.folder.join(&skill.id);
            let _ = fs::remove_dir_all(&folder);
            for (path, data) in &files {
                let Ok(inside) = path.strip_prefix(root) else {
                    continue;
                };
                let file = folder.join(inside);
                fs::create_dir_all(file.parent().unwrap_or(&folder))
                    .and_then(|()| fs::write(&file, data))
                    .map_err(|error| format!("Không lưu được kỹ năng: {error}"))?;
            }
            titles.push(skill.title);
        }
        if titles.is_empty() {
            return Err("Không tìm thấy file SKILL.md nào có mục name và description.".into());
        }
        Ok(titles)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let skill = self.load(id)?;
        if !skill.own {
            return Err("Đây là kỹ năng có sẵn của Fuku nên không xóa được.".into());
        }
        fs::remove_dir_all(self.folder.join(id)).map_err(|error| format!("Không xóa được: {error}"))
    }
}

type Loaded = Vec<(PathBuf, Vec<u8>)>;

const TOO_LARGE: &str = "Bộ kỹ năng quá lớn (tối đa 500 file, 20 MB).";

fn read_folder(folder: &Path) -> Result<Loaded> {
    let (mut files, mut size) = (Vec::new(), 0);
    let visible = |entry: &walkdir::DirEntry| {
        entry.depth() == 0 || !entry.file_name().to_string_lossy().starts_with('.')
    };
    for entry in WalkDir::new(folder)
        .into_iter()
        .filter_entry(visible)
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        size += entry.metadata().map_or(0, |data| data.len());
        if size > LARGEST || files.len() >= MOST_FILES {
            return Err(TOO_LARGE.into());
        }
        let data = fs::read(entry.path()).map_err(|error| error.to_string())?;
        let inside = entry.path().strip_prefix(folder).unwrap_or(entry.path());
        files.push((inside.into(), data));
    }
    Ok(files)
}

fn read_zip(file: &Path) -> Result<Loaded> {
    let broken = "Không đọc được file. Hãy chọn thư mục hoặc file .zip chứa SKILL.md.";
    let size = fs::metadata(file).map_err(|_| broken)?.len();
    if size > LARGEST {
        return Err(TOO_LARGE.into());
    }
    let data = fs::read(file).map_err(|_| broken)?;
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|_| broken)?;
    if archive.len() > MOST_FILES {
        return Err(TOO_LARGE.into());
    }
    let (mut files, mut left) = (Vec::new(), LARGEST);
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|_| broken)?;
        // Paths that would leave the folder are not taken.
        let Some(path) = entry.enclosed_name().filter(|_| entry.is_file()) else {
            continue;
        };
        if path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            continue;
        }
        let mut data = Vec::new();
        entry
            .take(left + 1)
            .read_to_end(&mut data)
            .map_err(|_| broken)?;
        left = left.checked_sub(data.len() as u64).ok_or(TOO_LARGE)?;
        files.push((path, data));
    }
    Ok(files)
}

fn slashes(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

/// Reads the settings between the `---` lines. Values may continue on indented lines.
fn parse(id: &str, text: &str, own: bool) -> Option<Skill> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (head, body) = text.strip_prefix("---\n")?.split_once("\n---")?;
    let mut values: Vec<(&str, String)> = Vec::new();
    for line in head.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some((_, value)) = values.last_mut() {
                *value = format!("{value} {}", line.trim()).trim().into();
            }
        } else if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            // Marks of text over several lines.
            let value = if matches!(value, ">" | "|" | ">-" | "|-") {
                ""
            } else {
                value
            };
            values.push((key.trim(), value.into()));
        }
    }
    let get = |wanted: &str| {
        let value = values.iter().find(|(key, _)| *key == wanted)?;
        let value = value.1.trim_matches(['"', '\'']);
        (!value.is_empty()).then(|| value.to_string())
    };
    Some(Skill {
        id: id.into(),
        title: get("title").or_else(|| get("name"))?,
        description: get("description")?,
        role: get("role")
            .filter(|role| role == "ba" || role == "tester")
            .unwrap_or("common".into()),
        example: get("example").map(|text| text + " ").unwrap_or_default(),
        instructions: body.trim_start_matches('-').trim().into(),
        own,
    })
}

/// Letters without accents, digits and hyphens: safe as a folder name everywhere.
fn id_of(title: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let plain = title.to_lowercase().replace('đ', "d");
    let plain: String = plain
        .nfd()
        .filter(|char| !unicode_normalization::char::is_combining_mark(*char))
        .map(|char| {
            if char.is_ascii_alphanumeric() {
                char
            } else {
                '-'
            }
        })
        .collect();
    let words: Vec<_> = plain.split('-').filter(|word| !word.is_empty()).collect();
    let id: String = words.join("-").chars().take(60).collect();
    if id.is_empty() {
        "skill".into()
    } else {
        format!("{id}{}", if RESERVED.contains(&&*id) { "-1" } else { "" })
    }
}

/// Windows does not allow folders with these names.
const RESERVED: [&str; 6] = ["con", "nul", "aux", "prn", "com1", "lpt1"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_skills_are_complete() {
        let folder = tempfile::tempdir().unwrap();
        let skills = Skills::new(folder.path().into()).list();
        assert_eq!(skills.len(), BUILT_IN.len());
        for skill in skills {
            assert!(
                !skill.example.is_empty() && skill.instructions.starts_with("# "),
                "{skill:?}"
            );
        }
    }

    #[test]
    fn skills_can_be_saved_installed_and_removed() {
        let folder = tempfile::tempdir().unwrap();
        let skills = Skills::new(folder.path().join("skills"));
        let saved = skills
            .save("SRS mẫu Công ty Đỏ", "Khi viết SRS\ncho Đỏ", "# Cách viết")
            .unwrap();
        assert_eq!(
            (&saved.id[..], &saved.description[..]),
            ("srs-mau-cong-ty-do", "Khi viết SRS cho Đỏ")
        );

        // A plugin holds several skills, some with more files.
        let plugin = folder.path().join("plugin/skills");
        for (path, text) in [
            (
                "srs/SKILL.md",
                "---\nname: srs\ndescription: >\n  Của tôi\n---\n# A",
            ),
            ("srs/examples/a.md", "Ví dụ"),
            ("other/SKILL.md", "no settings"),
        ] {
            fs::create_dir_all(plugin.join(path).parent().unwrap()).unwrap();
            fs::write(plugin.join(path), text).unwrap();
        }
        assert_eq!(
            skills.install(&folder.path().join("plugin")).unwrap(),
            ["srs"]
        );
        let own = skills.load("srs").unwrap();
        assert!(own.own && own.description == "Của tôi");
        assert!(
            skills
                .instructions("srs")
                .unwrap()
                .ends_with("examples/a.md")
        );
        assert_eq!(skills.read("srs", "examples/a.md").unwrap(), "Ví dụ");
        assert!(
            skills
                .read("srs", "../srs-mau-cong-ty-do/SKILL.md")
                .is_err()
        );
        // Someone else can use it too.
        let file = folder.path().join("shared.zip");
        fs::write(&file, skills.export("srs").unwrap()).unwrap();
        let theirs = Skills::new(folder.path().join("theirs"));
        assert_eq!(theirs.install(&file).unwrap(), ["srs"]);
        assert_eq!(theirs.load("srs"), skills.load("srs"));
        assert_eq!(theirs.read("srs", "examples/a.md").unwrap(), "Ví dụ");
        assert!(skills.export("test-cases").unwrap().starts_with(b"PK"));
        skills.delete("srs").unwrap();
        assert!(!skills.load("srs").unwrap().own);
        assert!(skills.delete("srs").is_err());
    }

    #[test]
    fn archives_cannot_write_outside_their_folder() {
        use std::io::Write as _;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("My Skill.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
        for (name, text) in [
            ("SKILL.md", "---\nname: Mine\ndescription: d\n---\nx"),
            ("../../evil.txt", "x"),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let skills = Skills::new(folder.path().join("a/skills"));
        assert_eq!(skills.install(&file).unwrap(), ["Mine"]);
        assert_eq!(skills.load("my-skill").unwrap().instructions, "x");
        assert!(
            !folder.path().join("evil.txt").exists() && !folder.path().join("a/evil.txt").exists()
        );
    }
}
