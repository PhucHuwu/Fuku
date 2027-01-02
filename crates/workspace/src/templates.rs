//! Word, Excel and PowerPoint files of a company. Documents are written into them.

use std::{
    fs, io, iter,
    path::{Path, PathBuf},
};

use fuku_template::{
    casebook::Casebook,
    house::{Choices, House},
    stage::Stage,
};
use serde::Serialize;

use crate::{
    Result,
    files::{fold, not_in_names, whole},
};

const ENDS: [&str; 4] = [".docx", ".dotx", ".docm", ".dotm"];
const SHEETS: [&str; 3] = [".xlsx", ".xltx", ".xlsm"];
const DECKS: [&str; 4] = [".pptx", ".potx", ".pptm", ".potm"];

/// A Word, Excel or PowerPoint file of a company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Template {
    /// With its ending.
    pub name: String,
    /// What the user has corrected in how Fuku reads it.
    pub choices: Choices,
}

/// A folder with such files.
pub struct Templates {
    folder: PathBuf,
}

/// Whether a name can be that of a template. It becomes a part of a path.
pub(crate) fn is_template(name: &str) -> bool {
    let known = |end: &&str| name.to_lowercase().ends_with(*end) && name.len() > end.len();
    ENDS.iter().chain(&SHEETS).chain(&DECKS).any(known) && !name.contains(not_in_names)
}

pub(crate) fn is_workbook(name: &str) -> bool {
    let name = name.to_lowercase();
    SHEETS.iter().any(|end| name.ends_with(end))
}

pub(crate) fn is_deck(name: &str) -> bool {
    let name = name.to_lowercase();
    DECKS.iter().any(|end| name.ends_with(end))
}

/// Whether a file shows how a document is to look. PDF files follow those of Word.
pub(crate) fn suits(template: &str, document: &str) -> bool {
    let kind = |name: &str| (is_workbook(name), is_deck(name));
    kind(template) == kind(document)
}

/// Whether Fuku can write documents into such a file.
pub(crate) fn check(name: &str) -> Result<()> {
    if is_template(name) {
        return Ok(());
    }
    Err("File mẫu phải là file Word (.docx, .dotx), Excel (.xlsx, .xltx) hoặc PowerPoint (.pptx, .potx).".into())
}

/// Opening it first tells right away when a file is of no use.
pub(crate) fn opens(name: &str, data: &[u8]) -> Result<()> {
    let opened = if is_workbook(name) {
        Casebook::open(data).map(drop)
    } else if is_deck(name) {
        Stage::open(data, &Choices::default()).map(drop)
    } else {
        House::open(data, &Choices::default()).map(drop)
    };
    opened.map_err(|error| error.to_string())
}

/// The name for a file in some folders where another one can already have its own.
pub(crate) fn free_name(name: &str, data: &[u8], places: &[&Templates]) -> String {
    let (stem, end) = name.rsplit_once('.').expect("templates have an ending");
    let others = (2..).map(|number| format!("{stem} ({number}).{end}"));
    let mut names = iter::once(name.to_string()).chain(others);
    let fits = |name: &String| {
        let mut known = places.iter().filter_map(|place| place.read(name));
        known.all(|known| known == data)
    };
    names.find(fits).expect("there is always another number")
}

impl Templates {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn list(&self) -> Vec<Template> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
        let mut names: Vec<String> = names.filter(|name| is_template(name)).collect();
        names.sort_by_key(|name| fold(name));
        let template = |name: String| Template {
            choices: self.choices(&name),
            name,
        };
        names.into_iter().map(template).collect()
    }

    /// Copies a file, and returns the name that it has here.
    pub fn add(&self, file: &Path) -> Result<String> {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        check(&name)?;
        let data = whole(file)?;
        opens(&name, &data)?;
        let name = free_name(&name, &data, &[self]);
        if self.read(&name).is_none() {
            self.put(&name, &data, &Choices::default())?;
        }
        Ok(name)
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        if self.read(name).is_none() {
            return Ok(());
        }
        let remove = || {
            fs::remove_file(self.folder.join(name))?;
            match fs::remove_file(self.about(name)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        };
        remove().map_err(|error| format!("Không xóa được file mẫu: {error}"))
    }

    pub(crate) fn read(&self, name: &str) -> Option<Vec<u8>> {
        let file = is_template(name).then(|| self.folder.join(name))?;
        fs::read(file).ok()
    }

    pub(crate) fn choices(&self, name: &str) -> Choices {
        let data = fs::read(self.about(name)).ok();
        let choices = data.and_then(|data| serde_json::from_slice(&data).ok());
        choices.unwrap_or_default()
    }

    pub(crate) fn put(&self, name: &str, data: &[u8], choices: &Choices) -> Result<()> {
        let put = || -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            if self.read(name).as_deref() != Some(data) {
                fs::write(self.folder.join(name), data)?;
            }
            fs::write(self.about(name), serde_json::to_vec(choices)?)
        };
        put().map_err(|error| format!("Không lưu được file mẫu: {error}"))
    }

    fn about(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.json"))
    }
}

#[cfg(test)]
mod tests {
    use fuku_template::house::Choice;

    use super::*;
    use crate::word::{Look, write};

    fn word(text: &str) -> Vec<u8> {
        let folder = tempfile::tempdir().unwrap();
        let files = crate::Files::open(folder.path()).unwrap();
        write(text, &files, &Look::default()).unwrap()
    }

    fn names(templates: &Templates) -> Vec<String> {
        templates.list().into_iter().map(|one| one.name).collect()
    }

    #[test]
    fn files_are_added_once() {
        let folder = tempfile::tempdir().unwrap();
        let templates = Templates::new(folder.path().join("templates"));
        assert!(templates.list().is_empty(), "there is no folder yet");
        let file = folder.path().join("Mẫu SRS.docx");
        fs::write(&file, word("# Một\n\n## Hai\n")).unwrap();
        assert_eq!(templates.add(&file).unwrap(), "Mẫu SRS.docx");
        assert_eq!(templates.add(&file).unwrap(), "Mẫu SRS.docx");
        assert_eq!(names(&templates), ["Mẫu SRS.docx"]);
        fs::write(&file, word("# Ba\n\n## Bốn\n")).unwrap();
        assert_eq!(templates.add(&file).unwrap(), "Mẫu SRS (2).docx");
        assert_eq!(names(&templates), ["Mẫu SRS (2).docx", "Mẫu SRS.docx"]);

        templates.delete("Mẫu SRS.docx").unwrap();
        assert_eq!(names(&templates), ["Mẫu SRS (2).docx"]);
        templates.delete("Mẫu SRS.docx").unwrap();
    }

    #[test]
    fn what_the_user_says_about_a_file_stays_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let templates = Templates::new(folder.path().into());
        let choices = Choices {
            texts: [("p1".to_string(), Choice::Keep)].into(),
            ..Choices::default()
        };
        templates.put("a.docx", b"data", &choices).unwrap();
        assert_eq!(templates.choices("a.docx"), choices);
        assert_eq!(templates.read("a.docx").unwrap(), b"data");
        assert_eq!(templates.choices("b.docx"), Choices::default());
    }

    #[test]
    fn only_files_that_open_are_taken() {
        let folder = tempfile::tempdir().unwrap();
        let templates = Templates::new(folder.path().join("templates"));
        let add = |name: &str| {
            let file = folder.path().join(name);
            fs::write(&file, "no archive").unwrap();
            templates.add(&file).unwrap_err()
        };
        assert!(add("a.pdf").contains(".docx"));
        assert!(!add("a.xlsx").is_empty());
        assert!(!add("a.docx").is_empty());
        assert!(templates.list().is_empty());
    }

    #[test]
    fn names_stay_in_the_folder() {
        assert!(is_template("Mẫu SRS.docx") && is_template("form.DOTX"));
        for name in [
            ".docx",
            "../a.docx",
            "a/b.docx",
            "a\\b.docx",
            "a.docx.json",
            "a.pdf",
        ] {
            assert!(!is_template(name), "{name}");
        }
    }
}
