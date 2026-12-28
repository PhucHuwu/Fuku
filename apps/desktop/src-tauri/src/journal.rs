//! What Fuku writes down about its own work, for whoever looks for the cause of a problem. It stays on this computer.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex, PoisonError},
};

use log::{Level, LevelFilter, Log, Metadata, Record};
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};

const FOLDER: &str = "log";
const FILE: &str = "fuku.jsonl";
/// The file before this one.
const OLD: &str = "fuku.old.jsonl";
/// A file with more bytes is put aside, and the one before is given up.
const LARGEST: u64 = 2_000_000;
/// Longer texts are cut, in letters.
const LONGEST: usize = 8000;
/// The user interface shows no more lines than this.
const SHOWN: usize = 3000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Seconds since 1970, with the milliseconds.
    pub time: f64,
    pub level: Level,
    /// The part of Fuku that says it.
    pub from: String,
    pub text: String,
}

struct Book {
    file: Mutex<Option<(PathBuf, File)>>,
}

static BOOK: Book = Book {
    file: Mutex::new(None),
};

pub fn folder(data: &Path) -> PathBuf {
    data.join(FOLDER)
}

/// Starts to write. Fuku also works when that is not possible.
pub fn begin(data: &Path, version: &str) {
    let folder = folder(data);
    let open = || {
        fs::create_dir_all(&folder)?;
        open(&folder.join(FILE))
    };
    if let Ok(file) = open() {
        *BOOK.file.lock().unwrap_or_else(PoisonError::into_inner) = Some((folder, file));
    }
    if log::set_logger(&BOOK).is_ok() {
        set_detailed(false);
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            log::error!("{panic}");
            usual(panic);
        }));
    }
    log::info!(
        "Fuku {version} starts on {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

/// Whether also every small step is written down.
pub fn set_detailed(on: bool) {
    log::set_max_level(if on {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    });
}

/// The last lines, the oldest first.
pub fn lines(data: &Path) -> Vec<Line> {
    log::logger().flush();
    let read = |name| fs::read_to_string(folder(data).join(name)).unwrap_or_default();
    let all = read(OLD) + &read(FILE);
    let mut lines: Vec<Line> = all
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str(line).ok())
        .take(SHOWN)
        .collect();
    lines.reverse();
    lines
}

/// Empties the log.
pub fn clear(data: &Path) -> io::Result<()> {
    let _book = BOOK.file.lock().unwrap_or_else(PoisonError::into_inner);
    // Windows does not let the file for appending do this.
    for name in [FILE, OLD] {
        let path = folder(data).join(name);
        if path.is_file() {
            File::create(path)?;
        }
    }
    Ok(())
}

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

/// Keys never belong into a file that people send to each other.
fn without_keys(text: &str) -> String {
    static KEY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"(?i)\b(bearer\s+|(?:api[-_ ]?key|token|secret|password|authorization)["']?\s*[:=]\s*["']?)[^\s"',;&]{6,}"#,
            r"|\b(?:sk|pk|rk|gsk|ghp|gho|xai|ntn|glpat|xox[abp])[-_][\w-]{8,}|\bAIza[\w-]{20,}|\bAQ\.[\w-]{10,}",
        ))
        .unwrap()
    });
    KEY.replace_all(text, |found: &Captures| {
        format!("{}…", found.get(1).map_or("", |name| name.as_str()))
    })
    .into_owned()
}

impl Log for Book {
    fn enabled(&self, about: &Metadata) -> bool {
        // Others only matter when something is wrong.
        about.target().starts_with("fuku") || about.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let text = without_keys(&record.args().to_string());
        let short: String = text.chars().take(LONGEST).collect();
        let line = Line {
            time: std::time::UNIX_EPOCH
                .elapsed()
                .map_or(0.0, |time| time.as_millis() as f64 / 1000.0),
            level: record.level(),
            from: record.target().replace("::", " › "),
            text: short,
        };
        let mut line = serde_json::to_string(&line).unwrap_or_default();
        line.push('\n');
        let mut book = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((folder, file)) = &mut *book else {
            return;
        };
        if file.metadata().is_ok_and(|about| about.len() > LARGEST) {
            // Windows only moves files that nobody has open, so the text is copied.
            let path = folder.join(FILE);
            if fs::copy(&path, folder.join(OLD)).is_ok() {
                let _ = File::create(&path);
            }
        }
        // There is nobody left to tell when this fails.
        let _ = file.write_all(line.as_bytes());
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_left_out() {
        for (text, kept) in [
            ("Bearer abcdef123456 failed", "Bearer … failed"),
            ("api_key: \"abcdef123\"", "api_key: \"…\""),
            ("sk-ant-REDACTED is wrong", "… is wrong"),
            ("AIzaSyA1234567890123456789012 no", "… no"),
            ("tokens: 1234567 used", "tokens: 1234567 used"),
            ("LaTeX stopped at line 12", "LaTeX stopped at line 12"),
        ] {
            assert_eq!(without_keys(text), kept);
        }
    }

    #[test]
    fn lines_can_be_read_again() {
        let data = tempfile::tempdir().unwrap();
        begin(data.path(), "0");
        log::warn!(target: "fuku_latex::compile", "Hai\ndòng");
        log::debug!(target: "fuku_latex::compile", "a small step");
        let all = lines(data.path());
        let last = all.last().unwrap();
        assert_eq!(
            (last.level, &last.from[..], &last.text[..]),
            (Level::Warn, "fuku_latex › compile", "Hai\ndòng")
        );
        clear(data.path()).unwrap();
        assert_eq!(lines(data.path()), []);
    }
}
