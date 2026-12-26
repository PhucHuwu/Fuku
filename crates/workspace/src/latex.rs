//! Documents in LaTeX, which become PDF files.

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, PoisonError},
    time::SystemTime,
};

use fuku_diagram::Diagram;
use fuku_latex::{
    Behind, Latex, Outside, Pdf, Problem, Sample, Source, escape, main_file, prepare, style_files,
};
use regex::Regex;

use crate::{
    Citation, Files, Result,
    checks::Line,
    comments::{tokens, written},
    documents::CITATION,
    files::whereabouts,
    markdown::Drawing,
    packed::packed,
};

/// What the agent has to know before it writes such a document.
pub const GUIDE: &str = include_str!("latex-guide.md");
/// Pixels for each unit of a drawing, enough for printing.
const SHARPNESS: f32 = 4.0;
/// Finished files that are kept for the next time they are shown.
const KEPT: usize = 40;

/// Text of the agent that is ready for the compiler.
pub struct Prepared {
    source: Source,
    /// The list of sources.
    end: String,
    /// Paths of the cited files. The first one is number 1 in the document.
    pub sources: Vec<String>,
}

impl Prepared {
    /// Gives it the look of a file.
    pub fn wear(&mut self, sample: &Arc<Sample>) {
        self.source.sample = Some(Arc::clone(sample));
    }

    /// Puts words behind the text of every page. `size` is their width and height, and `later` leaves out the first page.
    pub fn put_behind(&mut self, words: &str, size: (f32, f32), later: bool) {
        self.source.behind = Some(Behind {
            words: words.into(),
            size,
            later,
        });
    }
}

struct Links<'a> {
    files: &'a Files,
    /// The cited files, and which places of each.
    sources: Vec<(String, Vec<String>)>,
}

impl Outside for Links<'_> {
    fn citation(&mut self, inner: &str) -> Option<String> {
        let whole = format!("[[{inner}]]");
        let Citation { path, first, last } = Citation::from(&CITATION.captures(&whole)?);
        let place = format!("{first}-{last}");
        let index = self.sources.iter().position(|(known, _)| *known == path);
        let index = index.unwrap_or_else(|| {
            self.sources.push((path.clone(), Vec::new()));
            self.sources.len() - 1
        });
        let places = &mut self.sources[index].1;
        if !places.contains(&place) {
            places.push(place.clone());
        }
        let words = whereabouts(self.files.read(&path).ok().as_deref(), first, last);
        Some(format!(
            "\\fukucite{{{}}}{{{place}}}{{{}}}",
            index + 1,
            escape(&words)
        ))
    }

    fn picture(&mut self, path: &str) -> Result<(String, Vec<u8>)> {
        let (kind, data) = self.files.picture(path)?;
        Ok((kind.into(), data))
    }

    fn diagram(&mut self, kind: &str, text: &str) -> Result<(Vec<u8>, f32)> {
        let picture = Diagram::parse(kind, text)?.draw();
        // A drawing has 96 units to the inch, and paper has 72 points.
        Ok((picture.png(SHARPNESS)?, picture.width * 0.75))
    }
}

pub fn read(text: &str, files: &Files) -> Result<Prepared, Vec<Problem>> {
    let mut links = Links {
        files,
        sources: Vec::new(),
    };
    let source = prepare(text, &mut links)?;
    let mut end = String::new();
    for (index, (path, places)) in links.sources.iter().enumerate() {
        let _ = writeln!(
            end,
            "\\fukusource{{{}}}{{{}}}{{{}}}",
            index + 1,
            places.join(","),
            escape(path)
        );
    }
    if !end.is_empty() {
        end = format!("\\begin{{sources}}\n{end}\\end{{sources}}\n");
    }
    Ok(Prepared {
        source,
        end,
        sources: links.sources.into_iter().map(|(path, _)| path).collect(),
    })
}

/// A project for another LaTeX program, as a zip file.
pub fn archive(prepared: &Prepared) -> Result<Vec<u8>> {
    let Prepared { source, end, .. } = prepared;
    let main = format!("% !TEX program = xelatex\n{}", main_file(source, end));
    let mut files: Vec<(&str, &[u8])> = vec![
        ("main.tex", main.as_bytes()),
        ("document.tex", source.text.as_bytes()),
    ];
    files.extend(style_files(source));
    packed(&files).map_err(|error| format!("Không tạo được file nén: {error}"))
}

type Made = Result<Arc<Pdf>, Vec<Problem>>;

/// Makes PDF files and keeps them, because each one takes a few seconds.
pub struct Printer {
    latex: Option<Arc<Latex>>,
    folder: PathBuf,
    /// Also holds others back while one is made, as they often want the same one.
    made: Mutex<HashMap<u64, Made>>,
}

impl Printer {
    pub fn new(latex: Option<Arc<Latex>>, folder: PathBuf) -> Self {
        Self {
            latex,
            folder,
            made: Mutex::default(),
        }
    }

    pub fn latex(&self) -> Option<Arc<Latex>> {
        self.latex.clone()
    }

    pub fn print(&self, Prepared { source, end, .. }: &Prepared) -> Made {
        let mut hasher = DefaultHasher::new();
        (main_file(source, end), &source.text).hash(&mut hasher);
        style_files(source).hash(&mut hasher);
        let fonts = source.sample.iter().flat_map(|sample| &sample.fonts);
        fonts.for_each(|font| font.name.hash(&mut hasher));
        let key = hasher.finish();
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = made.get(&key) {
            return known.clone();
        }
        let file = self.folder.join(format!("{key:016x}.pdf"));
        let result = if let Ok(data) = fs::read(&file) {
            let remarks = Vec::new();
            Ok(Arc::new(Pdf { data, remarks }))
        } else {
            let Some(latex) = &self.latex else {
                return Err(vec![Problem::new(None, "Bản này không dựng được PDF.")]);
            };
            let result = latex.compile(source, end).map(Arc::new);
            if let Ok(pdf) = &result {
                // Without it, the next time only takes longer.
                let _ = fs::create_dir_all(&self.folder).and_then(|()| fs::write(&file, &pdf.data));
                self.tidy();
            }
            result
        };
        if made.len() >= KEPT {
            made.clear();
        }
        made.insert(key, result.clone());
        result
    }

    fn tidy(&self) {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut files: Vec<(SystemTime, PathBuf)> = entries
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort();
        let old = files.len().saturating_sub(KEPT);
        for (_, file) in files.drain(..old) {
            let _ = fs::remove_file(file);
        }
    }
}

/// `[[a\_b.txt:12]]` becomes `[[a_b.txt:12]]`: the agent is used to escaping these characters.
pub fn tidy(text: &str) -> String {
    let plain = |found: &regex::Captures| {
        let whole = &found[0];
        ["_", "&", "#", "%", "$"]
            .iter()
            .fold(whole.to_string(), |text, char| {
                text.replace(&format!("\\{char}"), char)
            })
    };
    CITATION.replace_all(text, plain).into_owned()
}

/// Content that is no text, or that is shown as it is.
pub(crate) const HIDDEN: [&str; 7] = [
    "code",
    "verbatim",
    "lstlisting",
    "minted",
    "tikzpicture",
    "forest",
    "ganttchart",
];
const TABLES: [&str; 6] = [
    "datatable",
    "tabular",
    "tabular*",
    "tabularx",
    "longtable",
    "xltabular",
];

/// Takes out everything from `\begin{name}` to `\end{name}`, and returns what was inside.
fn take(text: &mut String, name: &str) -> Vec<String> {
    let (begin, end) = (format!("\\begin{{{name}}}"), format!("\\end{{{name}}}"));
    let mut found = Vec::new();
    while let Some(start) = text.find(&begin) {
        let inner = start + begin.len();
        let length = text[inner..].find(&end);
        let stop = length.map_or(text.len(), |length| inner + length);
        found.push(text[inner..stop].trim_matches('\n').to_string());
        text.replace_range(start..(stop + end.len()).min(text.len()), "\n");
    }
    found
}

/// The diagrams of a document that Fuku draws.
pub fn diagrams(text: &str) -> Vec<Drawing> {
    let mut text = text.to_string();
    let kinds = fuku_diagram::KINDS.into_iter();
    kinds
        .flat_map(|kind| {
            let found = take(&mut text, kind).into_iter();
            found.map(move |text| (kind, text))
        })
        .collect()
}

/// The headings, table rows and paragraphs, without what only matters to LaTeX.
pub fn lines(text: &str) -> Vec<Line> {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)(^|[^\\])%.*$").unwrap());
    let mut text = text.to_string();
    for name in fuku_diagram::KINDS.into_iter().chain(HIDDEN) {
        take(&mut text, name);
    }
    let text = CITATION.replace_all(&text, "[nguồn]");
    let text = COMMENT.replace_all(&text, "$1");
    let mut found = Vec::new();
    let mut rest = &text[..];
    let mut tables = 0;
    while let Some((start, name)) = first_table(rest) {
        paragraphs(&rest[..start], &mut found);
        let begin = start + format!("\\begin{{{name}}}").len();
        let stop = end_of(&rest[begin..], name);
        tables += 1;
        let (head, rows) = rows(&rest[begin..begin + stop], name);
        for text in rows {
            found.push(Line {
                text,
                table: Some(tables),
                head: head.clone(),
                ..Line::default()
            });
        }
        let after = begin + stop + format!("\\end{{{name}}}").len();
        rest = rest.get(after..).unwrap_or_default();
    }
    paragraphs(rest, &mut found);
    found
}

pub(crate) fn first_table(text: &str) -> Option<(usize, &'static str)> {
    let places = TABLES
        .iter()
        .filter_map(|name| Some((text.find(&format!("\\begin{{{name}}}"))?, *name)));
    places.min()
}

/// Where the environment ends, with others of the same name inside.
pub(crate) fn end_of(text: &str, name: &str) -> usize {
    let (begin, end) = (format!("\\begin{{{name}}}"), format!("\\end{{{name}}}"));
    let (mut at, mut depth) = (0, 1);
    while let Some(next) = text[at..].find(&end) {
        depth += text[at..at + next].matches(&begin).count();
        depth -= 1;
        if depth == 0 {
            return at + next;
        }
        at += next + end.len();
    }
    text.len()
}

/// Splits at the braces, brackets and environments that lie on the same level.
pub(crate) fn level(text: &str, mut found: impl FnMut(usize, &str)) {
    let (mut depth, mut at) = (0_i32, 0);
    while let Some(char) = text[at..].chars().next() {
        let rest = &text[at..];
        let mut length = char.len_utf8();
        match char {
            '{' => depth += 1,
            '}' => depth -= 1,
            '\\' if rest.starts_with("\\begin{") => depth += 1,
            '\\' if rest.starts_with("\\end{") => depth -= 1,
            _ if depth > 0 => {}
            '\\' => found(at, rest),
            '&' => found(at, rest),
            _ => {}
        }
        if char == '\\' {
            // Whatever follows is no brace or `&` of its own.
            length += rest[1..].chars().next().map_or(0, char::len_utf8);
        }
        at += length;
    }
}

/// The names of the columns and the rows below them, with `|` between the cells.
fn rows(text: &str, name: &str) -> (String, Vec<String>) {
    // Position, width and columns.
    let groups = match name {
        "tabularx" | "tabular*" | "xltabular" => 2,
        _ => 1,
    };
    let mut text = after_option(text);
    for _ in 0..groups {
        text = group(text).map_or(text, |(_, rest)| rest);
    }
    if name == "datatable" {
        let (names, rest) = group(text).unwrap_or(("", text));
        let mut names = split(names);
        let head = if names.is_empty() {
            String::new()
        } else {
            names.remove(0)
        };
        return (head, split(rest));
    }
    let mut header = true;
    // Rows that are repeated on every page.
    for mark in ["\\endfirsthead", "\\endhead", "\\endfoot", "\\endlastfoot"] {
        if let Some(end) = text.rfind(mark) {
            text = &text[end + mark.len()..];
            header = false;
        }
    }
    let mut rows = split(text);
    let head = if header && !rows.is_empty() {
        rows.remove(0)
    } else {
        String::new()
    };
    (head, rows)
}

/// The rows that are not empty.
fn split(text: &str) -> Vec<String> {
    let mut ends = Vec::new();
    level(text, |at, rest| {
        if rest.starts_with("\\\\") || rest.starts_with("\\tabularnewline") {
            ends.push((at, true));
        } else if rest.starts_with('&') {
            ends.push((at, false));
        }
    });
    ends.push((text.len(), true));
    let (mut rows, mut cells, mut start) = (Vec::new(), Vec::new(), 0);
    for (end, last) in ends {
        let cell = &text[start.min(end)..end];
        cells.push(plain(cell.trim_start_matches("\\tabularnewline")));
        start = end + if last { 2 } else { 1 };
        if last {
            let row = std::mem::take(&mut cells);
            if row.iter().any(|cell| !cell.is_empty()) {
                rows.push(row.join(" | "));
            }
        }
    }
    rows
}

/// The same content in Markdown, as far as it matters for how pages are filled.
pub fn rough(text: &str) -> String {
    let mut rough = String::new();
    let mut last = Line::default();
    for line in lines(text) {
        let words = |text: &str| written(&tokens(text), false);
        // What belongs together stands on lines without a gap.
        let joined = (line.item && last.item) || (line.table.is_some() && line.table == last.table);
        if !joined {
            rough.push('\n');
            if line.table.is_some() {
                let columns = line.text.matches(" | ").count() + 1;
                let head = match &line.head[..] {
                    "" => " | ".repeat(columns - 1),
                    head => words(head),
                };
                let _ = writeln!(rough, "| {head} |\n|{}", "---|".repeat(columns));
            }
        }
        let words = words(&line.text);
        let _ = match line.level {
            0 if line.table.is_some() => writeln!(rough, "| {words} |"),
            0 if line.item => writeln!(rough, "- {words}"),
            0 => writeln!(rough, "{words}"),
            level => writeln!(rough, "{} {words}", "#".repeat(level + 1)),
        };
        last = line;
    }
    rough
}

/// How far down a heading stands.
fn depth(command: &str) -> usize {
    match command {
        "section" => 1,
        "subsection" => 2,
        "subsubsection" => 3,
        "paragraph" => 4,
        _ => 5,
    }
}

fn paragraphs(text: &str, found: &mut Vec<Line>) {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\\(section|subsection|subsubsection|paragraph|subparagraph)\*?\s*(?:\[[^\]]*\])?\s*\{")
            .unwrap()
    });
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\n\s*\n|\\item\b|\\(?:begin|end)\{").unwrap());
    let mut add = |text: &str, level: usize| {
        let item = text.trim_start().starts_with("\\item");
        let text = plain(text);
        if !text.is_empty() {
            found.push(Line {
                text,
                level,
                item,
                ..Line::default()
            });
        }
    };
    let mut rest = text;
    loop {
        let next = HEADING.captures(rest);
        let next = next.map(|found| (found.get_match().range(), depth(&found[1])));
        let before = next.as_ref().map_or(rest, |(next, _)| &rest[..next.start]);
        let mut start = 0;
        for end in BREAK.find_iter(before) {
            add(&before[start..end.start()], 0);
            start = if end.as_str().starts_with('\\') {
                end.start()
            } else {
                end.end()
            };
        }
        add(&before[start..], 0);
        let Some((next, level)) = next else { break };
        let Some((title, after)) = group(&rest[next.end - 1..]) else {
            break;
        };
        add(title, level);
        rest = after;
    }
}

/// What stands between the braces at the start, and what follows them.
pub(crate) fn group(text: &str) -> Option<(&str, &str)> {
    let inner = text.trim_start().strip_prefix('{')?;
    let (mut depth, mut escaped) = (1, false);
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
            return Some((&inner[..index], &inner[index + 1..]));
        }
    }
    None
}

pub(crate) fn after_option(text: &str) -> &str {
    let inner = text.trim_start().strip_prefix('[');
    let end = inner.and_then(|inner| Some(&inner[inner.find(']')? + 1..]));
    end.unwrap_or(text)
}

/// The words that a reader sees.
pub(crate) fn plain(text: &str) -> String {
    let mut words = String::new();
    let mut rest = text;
    while let Some(char) = rest.chars().next() {
        rest = &rest[char.len_utf8()..];
        match char {
            '\\' => {}
            '{' | '}' | '$' => continue,
            '~' | '&' => {
                words.push(' ');
                continue;
            }
            _ => {
                words.push(char);
                continue;
            }
        }
        let length = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        if length == 0 {
            let next = rest.chars().next().unwrap_or(' ');
            rest = &rest[next.len_utf8().min(rest.len())..];
            words.push(if "%&_#${}".contains(next) { next } else { ' ' });
            continue;
        }
        let name = &rest[..length];
        rest = rest[length..].trim_start_matches('*');
        // Arguments that say how something looks, or where it is.
        let hidden = match name {
            "begin" | "end" | "label" | "ref" | "autoref" | "pageref" | "eqref" | "nameref"
            | "vspace" | "hspace" | "includegraphics" | "color" | "textcolor" | "cellcolor"
            | "rowcolor" | "colorbox" | "hyperref" | "hyperlink" | "hypertarget" | "href"
            | "cline" | "cmidrule" | "cover" | "setup" | "parbox" | "needspace" | "setlist"
            | "arrayrulecolor" => 1,
            "multirow" | "multicolumn" | "setlength" | "addtolength" | "setcounter"
            | "addtocounter" | "fontsize" | "renewcommand" | "rule" => 2,
            "newcommand" => 2,
            "addcontentsline" | "newenvironment" => 3,
            _ => 0,
        };
        if hidden > 0 || ["item", "caption", "makecell"].contains(&name) {
            rest = after_option(rest);
        }
        // Such as where a figure may stand. Only a callout has a title there.
        let placed = name == "begin" && group(rest).is_some_and(|(what, _)| what != "callout");
        for _ in 0..hidden {
            rest = group(rest).map_or(rest, |(_, after)| after);
        }
        if placed {
            rest = after_option(rest);
        }
        words.push_str(match name {
            "ge" | "geq" => "≥",
            "le" | "leq" => "≤",
            "times" => "×",
            "to" | "rightarrow" => "→",
            "dots" | "ldots" => "…",
            // Pictures are something in a cell.
            "includegraphics" => "[hình]",
            "ref" | "autoref" | "eqref" | "nameref" => "[mục]",
            "checkmark" | "ding" => "✓",
            _ => "",
        });
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (tempfile::TempDir, Files) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a_b 100%.txt"), "một\nhai\nba\n").unwrap();
        fs::write(folder.path().join("x.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(folder.path().join("no.png"), "secret").unwrap();
        let files = Files::open(folder.path()).unwrap();
        (folder, files)
    }

    #[test]
    fn latex_knows_every_diagram() {
        assert_eq!(fuku_latex::DIAGRAMS, fuku_diagram::KINDS);
    }

    #[test]
    fn citations_lead_to_the_list_of_sources() {
        let (_folder, files) = project();
        let text =
            "x [[a\\_b 100\\%.txt:2]] y [[a_b 100%.txt:1-3]] [[b.docx:1]] [[a_b 100%.txt:2]]";
        let prepared = read(&tidy(text), &files).unwrap();
        assert_eq!(
            prepared.source.text,
            "x \\fukucite{1}{2-2}{dòng 2} y \\fukucite{1}{1-3}{dòng 1–3} \\fukucite{2}{1-1}{đoạn 1} \\fukucite{1}{2-2}{dòng 2}"
        );
        assert_eq!(
            prepared.end,
            "\\begin{sources}\n\\fukusource{1}{2-2,1-3}{a\\_b 100\\%.txt}\n\\fukusource{2}{1-1}{b.docx}\n\\end{sources}\n"
        );
        assert_eq!(prepared.sources, ["a_b 100%.txt", "b.docx"]);
        assert_eq!(read("x", &files).unwrap().end, "");
    }

    #[test]
    fn pictures_and_diagrams_come_from_fuku() {
        let (_folder, files) = project();
        let text = "\\includegraphics{x.png}\\begin{usecase}\nA -> UC01\nUC01: Mượn sách\n\\end{usecase}\n\\begin{flowchart}\n1 -> 2\n1: A\n2: B\n\\end{flowchart}";
        let prepared = read(text, &files).unwrap();
        let data = archive(&prepared).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let names: Vec<_> = (0..zip.len())
            .map(|index| zip.by_index(index).unwrap().name().unwrap().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "main.tex",
                "document.tex",
                "fuku.sty",
                "picture-1.png",
                "diagram-2.png",
                "diagram-3.png"
            ]
        );
        assert_eq!(
            diagrams(text),
            [
                ("usecase", "A -> UC01\nUC01: Mượn sách".into()),
                ("flowchart", "1 -> 2\n1: A\n2: B".into())
            ]
        );
        assert!(lines(text).iter().all(|line| !line.text.contains("->")));
        for text in [
            "\\includegraphics{no.png}",
            "\\includegraphics{a_b 100\\%.txt}",
            "\\includegraphics{../x.png}",
            "\\begin{usecase}\nA -> UC01\n\\end{usecase}",
            "\\begin{flowchart}\n1 -> 2\n\\end{flowchart}",
        ] {
            assert!(read(text, &files).is_err(), "{text}");
        }
    }

    #[test]
    fn a_rough_copy_fills_pages_in_the_same_way() {
        let text = "\\section{Vai trò}\nBa * vai trò.\n\n\\begin{itemize}\\item Một \\item Hai\\end{itemize}\n\\begin{datatable}{X|X}{Mã & Tên}\nA & Khách \\\\\\hline\nB & Thủ thư \\\\\\hline\n\\end{datatable}\n\\subsection{Cuối}\n\\begin{figure}[H]\\centering\\caption{Hình}\\end{figure}\n";
        assert_eq!(
            rough(text),
            "\n## Vai trò\n\nBa \\* vai trò.\n\n- Một\n- Hai\n\n| Mã | Tên |\n|---|---|\n| A | Khách |\n| B | Thủ thư |\n\n### Cuối\n\nHình\n"
        );
    }

    #[test]
    fn text_is_read_without_its_commands() {
        let text = r"\cover{title={SRS}}
\section{Yêu cầu} % UC99
\subsection[Ngắn]{UC01 – \textbf{Cho} mượn [[a.txt:1]]}\label{sec:UC77}
Đạt $\ge 99{,}5\%$ theo \autoref{sec:x}\\ngay.

\begin{itemize}
\item Một \item Hai
\end{itemize}
\begin{datatable}{W{.1}|X|X}{\textbf{Mã} & A & B}
UC01 & \begin{itemize}\item a & b \\ c\end{itemize} & \textcolor{red}{Có} \\\hline
UC02 & & x \\\hline
\end{datatable}
\begin{tabularx}{\linewidth}{lX}
\toprule
Mã & Tên \\ \midrule
BR01 & 5\% \& \makecell[l]{x\\y} \\
\bottomrule
\end{tabularx}
\begin{tikzpicture}\node {UC55};\end{tikzpicture}
Hết";
        let found = lines(text);
        let texts: Vec<_> = found.iter().map(|line| &line.text[..]).collect();
        assert_eq!(
            texts,
            [
                "Yêu cầu",
                "UC01 – Cho mượn [nguồn]",
                "Đạt ≥ 99,5% theo [mục] ngay.",
                "Một",
                "Hai",
                "UC01 | a b c | Có",
                "UC02 |  | x",
                "BR01 | 5% & x y",
                "Hết"
            ]
        );
        let kinds: Vec<_> = found
            .iter()
            .map(|line| (line.heading(), line.table))
            .collect();
        assert_eq!(kinds[1], (true, None));
        assert_eq!(kinds[6..8], [(false, Some(1)), (false, Some(2))]);
    }
}
