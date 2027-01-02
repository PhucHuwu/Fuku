//! Skills: instructions for one kind of document each, in the common SKILL.md format.
//! Some come with Fuku. The user can add more, or let the agent write one from a sample document.

use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Read as _},
    path::{Component, Path, PathBuf},
};

use serde::Serialize;
use walkdir::WalkDir;
use zip::ZipArchive;

use crate::{Result, documents::KINDS, packed::packed};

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
    built_in!("solution-design"),
    built_in!("api-spec"),
    built_in!("code-to-spec"),
    built_in!("review-requirements"),
    built_in!("review-document"),
    built_in!("find-contradictions"),
    built_in!("answer-feedback"),
    built_in!("test-plan"),
    built_in!("test-cases"),
    built_in!("test-data"),
    built_in!("api-tests"),
    built_in!("traceability"),
    built_in!("regression-tests"),
    built_in!("bug-report"),
    built_in!("test-report"),
    built_in!("meeting-minutes"),
    built_in!("user-guide"),
    built_in!("slides"),
    built_in!("learn-sample"),
];

pub struct Skills {
    folder: PathBuf,
    /// Skills that are switched off in a project.
    hidden: HashSet<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Skill {
    pub id: String,
    pub title: String,
    /// Tells the agent what the skill does and when to use it. In English for the skills of Fuku.
    pub description: String,
    /// Tells the user what the skill does.
    pub summary: String,
    /// `ba`, `tester` or `common`.
    pub role: String,
    /// Start of a message that uses the skill.
    pub example: String,
    /// Names of the files that it can make, the usual one first.
    pub output: Vec<String>,
    pub instructions: String,
    /// Whether the user added it.
    pub own: bool,
    /// The page that it was taken from.
    pub source: Option<String>,
}

/// Files of skills or plugins, with their paths.
pub type Loaded = Vec<(PathBuf, Vec<u8>)>;

impl Skills {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            hidden: HashSet::new(),
        }
    }

    /// The same skills without the ones that are switched off.
    pub fn without(&self, hidden: HashSet<String>) -> Self {
        let folder = self.folder.clone();
        Self { folder, hidden }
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
        skills.retain(|skill| !self.hidden.contains(&skill.id));
        skills
    }

    pub fn load(&self, id: &str) -> Result<Skill> {
        let found = self.list().into_iter().find(|skill| skill.id == id);
        found.ok_or_else(|| format!("Không có skill \"{id}\"."))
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
            text += "\n\nFiles of the skill, to read with use_skill and file:\n";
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
            return Err(format!("Skill này không có file \"{file}\"."));
        }
        let data = fs::read(self.folder.join(id).join(file)).map_err(|error| error.to_string())?;
        let reading = crate::reading::read(file, &data).map_err(|error| error.to_string())?;
        let lines: Vec<_> = reading
            .passages
            .into_iter()
            .map(|passage| passage.line())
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
                files.push((
                    format!("{id}/{file}"),
                    data.map_err(|error| failed(&error))?,
                ));
            }
        } else if let Some((_, text)) = built_in {
            files.push((format!("{id}/{MAIN}"), text.as_bytes().into()));
        }
        packed(&files).map_err(|error| failed(&error))
    }

    pub fn save(
        &self,
        title: &str,
        summary: &str,
        description: &str,
        output: &str,
        instructions: &str,
    ) -> Result<Skill> {
        let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let [title, summary, description, output] = [title, summary, description, output].map(line);
        if title.is_empty() || description.is_empty() || instructions.trim().is_empty() {
            return Err("Skill cần có tên, mô tả và hướng dẫn.".into());
        }
        let id = id_of(&title);
        let more = |name: &str, value: &str| match value {
            "" => String::new(),
            _ => format!("{name}: {value}\n"),
        };
        let more = more("summary", &summary) + &more("output", &output);
        let text = format!(
            "---\nname: {id}\ntitle: {title}\ndescription: {description}\n{more}---\n\n{}\n",
            instructions.trim()
        );
        self.put(&id, &text)?;
        self.load(&id)
    }

    /// Adds a skill that is one text.
    pub fn put(&self, id: &str, text: &str) -> Result<()> {
        let folder = self.folder.join(id_of(id));
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(MAIN), text))
            .map_err(|error| format!("Không lưu được skill: {error}"))
    }

    /// Adds the skills among some files. The one at the top is called `name_at_top`. Returns their ids.
    pub fn install(&self, files: &Loaded, name_at_top: &str) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        for (path, data) in files {
            if path.file_name().is_none_or(|name| name != MAIN) {
                continue;
            }
            let root = path.parent().unwrap_or(Path::new(""));
            let name = root.file_name().map(|name| name.to_string_lossy());
            let name = name.unwrap_or(name_at_top.into());
            let text = String::from_utf8_lossy(data);
            let Some(skill) = parse(&id_of(&name), &text, true) else {
                continue;
            };
            let folder = self.folder.join(&skill.id);
            let _ = fs::remove_dir_all(&folder);
            for (path, data) in files {
                let Ok(inside) = path.strip_prefix(root) else {
                    continue;
                };
                let file = folder.join(inside);
                fs::create_dir_all(file.parent().unwrap_or(&folder))
                    .and_then(|()| fs::write(&file, data))
                    .map_err(|error| format!("Không lưu được skill: {error}"))?;
            }
            ids.push(skill.id);
        }
        Ok(ids)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let skill = self.load(id)?;
        if !skill.own {
            return Err("Đây là skill có sẵn của Fuku nên không xóa được.".into());
        }
        fs::remove_dir_all(self.folder.join(id)).map_err(|error| format!("Không xóa được: {error}"))
    }
}

const TOO_LARGE: &str = "Bộ skill quá lớn (tối đa 500 file, 20 MB).";

/// Files that say what a plugin is, although their names begin like hidden ones.
const TELLING: [&str; 2] = [".claude-plugin", ".mcp.json"];

/// Reads a folder or a zip file that has skills or a plugin in it.
pub fn read_bundle(from: &Path) -> Result<Loaded> {
    if from.is_dir() {
        read_folder(from)
    } else {
        let size = fs::metadata(from).map_err(|_| BROKEN)?.len();
        if size > LARGEST {
            return Err(TOO_LARGE.into());
        }
        unzip(fs::read(from).map_err(|_| BROKEN)?, Path::new(""))
    }
}

fn read_folder(folder: &Path) -> Result<Loaded> {
    let (mut files, mut size) = (Vec::new(), 0);
    let visible = |entry: &walkdir::DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() == 0 || !name.starts_with('.') || TELLING.contains(&&*name)
    };
    for entry in WalkDir::new(folder)
        .sort_by_file_name()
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

const BROKEN: &str = "Không đọc được file. Hãy chọn thư mục hoặc file .zip chứa SKILL.md.";

/// The files of an archive that lie in `folder`, with paths that begin there.
pub fn unzip(data: Vec<u8>, folder: &Path) -> Result<Loaded> {
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|_| BROKEN)?;
    let (mut files, mut left) = (Vec::new(), LARGEST);
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|_| BROKEN)?;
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
        let Ok(path) = path.strip_prefix(folder).map(PathBuf::from) else {
            continue;
        };
        if files.len() >= MOST_FILES {
            return Err(TOO_LARGE.into());
        }
        let mut data = Vec::new();
        entry
            .take(left + 1)
            .read_to_end(&mut data)
            .map_err(|_| BROKEN)?;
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
    let description = get("description")?;
    Some(Skill {
        id: id.into(),
        title: get("title").or_else(|| get("name"))?,
        // Skills that were written for other programs have only one text.
        summary: get("summary").unwrap_or_else(|| description.clone()),
        description,
        role: get("role")
            .filter(|role| role == "ba" || role == "tester")
            .unwrap_or("common".into()),
        example: get("example").map(|text| text + " ").unwrap_or_default(),
        output: get("output").map(|names| files(&names)).unwrap_or_default(),
        instructions: body.trim_start_matches('-').trim().into(),
        own,
        source: get("source").filter(|page| page.starts_with("https://")),
    })
}

/// The names that belong to documents which Fuku can make.
fn files(names: &str) -> Vec<String> {
    let names = names.split(',').map(str::trim);
    let known = names.filter(|name| {
        let name = name.to_lowercase();
        KINDS
            .iter()
            .any(|kind| name.ends_with(kind) && name != *kind)
    });
    known.map(str::to_string).collect()
}

/// Letters without accents, digits and hyphens: safe as a folder name everywhere.
pub fn id_of(title: &str) -> String {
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

/// Whether a text is in English but for what stands in quotes.
#[cfg(test)]
pub(crate) fn in_english(text: &str) -> bool {
    let outside = text.split('"').step_by(2);
    !text.is_empty()
        && outside
            .into_iter()
            .all(|part| !part.contains(is_vietnamese))
}

#[cfg(test)]
fn is_vietnamese(char: char) -> bool {
    matches!(char, 'À'..='ỹ') && !matches!(char, '×' | '÷')
}

#[cfg(test)]
mod tests {
    use super::*;
    use fuku_diagram::{Diagram, KINDS};

    fn install(skills: &Skills, from: &Path) -> Vec<String> {
        let name = from.file_stem().unwrap().to_string_lossy();
        skills.install(&read_bundle(from).unwrap(), &name).unwrap()
    }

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
            // The agent reads English, the user the language of the interface.
            assert!(
                in_english(&skill.description) && skill.summary != skill.description,
                "{skill:?}"
            );
            for name in &skill.output {
                let end = &name[name.rfind('.').unwrap()..];
                let named = format!("{end}`");
                assert!(skill.instructions.contains(&named), "{}: {name}", skill.id);
            }
        }
    }

    /// The AI copies what it is shown, mistakes too.
    #[test]
    fn pictures_that_the_ai_is_shown_can_be_drawn() {
        let folder = tempfile::tempdir().unwrap();
        let skills = Skills::new(folder.path().into()).list();
        let mut texts: Vec<_> = skills
            .into_iter()
            .map(|skill| (skill.id, skill.instructions))
            .collect();
        texts.push(("role".into(), crate::agent::ROLE.into()));
        let mut shown = HashSet::new();
        for (id, text) in texts {
            for block in text.split("\n```").skip(1).step_by(2) {
                let (kind, text) = block.split_once('\n').unwrap_or((block, ""));
                if !KINDS.contains(&kind) {
                    continue;
                }
                shown.insert(kind.to_string());
                let drawn = Diagram::parse(kind, text)
                    .unwrap_or_else(|error| panic!("{id} – {kind}: {error}"));
                assert_eq!(drawn.problems(), [""; 0], "{id} – {kind}");
            }
        }
        assert_eq!(shown, KINDS.map(String::from).into());
    }

    #[test]
    fn skills_can_be_saved_installed_and_removed() {
        let folder = tempfile::tempdir().unwrap();
        let skills = Skills::new(folder.path().join("skills"));
        let saved = skills
            .save(
                "SRS mẫu Công ty Đỏ",
                "Viết SRS theo mẫu",
                "Use it for an SRS\nof Đỏ",
                "SRS Đỏ.docx, không phải file, .xlsx",
                "# Cách viết",
            )
            .unwrap();
        assert_eq!(
            (&saved.id[..], &saved.description[..], &saved.summary[..]),
            (
                "srs-mau-cong-ty-do",
                "Use it for an SRS of Đỏ",
                "Viết SRS theo mẫu"
            )
        );
        assert_eq!(saved.output, ["SRS Đỏ.docx"]);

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
        assert_eq!(install(&skills, &folder.path().join("plugin")), ["srs"]);
        let own = skills.load("srs").unwrap();
        assert!(own.own && own.description == "Của tôi" && own.summary == "Của tôi");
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
        assert_eq!(install(&theirs, &file), ["srs"]);
        assert_eq!(theirs.load("srs"), skills.load("srs"));
        assert_eq!(theirs.read("srs", "examples/a.md").unwrap(), "Ví dụ");
        assert!(skills.export("test-cases").unwrap().starts_with(b"PK"));
        // One that is switched off is not there at all.
        let fewer = skills.without(["srs".into()].into());
        assert!(fewer.load("srs").is_err() && fewer.load("test-cases").is_ok());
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
        assert_eq!(install(&skills, &file), ["my-skill"]);
        assert_eq!(skills.load("my-skill").unwrap().instructions, "x");
        assert!(
            !folder.path().join("evil.txt").exists() && !folder.path().join("a/evil.txt").exists()
        );
    }
}
