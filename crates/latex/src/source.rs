//! Reads the text of the agent before the compiler does.
//!
//! What this lets through can only do what it looks like: every command is on the list in `commands.txt`, or is
//! defined in the text itself and gets another name, so that it cannot replace a command that LaTeX uses. Comments
//! and code never reach the compiler, so it makes no difference where the compiler thinks that they end.

use std::{
    collections::{BTreeSet, HashSet},
    sync::{Arc, LazyLock},
};

use regex::Regex;

use crate::Problem;

static COMMANDS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let lines = include_str!("commands.txt").lines();
    let lines = lines.filter(|line| !line.starts_with('#'));
    lines.flat_map(str::split_whitespace).collect()
});
static ENVIRONMENTS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    include_str!("environments.txt")
        .split_whitespace()
        .collect()
});
/// Commands that the text may give another meaning. All others are used by LaTeX itself.
const CHANGEABLE: [&str; 5] = [
    "arraystretch",
    "labelitemi",
    "labelitemii",
    "labelenumi",
    "labelenumii",
];
/// Put before the names that the text defines.
const OWN: &str = "own";
/// These are shown as they are written.
const CODE: [&str; 4] = ["code", "verbatim", "lstlisting", "minted"];
/// Drawn by the crate that knows how.
pub const DIAGRAMS: [&str; 16] = [
    "usecase",
    "flowchart",
    "states",
    "context",
    "functions",
    "dataflow",
    "sequence",
    "entities",
    "classes",
    "screens",
    "deployment",
    "wireframe",
    "chart",
    "gantt",
    "mindmap",
    "grid",
];
/// Fuku does this part.
const FRAME: [&str; 8] = [
    "documentclass",
    "usepackage",
    "RequirePackage",
    "usetikzlibrary",
    "title",
    "author",
    "date",
    "maketitle",
];

/// Where the text of the agent refers to something that this crate knows nothing about.
pub trait Outside {
    /// LaTeX for what stands between `[[` and `]]`, or nothing when it is no citation.
    fn citation(&mut self, inner: &str) -> Option<String>;
    /// The end of the file name, such as `png`, and the content.
    fn picture(&mut self, path: &str) -> Result<(String, Vec<u8>), String>;
    /// A PNG file and its width in points. `kind` is the name of the environment.
    fn diagram(&mut self, kind: &str, text: &str) -> Result<(Vec<u8>, f32), String>;
}

/// A file that lies next to the document while it is compiled.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct File {
    pub name: String,
    pub data: Vec<u8>,
}

/// Text that is safe to compile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// Has the same lines as the text of the agent, so that problems can be found again.
    pub text: String,
    /// Commands for before the document, made from `\setup`.
    pub setup: String,
    pub files: Vec<File>,
    /// What it looks like, in place of the look that Fuku has for all of them.
    pub sample: Option<Arc<Sample>>,
    pub behind: Option<Behind>,
}

/// Words behind the text of the pages, such as "BẢN NHÁP".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Behind {
    pub words: String,
    /// Their width and height in points.
    pub size: (f32, f32),
    /// Whether the first page has none.
    pub later: bool,
}

/// The look of a file that a document follows. Fuku writes all of this itself, for `sample.sty`.
#[derive(Clone, Debug, Default, PartialEq, Hash)]
pub struct Sample {
    /// Its lengths, colours and commands.
    pub look: String,
    /// The pages before the text.
    pub front: String,
    pub pictures: Vec<File>,
    /// Fonts of this computer, which must not be passed on.
    pub fonts: Vec<File>,
}

pub fn prepare(text: &str, outside: &mut dyn Outside) -> Result<Source, Vec<Problem>> {
    // Two of these stand for a character by its number, such as the backslash.
    let mut problems = Vec::new();
    let clean: String = text
        .replace("\r\n", "\n")
        .chars()
        .filter(|char| *char == '\n' || *char == '\t' || !char.is_control())
        .collect();
    for (index, line) in clean.lines().enumerate() {
        if line.contains("^^") {
            problems.push(Problem::new(index + 1, "Không dùng được \"^^\"."));
        }
    }
    let mut reader = Reader {
        text: &clean,
        at: 0,
        own: own_names(&clean),
        own_environments: names(&clean, &NEW_ENVIRONMENT),
        braces: Vec::new(),
        environments: Vec::new(),
        source: Source::default(),
        problems,
        outside,
    };
    reader.read();
    reader.finish();
    if reader.problems.is_empty() {
        Ok(reader.source)
    } else {
        Err(reader.problems)
    }
}

static NEW_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x) \\(?:newcommand|providecommand|def|pgfmathsetmacro|pgfmathtruncatemacro|pgfmathsetlengthmacro)
          \s*\*?\s*\{?\s*\\([A-Za-z]+)",
    )
    .unwrap()
});
static LOOP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\foreach\b((?s:.{0,300}?))\bin\b").unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([A-Za-z]+)").unwrap());
static NEW_ENVIRONMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\newenvironment\s*\{([A-Za-z]+)\}").unwrap());

fn names<'a>(text: &'a str, regex: &Regex) -> BTreeSet<&'a str> {
    let found = regex.captures_iter(text);
    found
        .map(|found| found.get(1).expect("the group always takes part").as_str())
        .collect()
}

/// The commands that the text defines. A single letter keeps its name: TikZ gives some of them a meaning, and none
/// of them matters to anything else.
fn own_names(text: &str) -> BTreeSet<&str> {
    let mut found = names(text, &NEW_COMMAND);
    for variables in names(text, &LOOP) {
        found.extend(names(variables, &NAME));
    }
    found.retain(|name| name.len() > 1);
    found
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    own: BTreeSet<&'a str>,
    own_environments: BTreeSet<&'a str>,
    /// The lines of what is still open. LaTeX notices a missing end only much later in the text.
    braces: Vec<usize>,
    environments: Vec<(&'a str, usize)>,
    source: Source,
    problems: Vec<Problem>,
    outside: &'a mut dyn Outside,
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn write(&mut self, text: &str) {
        self.source.text.push_str(text);
    }

    fn line(&self) -> usize {
        self.text[..self.at].matches('\n').count() + 1
    }

    fn problem(&mut self, text: impl Into<String>) {
        self.problem_at(self.line(), text);
    }

    fn problem_at(&mut self, line: usize, text: impl Into<String>) {
        let problem = Problem::new(line, text);
        if !self.problems.iter().any(|known| known.text == problem.text) {
            self.problems.push(problem);
        }
    }

    fn read(&mut self) {
        while let Some(char) = self.rest().chars().next() {
            match char {
                '\\' => self.command(),
                '%' => {
                    let rest = self.rest();
                    self.at += rest.find('\n').unwrap_or(rest.len());
                    // Without it, a line with nothing but a comment would end the paragraph.
                    self.write("%");
                }
                '[' if self.rest().starts_with("[[") => self.citation(),
                char => {
                    match char {
                        '{' => self.braces.push(self.line()),
                        '}' if self.braces.pop().is_none() => self.problem("Thừa dấu }."),
                        _ => {}
                    }
                    self.at += char.len_utf8();
                    self.source.text.push(char);
                }
            }
        }
    }

    fn finish(&mut self) {
        if let Some(line) = self.braces.pop() {
            self.problem_at(line, "Dấu { ở dòng này không có dấu } đóng lại.");
        }
        for (name, line) in std::mem::take(&mut self.environments) {
            self.problem_at(line, format!("Thiếu \\end{{{name}}}."));
        }
    }

    /// The parts of an environment of its own may hold only one of the two ends.
    fn pair(&mut self, step: &str, name: &'a str) {
        if !self.own_environments.is_empty() {
            return;
        }
        if step == "begin" {
            return self.environments.push((name, self.line()));
        }
        match self.environments.last() {
            Some((open, _)) if *open == name => {
                self.environments.pop();
            }
            Some((open, line)) => {
                let text = format!(
                    "\\end{{{name}}} đóng nhầm: \\begin{{{open}}} ở dòng {line} chưa được đóng."
                );
                self.problem(text);
                self.environments.pop();
            }
            None => self.problem(format!("\\end{{{name}}} không có \\begin{{{name}}}.")),
        }
    }

    fn citation(&mut self) {
        let line = self.rest().lines().next().unwrap_or_default();
        let inner = line.find("]]").map(|end| &line[2..end]);
        match inner.and_then(|inner| Some((inner, self.outside.citation(inner)?))) {
            Some((inner, text)) => {
                self.at += inner.len() + 4;
                self.write(&text);
            }
            None => {
                self.at += 1;
                self.write("[");
            }
        }
    }

    fn command(&mut self) {
        let start = self.at;
        self.at += 1;
        let rest = self.rest();
        let length = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        if length == 0 {
            // Such as \\ and \%, which cannot be anything else.
            let char = rest.chars().next();
            self.at += char.map_or(0, char::len_utf8);
            self.write(&self.text[start..self.at]);
            return;
        }
        let name = &rest[..length];
        self.at += length;
        match name {
            "begin" | "end" => self.environment(name),
            "includegraphics" => self.picture(),
            "url" | "href" => self.link(name),
            "setup" => self.setup(),
            "renewcommand" => self.renew(),
            "newenvironment" => self.new_environment(),
            _ if FRAME.contains(&name) => self.problem(format!(
                "Bỏ \\{name}. Fuku tự lo phần mở đầu của file LaTeX, trang bìa viết bằng \\cover."
            )),
            _ if self.own.contains(name) => {
                if COMMANDS.contains(name) {
                    self.problem(format!(
                        "Tên \\{name} đã có nghĩa khác. Hãy đặt tên khác cho lệnh tự tạo."
                    ));
                }
                self.write(&format!("\\{OWN}{name}"));
            }
            _ if COMMANDS.contains(name) || length == 1 => self.write(&format!("\\{name}")),
            _ => self.problem(format!("Lệnh \\{name} không dùng được trong Fuku.")),
        }
    }

    /// What stands between the braces that follow, if they do.
    fn group(&mut self) -> Option<&'a str> {
        let rest = self.rest();
        let inner = rest.trim_start().strip_prefix('{')?;
        let start = rest.len() - inner.len();
        let mut depth = 1;
        let mut escaped = false;
        for (index, char) in inner.char_indices() {
            match char {
                _ if escaped => {
                    escaped = false;
                    continue;
                }
                '\\' => escaped = true,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                self.at += start + index + 1;
                return Some(&inner[..index]);
            }
        }
        None
    }

    /// Goes on after `[...]`, whose content is checked like all other text.
    fn options(&mut self) {
        let rest = self.rest();
        if !rest.trim_start().starts_with('[') {
            return;
        }
        let mut depth = 0;
        let mut end = None;
        for (index, char) in rest.char_indices() {
            match char {
                '{' => depth += 1,
                '}' => depth -= 1,
                ']' if depth <= 0 => {
                    end = Some(self.at + index + 1);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            return self.problem("Thiếu dấu ] ở phần tùy chọn.");
        };
        let all = self.text;
        self.text = &all[..end];
        self.read();
        self.text = all;
    }

    fn environment(&mut self, step: &str) {
        let start = self.at;
        let name = self.group().unwrap_or_default();
        if step == "begin" && (DIAGRAMS.contains(&name) || CODE.contains(&name)) {
            return self.block(name);
        }
        if self.own_environments.contains(name) {
            return self.write(&format!("\\{step}{{{OWN}{name}}}"));
        }
        if ENVIRONMENTS.contains(name) {
            self.pair(step, name);
            return self.write(&format!("\\{step}{{{name}}}"));
        }
        self.at = start;
        self.problem(match name {
            "" => format!("Sau \\{step} phải là tên môi trường trong ngoặc nhọn."),
            "document" => {
                "Bỏ \\begin{document} và \\end{document}. Fuku tự lo phần này.".to_string()
            }
            name => format!("Môi trường \"{name}\" không dùng được trong Fuku."),
        });
    }

    /// Text that is taken out and put in a file of its own.
    fn block(&mut self, name: &str) {
        let end = format!("\\end{{{name}}}");
        let Some(length) = self.rest().find(&end) else {
            return self.problem(format!("Thiếu {end}."));
        };
        let whole = &self.rest()[..length];
        let first = whole.lines().next().unwrap_or_default();
        // The rest of the first line can only be options, such as the language.
        let text = whole[first.len()..].trim_matches('\n').trim_end();
        let written = if DIAGRAMS.contains(&name) {
            match self.outside.diagram(name, text) {
                Ok((data, width)) => {
                    let name = self.add("diagram", "png", data);
                    format!("\\fukudiagram{{{name}}}{{{width:.1}pt}}")
                }
                Err(problem) => {
                    self.problem(problem);
                    self.at += length + end.len();
                    return;
                }
            }
        } else {
            let name = self.add("code", "txt", format!("{text}\n").into());
            format!("\\fukucode{{{name}}}")
        };
        self.write(&written);
        self.write(&"%\n".repeat(whole.matches('\n').count()));
        self.at += length + end.len();
    }

    fn add(&mut self, kind: &str, end: &str, data: Vec<u8>) -> String {
        if let Some(known) = self.source.files.iter().find(|file| file.data == data) {
            return known.name.clone();
        }
        let name = format!("{kind}-{}.{end}", self.source.files.len() + 1);
        self.source.files.push(File {
            name: name.clone(),
            data,
        });
        name
    }

    fn picture(&mut self) {
        self.write("\\includegraphics");
        self.options();
        let Some(path) = self.group().map(str::trim) else {
            return self.problem("Sau \\includegraphics phải là đường dẫn ảnh trong ngoặc nhọn.");
        };
        match self.outside.picture(&path.replace("\\_", "_")) {
            Ok((end, data)) => {
                let name = self.add("picture", &end, data);
                self.write(&format!("{{{name}}}"));
            }
            Err(problem) => self.problem(problem),
        }
    }

    /// Only addresses on the web: a link can also start a program.
    fn link(&mut self, name: &str) {
        let address = self.group().unwrap_or_default();
        let plain = address
            .replace("\\%", "%")
            .replace("\\#", "#")
            .replace("\\_", "_")
            .replace("\\&", "&")
            .replace("\\~", "~");
        let known = ["http://", "https://", "mailto:"];
        if !known.iter().any(|start| plain.starts_with(start))
            || plain.contains(['\\', '{', '}'])
            || plain.contains(char::is_whitespace)
        {
            return self.problem(format!("\\{name} chỉ nhận địa chỉ web hoặc email đầy đủ, ví dụ https://example.com. File của dự án thì ghi nguồn dạng [[đường dẫn:số]]."));
        }
        let safe = plain.replace('%', "\\%").replace('#', "\\#");
        self.write(&format!("\\{name}{{{safe}}}"));
    }

    fn renew(&mut self) {
        let start = self.at;
        let rest = self.rest().trim_start().trim_start_matches('*');
        let rest = rest.trim_start().trim_start_matches('{').trim_start();
        let name = NAME
            .captures(rest)
            .filter(|found| found.get(0).expect("a match has a whole").start().eq(&0));
        let name = name.map(|found| found.get(1).expect("the group always takes part").as_str());
        self.at = start;
        match name {
            Some(name) if CHANGEABLE.contains(&name) || self.own.contains(name) => {
                self.write("\\renewcommand");
            }
            Some(name) => self.problem(format!("Không đổi được nghĩa của \\{name}.")),
            None => self.problem("Sau \\renewcommand phải là tên lệnh."),
        }
    }

    fn new_environment(&mut self) {
        match self.group() {
            Some(name) if self.own_environments.contains(name) => {
                if ENVIRONMENTS.contains(name) || CODE.contains(&name) || DIAGRAMS.contains(&name) {
                    self.problem(format!(
                        "Môi trường \"{name}\" đã có sẵn, hãy đặt tên khác."
                    ));
                }
                self.write(&format!("\\newenvironment{{{OWN}{name}}}"));
            }
            _ => self.problem("Tên môi trường tự tạo chỉ gồm chữ cái không dấu."),
        }
    }

    /// `\setup{size=13, left=35mm, spacing=1.5}`
    fn setup(&mut self) {
        let Some(options) = self.group() else {
            return self.problem("Sau \\setup phải là các tùy chọn trong ngoặc nhọn.");
        };
        for option in options.split(',').map(str::trim) {
            if option.is_empty() {
                continue;
            }
            let (key, value) = option.split_once('=').unwrap_or((option, ""));
            let (key, value) = (key.trim(), value.trim());
            let number = |end: &str, from: f32, to: f32| {
                let number = value.strip_suffix(end).unwrap_or(value).trim();
                let number: Option<f32> = number.parse().ok();
                number.filter(|number| (from..=to).contains(number))
            };
            let written = match key {
                "left" | "right" | "top" | "bottom" => {
                    let millimetres = match value.strip_suffix("cm") {
                        Some(value) => value.trim().parse().ok().map(|value: f32| value * 10.0),
                        None => number("mm", 5.0, 80.0),
                    };
                    millimetres
                        .filter(|value| (5.0..=80.0).contains(value))
                        .map(|value| format!("\\geometry{{{key}={value}mm}}"))
                }
                "size" => {
                    number("pt", 9.0, 16.0).map(|size| format!("\\changefontsizes{{{size}pt}}"))
                }
                "spacing" => number("", 1.0, 3.0).map(|value| format!("\\setstretch{{{value}}}")),
                "indent" => number("mm", 0.0, 30.0)
                    .map(|value| format!("\\setlength\\parindent{{{value}mm}}")),
                _ => None,
            };
            match written {
                Some(text) => {
                    self.source.setup.push_str(&text);
                    self.source.setup.push('\n');
                }
                None => self.problem(format!("\\setup không hiểu \"{option}\". Dùng được: size=13, left=35mm, right=20mm, top=25mm, bottom=20mm, spacing=1.5, indent=10mm.")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;

    impl Outside for Fake {
        fn citation(&mut self, inner: &str) -> Option<String> {
            let (path, line) = inner.rsplit_once(':')?;
            Some(format!("\\fukucite{{{}}}{{{line}}}", path.len()))
        }
        fn picture(&mut self, path: &str) -> Result<(String, Vec<u8>), String> {
            path.strip_suffix(".png")
                .map(|_| ("png".into(), path.into()))
                .ok_or_else(|| format!("no {path}"))
        }
        fn diagram(&mut self, _: &str, text: &str) -> Result<(Vec<u8>, f32), String> {
            Ok((text.into(), 200.0))
        }
    }

    fn good(text: &str) -> Source {
        prepare(text, &mut Fake).unwrap()
    }

    #[test]
    fn ordinary_text_stays_as_it_is() {
        let text = "\\section{Giới thiệu}\nĐạt 99{,}5\\% \\textbf{ngay} $a \\le b$ \\\\\n\n\
            \\begin{itemize}\n\\item Một [a]\n\\end{itemize}\n\
            \\draw[->] (\\x,0) -- (1,1);\\,\\_\n";
        assert_eq!(good(text).text, text);
    }

    #[test]
    fn nothing_reaches_other_files_or_other_commands() {
        let attacks = [
            r"\input{/etc/passwd}",
            r"\begin{input}{/etc/passwd}\end{input}",
            r"\begin {input}",
            r"\begin{\x}",
            r"\newcommand\foo{input}\begin{\foo}",
            r"\csname input\endcsname",
            r"^^5cinput{x}",
            r"\immediate\write18{calc}",
            r"\newwrite\f\openout\f=C:/x.bat",
            r"\catcode`\|=0 |input x",
            r"\makeatletter\@input{x}",
            r"\scantokens{x}",
            r"\ExplSyntaxOn",
            r"\let\foo\input",
            r"\verbatiminput{x}",
            r"\lstinputlisting{x}",
            r"\includegraphics{../../secret.txt}",
            r"\includegraphics[width=\input{x}]{a.png}",
            r"\href{run:calc.exe}{x}",
            r"\href{https://a\input{b}}{x}",
            r"\url{file:///etc/passwd}",
            r"\renewcommand{\jobname}{x}",
            r"\renewcommand\section{x}",
            r"\setup{left=\input{x}}",
            r"\XeTeXpicfile x",
            r"\special{pdf:x}",
            r"\usepackage{shellesc}",
            r"\begin{adjustbox}{env=input}",
            "\\begin{code}\n\\end{code}\\input{x}",
            "% \\begin{code}\n\\input{x}\n% \\end{code}",
            "\\in\u{0}put{x} \\input{y}",
        ];
        for attack in attacks {
            assert!(prepare(attack, &mut Fake).is_err(), "{attack}");
        }
    }

    #[test]
    fn own_names_cannot_replace_those_of_latex() {
        let text = r"\def\jobname{x}\foreach \input/\y [count=\filename] in {1,2} {\input \y \filename}\newenvironment{verb}{a}{b}\begin{verb}\end{verb}";
        assert_eq!(
            good(text).text,
            r"\def\ownjobname{x}\foreach \owninput/\y [count=\ownfilename] in {1,2} {\owninput \y \ownfilename}\newenvironment{ownverb}{a}{b}\begin{ownverb}\end{ownverb}"
        );
        let taken = prepare(r"\newcommand{\section}{x}", &mut Fake).unwrap_err();
        assert!(taken[0].text.contains("đã có nghĩa khác"));
        assert!(prepare(r"\newenvironment{table}{}{}", &mut Fake).is_err());
        good(r"\renewcommand{\arraystretch}{1.5}\newcommand\id[1]{#1}\renewcommand\id{x}");
    }

    #[test]
    fn code_diagrams_and_pictures_become_files() {
        let text = "a % \\input\n\\begin{lstlisting}[language=C]\n\\input{x} % y\n\nb\n\\end{lstlisting}\n\
            \\begin{usecase}\nA -> UC01\n\\end{usecase}\n\\includegraphics[width=0.5\\linewidth]{ảnh\\_1.png}\n";
        let source = good(text);
        assert_eq!(
            source.text,
            "a %\n\\fukucode{code-1.txt}%\n%\n%\n%\n\n\\fukudiagram{diagram-2.png}{200.0pt}%\n%\n\n\
            \\includegraphics[width=0.5\\linewidth]{picture-3.png}\n"
        );
        let data = |index: usize| std::str::from_utf8(&source.files[index].data).unwrap();
        assert_eq!(data(0), "\\input{x} % y\n\nb\n");
        assert_eq!((data(1), data(2)), ("A -> UC01", "ảnh_1.png"));
    }

    #[test]
    fn citations_links_and_setup() {
        let text = "\\setup{size=13, left = 3.5cm, spacing=1.5}\nx [[a_b%c.txt:12]] [1] \\url{https://a.vn/x%20y#z} \\href{mailto:a@b.vn}{thư}";
        let source = good(text);
        assert_eq!(
            source.text,
            "\nx \\fukucite{9}{12} [1] \\url{https://a.vn/x\\%20y\\#z} \\href{mailto:a@b.vn}{thư}"
        );
        assert_eq!(
            source.setup,
            "\\changefontsizes{13pt}\n\\geometry{left=35mm}\n\\setstretch{1.5}\n"
        );
    }

    #[test]
    fn missing_ends_are_named_where_they_begin() {
        let line = |text: &str| prepare(text, &mut Fake).unwrap_err()[0].line;
        assert_eq!(line("a\n\\textbf{b\n\nc"), Some(2));
        assert_eq!(line("a}"), Some(1));
        assert_eq!(line("a\n\\begin{itemize}\n\\item b"), Some(2));
        assert_eq!(
            line("\\begin{center}\\begin{itemize}\n\\end{center}"),
            Some(2)
        );
        good("\\{ \\newenvironment{note}{\\begin{quote}}{\\end{quote}}\\begin{note}\\end{note}");
    }

    #[test]
    fn problems_name_the_line() {
        let text = "\\documentclass{article}\n\n\\foo\n\\foo\n\\begin{tblr}";
        let problems = prepare(text, &mut Fake).unwrap_err();
        let lines: Vec<_> = problems.iter().map(|problem| problem.line).collect();
        assert_eq!(lines, [Some(1), Some(3), Some(5)]);
        assert!(problems[1].to_string().starts_with("Dòng 3: Lệnh \\foo"));
    }
}
