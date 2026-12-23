//! What the user wants in every project, and what the answers have taken.

use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write as _},
    path::Path,
    time::UNIX_EPOCH,
};

use fuku_engine::{Effort, Usage};
use serde::{Deserialize, Serialize};

const FILE: &str = "preferences.json";
const USAGE: &str = "usage.jsonl";
/// The user interface shows no more than this.
const SHOWN: u64 = 31 * 24 * 60 * 60;
const LONGEST: usize = 5000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Nothing leaves the choice to the engine.
    pub effort: Option<Effort>,
    pub about: About,
    /// Whether a long conversation is summed up before the model runs out of room.
    pub compact: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            effort: None,
            about: About::default(),
            compact: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    pub name: String,
    pub role: String,
    pub organisation: String,
    /// How the user likes documents and answers.
    pub wishes: String,
}

impl Preferences {
    pub fn load(folder: &Path) -> Self {
        let data = fs::read(folder.join(FILE)).unwrap_or_default();
        serde_json::from_slice(&data).unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        if self.about.text().chars().count() > LONGEST {
            return Err(format!("Phần giới thiệu dài quá {LONGEST} chữ."));
        }
        let data = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(folder.join(FILE), data))
            .map_err(|error| format!("Không lưu được cài đặt: {error}"))
    }
}

impl About {
    /// As the agent reads it.
    pub fn text(&self) -> String {
        let lines = [
            ("Tên", &self.name),
            ("Vai trò", &self.role),
            ("Tổ chức", &self.organisation),
            ("Mong muốn", &self.wishes),
        ];
        let told = lines.iter().filter(|(_, text)| !text.trim().is_empty());
        let told: Vec<_> = told
            .map(|(what, text)| format!("{what}: {}", text.trim()))
            .collect();
        told.join("\n")
    }
}

/// What one answer has taken, in tokens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Taken {
    /// Seconds since 1970.
    pub time: u64,
    pub input: u64,
    pub output: u64,
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs())
}

/// A missing entry harms nobody, so problems are not reported.
pub fn note(folder: &Path, usage: &Usage) {
    let taken = Taken {
        time: now(),
        input: usage.input,
        output: usage.output,
    };
    let Ok(line) = serde_json::to_string(&taken) else {
        return;
    };
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(USAGE));
    let _ = file.and_then(|mut file| writeln!(file, "{line}"));
}

pub fn forget_taken(folder: &Path) -> Result<(), String> {
    match fs::remove_file(folder.join(USAGE)) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(format!("Không xóa được: {error}"))
        }
        _ => Ok(()),
    }
}

/// The answers of the last weeks, oldest first.
pub fn taken(folder: &Path) -> Vec<Taken> {
    let text = fs::read_to_string(folder.join(USAGE)).unwrap_or_default();
    let since = now().saturating_sub(SHOWN);
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|taken: &Taken| taken.time >= since)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Preferences::load(folder.path()), Preferences::default());
        let mut preferences = Preferences {
            effort: Some(Effort::High),
            about: About {
                name: "Lan".into(),
                wishes: " Viết ngắn ".into(),
                ..About::default()
            },
            compact: false,
        };
        preferences.save(folder.path()).unwrap();
        assert_eq!(Preferences::load(folder.path()), preferences);
        assert_eq!(preferences.about.text(), "Tên: Lan\nMong muốn: Viết ngắn");
        preferences.about.wishes = "x".repeat(LONGEST);
        assert!(preferences.save(folder.path()).is_err());
    }

    #[test]
    fn old_answers_are_not_shown() {
        let folder = tempfile::tempdir().unwrap();
        let old = "{\"time\":1,\"input\":1,\"output\":1}\nbroken\n";
        fs::write(folder.path().join(USAGE), old).unwrap();
        let usage = Usage {
            input: 20,
            output: 5,
            ..Usage::default()
        };
        note(folder.path(), &usage);
        let taken = taken(folder.path());
        assert_eq!((taken.len(), taken[0].input, taken[0].output), (1, 20, 5));
        forget_taken(folder.path()).unwrap();
        forget_taken(folder.path()).unwrap();
        assert_eq!(super::taken(folder.path()), []);
    }
}
