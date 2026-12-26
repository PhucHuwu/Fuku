//! What the user wants in every project, and what the answers have taken.

use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write as _},
    path::Path,
    time::UNIX_EPOCH,
};

use fuku_engine::{Context, Effort};
use fuku_workspace::{Look, Spent, User};
use serde::{Deserialize, Serialize};

const FILE: &str = "preferences.json";
const USAGE: &str = "usage.jsonl";
/// The user interface shows no more than this.
const SHOWN: u64 = 366 * 24 * 60 * 60;
const LONGEST: usize = 5000;
const LONGEST_HEADER: usize = 120;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Of the interface. The agent talks to the user in it.
    pub language: Language,
    /// Nothing leaves the choice to the engine.
    pub effort: Option<Effort>,
    pub about: About,
    /// Whether a long conversation is summed up before the model runs out of room.
    pub compact: bool,
    /// How full the model's memory is then, in percent.
    pub compact_at: u64,
    pub length: Length,
    pub doubt: Doubt,
    /// Whether the agent ends each piece of work by checking the document.
    pub check: bool,
    /// Whether the user sees the outline of a long document before it is written.
    pub outline: bool,
    /// Whether the computer stays awake while the agent works.
    pub awake: bool,
    /// Files and folders that no agent may see, in any project.
    pub private: Vec<String>,
    /// How exported Word files look.
    pub word: Look,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Vi,
    En,
}

/// How much the agent says in the chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Length {
    Short,
    #[default]
    Usual,
    Long,
}

/// What the agent does when something is not clear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Doubt {
    Ask,
    #[default]
    Usual,
    Assume,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::default(),
            effort: None,
            about: About::default(),
            compact: true,
            compact_at: 80,
            length: Length::default(),
            doubt: Doubt::default(),
            check: false,
            outline: false,
            awake: true,
            private: Vec::new(),
            word: Look::default(),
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
        if self.word.header.chars().count() > LONGEST_HEADER {
            return Err(format!("Dòng đầu trang dài quá {LONGEST_HEADER} chữ."));
        }
        let data = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(folder.join(FILE), data))
            .map_err(|error| format!("Không lưu được cài đặt: {error}"))
    }

    /// From here on it is better to sum up than to wait until something is cut off.
    pub fn is_nearly_full(&self, context: Context) -> bool {
        let at = self.compact_at.clamp(30, 95);
        context
            .size
            .is_some_and(|size| context.used * 100 >= size * at)
    }

    /// What the agent has to know in every project.
    pub fn user(&self) -> User {
        let length = match self.length {
            Length::Short => {
                "- Keep answers in the chat very short: at most 3 sentences, only the result and what has to be confirmed."
            }
            Length::Usual => "",
            Length::Long => {
                "- Give detailed answers in the chat: what you did, which sources it is based on, why you chose this way, and what to do next."
            }
        };
        let doubt = match self.doubt {
            Doubt::Ask => {
                "- If anything is unclear, even a small point, ask with ask_user before you write. Do not assume."
            }
            Doubt::Usual => "",
            Doubt::Assume => {
                "- Do not stop to ask. Where something is unclear, take the most sensible option, mark it \"(Giả định, cần xác nhận)\" in the document and list the assumptions in your answer."
            }
        };
        let check = if self.check {
            "- After you write or change any document, run check_document on it and fix the errors before you say that it is done."
        } else {
            ""
        };
        let outline = if self.outline {
            "- Before you write a new document of 4 or more sections, let the user approve an outline with propose_outline."
        } else {
            ""
        };
        let language = match self.language {
            Language::Vi => "",
            Language::En => {
                "- The user has the interface in English. Everything that you tell them is in English: answers in the chat, questions and options of ask_user, steps of the plan, comments, names and summaries of skills. Content and names of documents, and outlines, are still in Vietnamese unless they ask for another language."
            }
        };
        let rules = [language, length, doubt, outline, check].into_iter();
        let rules: Vec<&str> = rules.filter(|rule| !rule.is_empty()).collect();
        User {
            about: self.about.text(),
            rules: rules.join("\n"),
        }
    }
}

impl About {
    /// As the agent reads it.
    pub fn text(&self) -> String {
        let lines = [
            ("Name", &self.name),
            ("Role", &self.role),
            ("Organisation", &self.organisation),
            ("Wishes", &self.wishes),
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
    /// Name of its folder. Earlier versions did not keep this.
    #[serde(default)]
    pub project: String,
    #[serde(flatten)]
    pub spent: Spent,
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs())
}

/// A missing entry harms nobody, so problems are not reported.
pub fn note(folder: &Path, project: &str, spent: &Spent) {
    let taken = Taken {
        time: now(),
        project: project.into(),
        spent: spent.clone(),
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
            ..Preferences::default()
        };
        preferences.save(folder.path()).unwrap();
        assert_eq!(Preferences::load(folder.path()), preferences);
        assert_eq!(preferences.about.text(), "Name: Lan\nWishes: Viết ngắn");
        preferences.about.wishes = "x".repeat(LONGEST);
        assert!(preferences.save(folder.path()).is_err());
    }

    #[test]
    fn choices_become_rules_for_the_agent() {
        let mut preferences = Preferences::default();
        assert_eq!(preferences.user().rules, "");
        preferences.length = Length::Short;
        preferences.doubt = Doubt::Assume;
        preferences.check = true;
        preferences.outline = true;
        let rules = preferences.user().rules;
        assert_eq!(rules.lines().count(), 4);
        assert!(rules.contains("Do not stop to ask"));
        preferences.language = Language::En;
        let rules = preferences.user().rules;
        assert!(rules.starts_with("- The user has the interface in English."));
        let context = |used, size| Context { used, size };
        assert!(preferences.is_nearly_full(context(80, Some(100))));
        assert!(!preferences.is_nearly_full(context(79, Some(100))));
        assert!(!preferences.is_nearly_full(context(1_000_000, None)));
        preferences.compact_at = 60;
        assert!(preferences.is_nearly_full(context(60, Some(100))));
    }

    #[test]
    fn old_answers_are_not_shown() {
        let folder = tempfile::tempdir().unwrap();
        let old = "{\"time\":1,\"input\":1,\"output\":1}\nbroken\n";
        let recent = format!("{{\"time\":{},\"input\":7,\"output\":2}}\n", now() - 60);
        fs::write(folder.path().join(USAGE), old.to_string() + &recent).unwrap();
        let spent = Spent {
            model: "opus".into(),
            input: 20,
            cached: 15,
            output: 5,
            ..Spent::default()
        };
        note(folder.path(), "Phòng khám", &spent);
        let taken = taken(folder.path());
        assert_eq!(taken.len(), 2);
        // Kept by an earlier version.
        assert_eq!((taken[0].spent.input, &taken[0].spent.model[..]), (7, ""));
        assert_eq!(
            (&taken[1].project[..], &taken[1].spent),
            ("Phòng khám", &spent)
        );
        forget_taken(folder.path()).unwrap();
        forget_taken(folder.path()).unwrap();
        assert_eq!(super::taken(folder.path()), []);
    }
}
