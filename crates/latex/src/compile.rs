//! Runs Tectonic, a LaTeX compiler in one file, on text that has been checked.

use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf, absolute},
    process::{Command, ExitStatus, Stdio},
    sync::{LazyLock, Mutex, PoisonError},
    thread::sleep,
    time::{Duration, Instant},
};

use regex::Regex;
use sha2::{Digest, Sha256};

use crate::{Problem, SAMPLE_STYLE, STYLE, Sample, Source, escape};

/// The first time also takes the few seconds in which Tectonic prepares LaTeX itself.
const LONGEST: Duration = Duration::from_secs(120);
/// Name of the text of the agent in the messages of the compiler.
const DOCUMENT: &str = "document.tex";
/// Lines that stick out less than this are hard to see.
const OVERFULL: f32 = 12.0;
/// Where Tectonic puts LaTeX itself, ready to use, inside of its cache.
const FORMATS: &str = "formats";
/// The checksums of those files.
const SUMS: &str = "formats.txt";
/// What Tectonic says when it prepares LaTeX.
const PREPARING: &str = "generating format";

/// The compiler and the packages that come with Fuku.
pub struct Latex {
    program: PathBuf,
    packages: PathBuf,
    /// Where Tectonic keeps what it has prepared.
    cache: PathBuf,
    /// One at a time: they would only slow each other down.
    busy: Mutex<()>,
    /// Where developers find the files of what did not work.
    kept: Mutex<Option<PathBuf>>,
}

/// What one run of the compiler has left behind.
struct Run {
    /// Nothing when it took too long.
    status: Option<ExitStatus>,
    pdf: Vec<u8>,
    messages: String,
    log: String,
}

impl Run {
    fn worked(&self) -> bool {
        self.status.is_some_and(|status| status.success())
    }

    /// Whether the compiler broke down without a word about the document.
    fn crashed(&self) -> bool {
        let silent = !MESSAGE
            .captures_iter(&self.messages)
            .any(|found| &found[1] == "error");
        self.status.is_some_and(|status| !status.success()) && silent && !self.log.contains("\n! ")
    }
}

/// A finished file, and what does not look good in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pdf {
    pub data: Vec<u8>,
    pub remarks: Vec<Problem>,
}

/// What is compiled around the text. It is also what an exported project starts with.
pub fn main_file(source: &Source, end: &str) -> String {
    let (setup, front) = match source.sample {
        Some(_) => ("\\usepackage{sample}\n", "\\input{front.tex}\n"),
        None => (&source.setup[..], ""),
    };
    let behind = source.behind.as_ref().map_or(String::new(), |behind| {
        let ((width, height), words) = (behind.size, escape(&behind.words));
        let first = usize::from(behind.later);
        format!("\\fukubehind{{{first}}}{{{width:.1}bp}}{{{height:.1}bp}}{{{words}}}\n")
    });
    format!(
        "\\documentclass[12pt,a4paper]{{article}}\n\\usepackage{{fuku}}\n{setup}{behind}\\begin{{document}}\n{front}\\input{{{DOCUMENT}}}\n{end}\\end{{document}}\n"
    )
}

/// What lies around the text, by the names of the files.
pub fn style_files(source: &Source) -> Vec<(&str, &[u8])> {
    let mut files: Vec<(&str, &[u8])> = vec![("fuku.sty", STYLE.as_bytes())];
    if let Some(sample) = source.sample.as_deref() {
        let Sample {
            look,
            front,
            pictures,
            ..
        } = sample;
        files.extend([
            ("sample.sty", SAMPLE_STYLE.as_bytes()),
            ("look.tex", look.as_bytes()),
            ("front.tex", front.as_bytes()),
        ]);
        files.extend(pictures.iter().map(|file| (&file.name[..], &file.data[..])));
    }
    let own = source.files.iter();
    files.extend(own.map(|file| (&file.name[..], &file.data[..])));
    files
}

impl Latex {
    /// `engines` holds what `engines/install.mjs` has downloaded.
    pub fn new(engines: &Path, cache: PathBuf) -> Self {
        // The compiler runs in another folder.
        let engines = absolute(engines).unwrap_or_else(|_| engines.into());
        let cache = absolute(&cache).unwrap_or(cache);
        Self {
            program: engines
                .join("tectonic")
                .join(format!("tectonic{}", env::consts::EXE_SUFFIX)),
            packages: engines.join("latex").join("packages.zip"),
            cache,
            busy: Mutex::default(),
            kept: Mutex::default(),
        }
    }

    /// `end` is put after the text, such as the list of sources.
    pub fn compile(&self, source: &Source, end: &str) -> Result<Pdf, Vec<Problem>> {
        let _one = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let failed = |error: io::Error| {
            vec![Problem::new(
                None,
                format!("Không dựng được PDF trên máy này: {error}"),
            )]
        };
        if !self.program.is_file() || !self.packages.is_file() {
            return Err(vec![Problem::new(
                None,
                "Bản Fuku này thiếu bộ dựng PDF. Hãy cài lại Fuku.",
            )]);
        }
        let start = Instant::now();
        let run = self.run(source, end).map_err(failed)?;
        log::info!(
            "PDF of {} letters in {:.1} s: {}",
            source.text.len(),
            start.elapsed().as_secs_f32(),
            run.status
                .map_or("took too long".into(), |status| status.to_string())
        );
        if run.worked() {
            return Ok(Pdf {
                remarks: remarks(&run.messages, &run.log),
                data: run.pdf,
            });
        }
        log::error!("The compiler said:\n{}", last_lines(&run.messages));
        if !run.log.is_empty() {
            log::debug!("The end of its log:\n{}", last_lines(&run.log));
        }
        let problem = match run.status {
            None => Problem::new(
                None,
                "Dựng PDF quá lâu nên Fuku đã dừng. Có thể một vòng lặp hoặc một hình vẽ quá lớn.",
            ),
            Some(status) if run.crashed() => Problem::new(
                None,
                format!(
                    "Bộ dựng PDF bị sập ({status}) dù Fuku đã tự thử lại. Có thể phần mềm khác đã chặn nó, hoặc một hình hay bảng quá phức tạp."
                ),
            ),
            Some(_) => error(&run.messages, &run.log),
        };
        Err(vec![problem])
    }

    /// Keeps the files of documents that do not compile in this folder from now on, for developers.
    pub fn keep_failures(&self, folder: Option<PathBuf>) {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = folder;
    }

    /// Prepares LaTeX anew.
    pub fn renew(&self) -> io::Result<()> {
        let _one = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let source = Source {
            text: "Fuku".into(),
            ..Source::default()
        };
        let run = self.run_anew(&source, "")?;
        if run.worked() {
            return Ok(());
        }
        Err(io::Error::other(last_lines(&run.messages)))
    }

    /// Tries again when it may not be the fault of the document.
    fn run(&self, source: &Source, end: &str) -> io::Result<Run> {
        let first = self.run_once(source, end, &self.cache)?;
        if first.messages.contains(PREPARING) {
            self.remember_formats();
        }
        if first.worked() || first.status.is_none() {
            return Ok(first);
        }
        // LaTeX is kept in one large file. When the computer goes off at the wrong moment, a part of it is lost, and from
        // then on no document works. The messages are misleading or missing.
        if !self.has_good_formats() {
            log::warn!(
                "The prepared LaTeX is damaged or unknown, so it is made again. It said:\n{}",
                last_lines(&first.messages)
            );
            return self.run_anew(source, end);
        }
        if first.crashed() {
            log::warn!(
                "The compiler broke down ({:?}), trying once more",
                first.status
            );
            return self.run_once(source, end, &self.cache);
        }
        Ok(first)
    }

    /// Runs with an empty cache, and takes what that has prepared for the next time.
    fn run_anew(&self, source: &Source, end: &str) -> io::Result<Run> {
        fs::create_dir_all(&self.cache)?;
        let fresh = tempfile::tempdir_in(&self.cache)?;
        let run = self.run_once(source, end, fresh.path())?;
        let own = self.cache.join(FORMATS);
        let take = || -> io::Result<()> {
            fs::create_dir_all(&own)?;
            for file in fs::read_dir(fresh.path().join(FORMATS))? {
                let file = file?;
                fs::rename(file.path(), own.join(file.file_name()))?;
            }
            Ok(())
        };
        match take() {
            Ok(()) => self.remember_formats(),
            Err(error) => log::warn!("The new LaTeX could not be kept: {error}"),
        }
        Ok(run)
    }

    fn sums(&self) -> io::Result<BTreeMap<String, String>> {
        let mut sums = BTreeMap::new();
        for file in fs::read_dir(self.cache.join(FORMATS))? {
            let file = file?;
            let sum = Sha256::digest(fs::read(file.path())?);
            let sum = sum.iter().map(|byte| format!("{byte:02x}")).collect();
            sums.insert(file.file_name().to_string_lossy().into_owned(), sum);
        }
        Ok(sums)
    }

    fn remember_formats(&self) {
        let write = || {
            let lines = self.sums()?.into_iter();
            let lines: Vec<_> = lines.map(|(name, sum)| format!("{sum} {name}\n")).collect();
            fs::write(self.cache.join(SUMS), lines.concat())
        };
        if let Err(error) = write() {
            log::warn!("The checksums of LaTeX could not be written: {error}");
        }
    }

    /// Whether the prepared files are still what they were.
    fn has_good_formats(&self) -> bool {
        let known = fs::read_to_string(self.cache.join(SUMS)).unwrap_or_default();
        let Ok(sums) = self.sums() else { return false };
        let good = |line: &str| {
            let (sum, name) = line.split_once(' ')?;
            Some(sums.get(name)? == sum)
        };
        !known.is_empty() && known.lines().all(|line| good(line) == Some(true))
    }

    fn run_once(&self, source: &Source, end: &str, cache: &Path) -> io::Result<Run> {
        let folder = tempfile::tempdir()?;
        self.fill(folder.path(), source, end)?;
        let status = self.start(folder.path(), cache)?;
        let read = |name: &str| {
            let data = fs::read(folder.path().join(name)).unwrap_or_default();
            String::from_utf8_lossy(&data).into_owned()
        };
        let run = Run {
            status,
            messages: read("messages.txt"),
            log: read("main.log"),
            pdf: match status {
                Some(status) if status.success() => fs::read(folder.path().join("main.pdf"))?,
                _ => Vec::new(),
            },
        };
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(kept), false) = (&*kept, run.worked()) {
            match copy_files(folder.path(), kept) {
                Ok(()) => log::info!("The files of the document are in {}", kept.display()),
                Err(error) => log::warn!("The files of the document could not be kept: {error}"),
            }
        }
        Ok(run)
    }

    fn fill(&self, folder: &Path, source: &Source, end: &str) -> io::Result<()> {
        fs::create_dir_all(&self.cache)?;
        fs::write(folder.join("main.tex"), main_file(source, end))?;
        fs::write(folder.join(DOCUMENT), &source.text)?;
        for (name, data) in style_files(source) {
            fs::write(folder.join(name), data)?;
        }
        let fonts = source.sample.iter().flat_map(|sample| &sample.fonts);
        for font in fonts {
            fs::write(folder.join(&font.name), &font.data)?;
        }
        for (from, to) in times_new_roman().iter().flatten() {
            fs::copy(from, folder.join(to))?;
        }
        Ok(())
    }

    /// How it ended, or nothing when it took too long.
    fn start(&self, folder: &Path, cache: &Path) -> io::Result<Option<ExitStatus>> {
        let messages = fs::File::create(folder.join("messages.txt"))?;
        // Tectonic takes `C:\folder` for the address of a website, but not the long form `\\?\C:\folder`.
        let packages = fs::canonicalize(&self.packages)?;
        let mut command = Command::new(&self.program);
        command
            .current_dir(folder)
            .args([
                "--untrusted",
                "--only-cached",
                "--keep-logs",
                "--color",
                "never",
                "--bundle",
            ])
            .arg(packages)
            .arg("main.tex")
            .env("TECTONIC_CACHE_DIR", cache)
            .env("TECTONIC_UNTRUSTED_MODE", "1")
            .stdin(Stdio::null())
            .stdout(messages.try_clone()?)
            .stderr(messages);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            if start.elapsed() > LONGEST {
                child.kill()?;
                child.wait()?;
                return Ok(None);
            }
            sleep(Duration::from_millis(20));
        }
    }
}

fn copy_files(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for file in fs::read_dir(from)? {
        let file = file?;
        fs::copy(file.path(), to.join(file.file_name()))?;
    }
    Ok(())
}

/// As much as fits into the log of Fuku.
fn last_lines(text: &str) -> String {
    let lines: Vec<_> = text.lines().collect();
    lines[lines.len().saturating_sub(40)..].join("\n")
}

/// Times New Roman comes with Windows and macOS. The style looks for these names, and takes another font from the
/// packages when one is missing.
fn times_new_roman() -> Option<[(PathBuf, &'static str); 4]> {
    let to = [
        "times-regular.ttf",
        "times-bold.ttf",
        "times-italic.ttf",
        "times-bolditalic.ttf",
    ];
    let windows = env::var_os("WINDIR").map(|folder| PathBuf::from(folder).join("Fonts"));
    let mac = PathBuf::from("/System/Library/Fonts/Supplemental");
    let folders = [
        (
            windows,
            ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"],
        ),
        (
            Some(mac),
            [
                "Times New Roman.ttf",
                "Times New Roman Bold.ttf",
                "Times New Roman Italic.ttf",
                "Times New Roman Bold Italic.ttf",
            ],
        ),
    ];
    folders.into_iter().find_map(|(folder, names)| {
        let files = names.map(|name| folder.clone().unwrap_or_default().join(name));
        let complete = files.iter().all(|file| file.is_file());
        let mut to = to.into_iter();
        complete.then(|| files.map(|file| (file, to.next().expect("there are four of each"))))
    })
}

static MESSAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(error|warning): (?:([^\s:]+):(\d+): )?(.*)$").unwrap());

/// The first message is what went wrong. LaTeX stops there.
fn error(messages: &str, log: &str) -> Problem {
    let mut found = MESSAGE
        .captures_iter(messages)
        .filter(|found| &found[1] == "error");
    let place = |found: &regex::Captures| {
        let inside = found.get(2).is_some_and(|file| file.as_str() == DOCUMENT);
        inside.then(|| found[3].parse().ok()).flatten()
    };
    let first = found.next();
    let line = first.as_ref().and_then(place);
    let mut text = first.map_or_else(|| "không rõ lý do".into(), |found| found[4].to_string());
    // Not every message comes with its place, and then only the log says what it was about.
    if line.is_none()
        && let Some(start) = log.find("\n! ")
    {
        text = log[start + 3..].lines().next().unwrap_or_default().into();
    }
    let read = log.lines().find_map(|line| {
        let rest = line.strip_prefix(&format!("l.{} ", line_number(line)?))?;
        Some(rest.trim().to_string())
    });
    if let (Some(read), Some(_)) = (read.filter(|read| !read.is_empty()), line) {
        text = format!("{text} (ở: {read})");
    }
    Problem::new(line, format!("LaTeX báo lỗi: {text}"))
}

/// 12 for `l.12 \foo`.
fn line_number(line: &str) -> Option<usize> {
    let digits = line.strip_prefix("l.")?.split(' ').next()?;
    digits.parse().ok()
}

/// Warnings about something that a reader would see.
fn remarks(messages: &str, log: &str) -> Vec<Problem> {
    static WIDE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"Overfull \\hbox \(([\d.]+)pt too wide\)(?:.* at lines (\d+)--)?").unwrap()
    });
    static LETTER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("could not represent character \"(.+?)\"").unwrap());
    static LABEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:R|Hyper r)eference `(.+?)' on page \S+ undefined on input line (\d+)")
            .unwrap()
    });
    let mut remarks: Vec<Problem> = Vec::new();
    let mut add = |line: Option<usize>, text: String| {
        if !remarks.iter().any(|known| known.text == text) {
            remarks.push(Problem::new(line, text));
        }
    };
    // The place of a missing letter stands in the message before.
    let mut before = None;
    for found in MESSAGE.captures_iter(messages) {
        let line = found.get(2).filter(|file| file.as_str() == DOCUMENT);
        let line = line.and_then(|_| found[3].parse().ok());
        let text = &found[4];
        if let Some(wide) = WIDE.captures(text) {
            let points: f32 = wide[1].parse().unwrap_or_default();
            // The end of the paragraph is what comes with the message.
            let start = wide.get(2).and_then(|start| start.as_str().parse().ok());
            let line = line.map(|line| start.unwrap_or(line));
            if points > OVERFULL {
                add(line, format!("Nội dung tràn ra ngoài lề {points:.0}pt."));
            }
        } else if let Some(letter) = LETTER.captures(text) {
            let letter = &letter[1];
            add(
                before,
                format!("Phông chữ không có ký tự \"{letter}\", hãy viết cách khác."),
            );
        }
        before = line;
    }
    for found in LABEL.captures_iter(&unfold(log)) {
        add(
            found[2].parse().ok(),
            format!("Không có \\label{{{}}}.", &found[1]),
        );
    }
    remarks
}

/// LaTeX starts a new line in its log after 79 characters.
fn unfold(log: &str) -> String {
    let mut whole = String::new();
    for line in log.lines() {
        whole.push_str(line);
        if line.chars().count() != 79 && line.len() != 79 {
            whole.push('\n');
        }
    }
    whole
}
