//! Runs Tectonic, a LaTeX compiler in one file, on text that has been checked.

use std::{
    env, fs, io,
    path::{Path, PathBuf, absolute},
    process::{Command, Stdio},
    sync::{LazyLock, Mutex, PoisonError},
    thread::sleep,
    time::{Duration, Instant},
};

use regex::Regex;

use crate::{Problem, SAMPLE_STYLE, STYLE, Sample, Source, escape};

/// The first time also takes the few seconds in which Tectonic prepares LaTeX itself.
const LONGEST: Duration = Duration::from_secs(120);
/// Name of the text of the agent in the messages of the compiler.
const DOCUMENT: &str = "document.tex";
/// Lines that stick out less than this are hard to see.
const OVERFULL: f32 = 12.0;

/// The compiler and the packages that come with Fuku.
pub struct Latex {
    program: PathBuf,
    packages: PathBuf,
    /// Where Tectonic keeps what it has prepared.
    cache: PathBuf,
    /// One at a time: they would only slow each other down.
    busy: Mutex<()>,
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
        let folder = tempfile::tempdir().map_err(failed)?;
        self.fill(folder.path(), source, end).map_err(failed)?;
        let finished = self.run(folder.path()).map_err(failed)?;
        let read = |name: &str| {
            let data = fs::read(folder.path().join(name)).unwrap_or_default();
            String::from_utf8_lossy(&data).into_owned()
        };
        let messages = read("messages.txt");
        if finished == Some(true) {
            let data = fs::read(folder.path().join("main.pdf")).map_err(failed)?;
            return Ok(Pdf {
                data,
                remarks: remarks(&messages, &read("main.log")),
            });
        }
        if finished.is_none() {
            return Err(vec![Problem::new(
                None,
                "Dựng PDF quá lâu nên Fuku đã dừng. Có thể một vòng lặp hoặc một hình vẽ quá lớn.",
            )]);
        }
        Err(vec![error(&messages, &read("main.log"))])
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

    /// Whether it worked, or nothing when it took too long.
    fn run(&self, folder: &Path) -> io::Result<Option<bool>> {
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
            .env("TECTONIC_CACHE_DIR", &self.cache)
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
                return Ok(Some(status.success()));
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
    let mut text = first.map_or_else(|| "LaTeX dừng lại".into(), |found| found[4].to_string());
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
