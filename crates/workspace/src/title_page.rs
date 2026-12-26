//! What stands before the first chapter of a document in LaTeX: its cover, the history of its changes, its tables of
//! contents. Where something is left out, the lines stay, so that problems are still reported for the right ones.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    ops::Range,
    sync::LazyLock,
};

use fuku_latex::escape;
use fuku_template::house::{Change, Columns, Needs, Role, is_front};
use regex::Regex;

use crate::{
    latex::{HIDDEN, after_option, end_of, first_table, group, level, plain},
    preface::{Opening, UNKNOWN, is_missing},
};

/// The names that `\cover` has for facts.
pub(crate) const KEYS: [(&str, Role); 12] = [
    ("title", Role::Title),
    ("project", Role::Project),
    ("customer", Role::Customer),
    ("organisation", Role::Company),
    ("code", Role::Code),
    ("projectcode", Role::ProjectCode),
    ("version", Role::Version),
    ("date", Role::Date),
    ("status", Role::Status),
    ("author", Role::Author),
    ("reviewer", Role::Reviewer),
    ("approver", Role::Approver),
];
/// Letters of a line that can name a table.
const LONGEST_NAME: usize = 200;

struct Table {
    /// With the line above that names it.
    whole: Range<usize>,
    /// The rows below the names of the columns.
    body: Range<usize>,
    names: Vec<String>,
    rows: Vec<Row>,
    /// Whether its name or the line above says that it does not belong to the content.
    front: bool,
}

struct Row {
    whole: Range<usize>,
    cells: Vec<Range<usize>>,
}

pub(crate) struct TitlePage<'a> {
    text: &'a str,
    /// The same without comments and code, with all places where they are in the text.
    bare: String,
    /// Everything that only names the document and can stand on a cover instead.
    names: Option<Range<usize>>,
    /// Where `\cover` ends, for facts that it does not have yet.
    cover: Option<usize>,
    facts: Facts,
    history: Option<(Table, Columns)>,
    /// Where the first chapter begins.
    end: usize,
    paper: bool,
}

/// Where the text has them.
type Facts = Vec<(Role, Range<usize>)>;

/// Where a part of a text stands in it.
fn place(text: &str, part: &str) -> Range<usize> {
    let start = part.as_ptr() as usize - text.as_ptr() as usize;
    start..start + part.len()
}

fn blank(text: &mut [u8], place: Range<usize>) {
    for byte in &mut text[place] {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

/// Everything that LaTeX does not read as text becomes spaces.
fn bare(text: &str) -> String {
    static COMMENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)(?:^|[^\\])(%.*)$").unwrap());
    let mut bytes = text.as_bytes().to_vec();
    for name in fuku_diagram::KINDS.into_iter().chain(HIDDEN) {
        let (begin, end) = (format!("\\begin{{{name}}}"), format!("\\end{{{name}}}"));
        let mut from = 0;
        while let Some(start) = text[from..].find(&begin).map(|start| from + start) {
            let length = text[start..].find(&end).map(|length| length + end.len());
            from = length.map_or(text.len(), |length| start + length);
            blank(&mut bytes, start..from);
        }
    }
    for found in COMMENT.captures_iter(text) {
        blank(
            &mut bytes,
            found.get(1).expect("it is always there").range(),
        );
    }
    String::from_utf8(bytes).expect("whole letters were replaced")
}

/// The parts of `title={A}, project={B}`, with the places of their values.
fn pairs(text: &str) -> Vec<(&str, &str)> {
    let mut ends = Vec::new();
    let (mut depth, mut escaped) = (0, false);
    for (index, char) in text.char_indices() {
        match char {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => ends.push(index),
            _ => {}
        }
    }
    ends.push(text.len());
    let mut start = 0;
    let parts = ends.into_iter().map(|end| {
        let part = &text[start..end];
        start = end + 1;
        part
    });
    let pair = |part: &'_ str| -> Option<(Range<usize>, Range<usize>)> {
        let (key, value) = part.split_once('=')?;
        let value = value.trim();
        let inner = group(value).filter(|(_, rest)| rest.trim().is_empty());
        let value = inner.map_or(value, |(inner, _)| inner);
        Some((place(text, key.trim()), place(text, value)))
    };
    let found: Vec<_> = parts.filter_map(pair).collect();
    found
        .into_iter()
        .map(|(key, value)| (&text[key], &text[value]))
        .collect()
}

/// What a title of a short document looks like: `\begin{center}{\Large\bfseries Title}\end{center}`.
fn headline(bare: &str) -> Option<(Range<usize>, Range<usize>)> {
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^\s*(?:\\setup\s*\{[^{}]*\}\s*)?(?:\\thispagestyle\s*\{\w*\}\s*)?\\begin\{center\}",
        )
        .unwrap()
    });
    static LOOKS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\s|\\(?:large|Large|LARGE|huge|Huge|bfseries|centering)\b|\\(?:color|setstretch|textbf|MakeUppercase)\s*\{)+").unwrap()
    });
    static NOTHING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\s|\\\\(?:\[[^\]]*\])?|\\par\b|\\vspace\*?\s*\{[^{}]*\})*$").unwrap()
    });
    let begin = BEFORE.find(bare)?;
    let whole_start = begin.end() - "\\begin{center}".len();
    let length = bare[begin.end()..].find("\\end{center}")?;
    let inner = &bare[begin.end()..begin.end() + length];
    let (first, rest) = match group(inner) {
        Some(parts) => parts,
        None => (inner.split("\\\\").next().unwrap_or_default(), ""),
    };
    let marks = LOOKS.find(first).map_or(0, |marks| marks.end());
    let words = first[marks..]
        .trim_end()
        .trim_end_matches("\\par")
        .trim_end_matches('}')
        .trim_end();
    let only = NOTHING.is_match(rest) && !plain(words).is_empty();
    let whole = whole_start..begin.end() + length + "\\end{center}".len();
    only.then(|| (whole, place(bare, words)))
}

/// The line right above a place, if it names what stands there.
fn named_above(bare: &str, start: usize) -> Option<Range<usize>> {
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\n\s*\n|\\(?:clearpage|newpage|tableofcontents)\b").unwrap());
    let before = bare[..start].trim_end();
    let from = BREAK
        .find_iter(before)
        .last()
        .map_or(0, |found| found.end());
    let name = before[from..].trim_start();
    let is = name.len() < LONGEST_NAME && is_front(plain(name).trim_end_matches(':'));
    is.then(|| place(bare, name))
}

fn tables(bare: &str) -> Vec<Table> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some((start, name)) = first_table(&bare[from..]) {
        let start = from + start;
        let inside = start + format!("\\begin{{{name}}}").len();
        let stop = inside + end_of(&bare[inside..], name);
        from = (stop + format!("\\end{{{name}}}").len()).min(bare.len());
        found.extend(table(bare, name, start..from, inside..stop));
    }
    found
}

fn table(bare: &str, name: &str, whole: Range<usize>, inside: Range<usize>) -> Option<Table> {
    let text = &bare[inside];
    let mut rest = after_option(text);
    let option = &text[..text.len() - rest.len()];
    let groups = if matches!(name, "tabularx" | "tabular*" | "xltabular") {
        2
    } else {
        1
    };
    for _ in 0..groups {
        (_, rest) = group(rest)?;
    }
    let names = |row: &str| -> Vec<String> {
        let cells = cells(row).into_iter().map(|cell| plain(&row[cell]));
        cells.collect()
    };
    let (names, body) = if name == "datatable" {
        let (head, rest) = group(rest)?;
        (names(head), rest)
    } else {
        // Those with rows that are repeated on every page are not made for this.
        let (head, end) = first_row(rest).filter(|_| !rest.contains("\\endhead"))?;
        (names(head), &rest[end..])
    };
    let body = place(bare, body);
    let above = named_above(bare, whole.start);
    let front = above.is_some() || is_front(&plain(option.trim().trim_matches(['[', ']'])));
    Some(Table {
        whole: above.map_or(whole.start, |above| above.start)..whole.end,
        rows: rows(bare, body.clone()),
        body,
        names,
        front,
    })
}

/// The first row of a table and where the next one begins.
fn first_row(text: &str) -> Option<(&str, usize)> {
    let mut end = None;
    level(text, |at, rest| {
        if end.is_none() && rest.starts_with("\\\\") {
            end = Some(at);
        }
    });
    end.map(|end| (&text[..end], end + 2))
}

fn cells(row: &str) -> Vec<Range<usize>> {
    let mut ends = Vec::new();
    level(row, |at, rest| {
        if rest.starts_with('&') {
            ends.push(at);
        }
    });
    ends.push(row.len());
    let mut start = 0;
    let cell = |end| {
        let cell = start..end;
        start = end + 1;
        cell
    };
    ends.into_iter().map(cell).collect()
}

fn rows(bare: &str, body: Range<usize>) -> Vec<Row> {
    static LINES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\s|\\(?:hline|toprule|midrule|bottomrule|tabularnewline)\b|\\(?:cline|cmidrule|rowcolor)\s*(?:\[[^\]]*\])?\{[^{}]*\}|\[[-\d.]+\w+\])+").unwrap()
    });
    let mut found = Vec::new();
    let mut at = body.start;
    while at < body.end {
        let left = &bare[at..body.end];
        let start = at + LINES.find(left).map_or(0, |lines| lines.end());
        let left = &bare[start..body.end];
        let (row, next) = first_row(left).unwrap_or((left, left.len()));
        if !row.trim().is_empty() {
            let cells = cells(row).into_iter();
            found.push(Row {
                whole: start..start + row.trim_end().len(),
                cells: cells
                    .map(|cell| start + cell.start..start + cell.end)
                    .collect(),
            });
        }
        at = start + next.max(1);
    }
    found
}

impl<'a> TitlePage<'a> {
    pub fn read(text: &'a str) -> Self {
        static HEADING: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\\(?:chapter|section|subsection|subsubsection|paragraph)\*?\s*(?:\[[^\]]*\])?\s*\{").unwrap()
        });
        let bare = bare(text);
        let chapter = HEADING.find_iter(&bare).find(|found| {
            let words = group(&bare[found.end() - 1..]).map_or("", |(words, _)| words);
            !is_front(&plain(words))
        });
        let end = chapter.map_or(bare.len(), |found| found.start());
        let cover = cover(&bare[..end]);
        let headline = headline(&bare[..end]);
        // Official papers have the motto of the country above their name, and they keep their own form.
        let first = plain(&bare[..end]).to_lowercase();
        let paper = cover.is_none()
            && (first.contains("cộng hòa xã hội") || first.contains("cộng hoà xã hội"));
        let covered = cover.as_ref().map(|(whole, _)| whole.end - 1);
        let (names, facts) = match (cover, headline) {
            (Some((whole, facts)), _) => (Some(whole), facts),
            (None, Some((whole, title))) => (Some(whole), vec![(Role::Title, title)]),
            (None, None) => (None, Vec::new()),
        };
        let history = tables(&bare).into_iter().find_map(|table| {
            let columns = Columns::of(&table.names)?;
            (table.front || table.whole.start < end).then_some((table, columns))
        });
        Self {
            text,
            bare,
            names,
            cover: covered,
            facts,
            history,
            end,
            paper,
        }
    }

    fn value(&self, place: &Range<usize>) -> String {
        known(&self.text[place.clone()])
    }

    /// Facts that Fuku's own look has a place for.
    pub fn roles(&self) -> BTreeSet<Role> {
        match self.cover {
            Some(_) => Role::ALL.into(),
            None => self.facts.iter().map(|(role, _)| *role).collect(),
        }
    }

    /// Whether Fuku's own look has a place for the history.
    pub fn takes_history(&self) -> bool {
        self.cover.is_some() || self.history.is_some()
    }

    /// The text with a history that the user keeps outside of it, behind the cover.
    pub fn with_history(&self, changes: &[Change]) -> String {
        let Some(end) = self
            .cover
            .filter(|_| self.history.is_none() && !changes.is_empty())
        else {
            return self.text.into();
        };
        let row = |change: &Change| {
            let Change {
                version,
                date,
                content,
                author,
                ..
            } = change;
            let cells = [version, date, content, author].map(|text| written(text));
            format!("{} \\\\\\hline ", cells.join(" & "))
        };
        let rows: String = changes.iter().map(row).collect();
        // All on the line of the cover, so that the others keep their numbers.
        let table = format!(
            "\\section*{{Lịch sử thay đổi}} \\begin{{datatable}}{{W{{.14}}|W{{.18}}|X|W{{.22}}}}{{\\textbf{{Phiên bản}} & \\textbf{{Ngày}} & \\textbf{{Nội dung thay đổi}} & \\textbf{{Người thực hiện}}}} {rows}\\end{{datatable}}\\clearpage "
        );
        let (before, after) = self.text.split_at(end + 1);
        format!("{before}{table}{after}")
    }

    /// The rows of the history. Those that stay the same stay as they are.
    fn rewritten(&self, table: &Table, columns: &Columns, changes: &[Change]) -> String {
        let old = self.changes().unwrap_or_default();
        let samples: Vec<String> = table.rows.first().map_or(Vec::new(), |row| {
            let cells = row.cells.iter();
            cells.map(|cell| plain(&self.text[cell.clone()])).collect()
        });
        // What stands between two rows.
        let between = match &table.rows[..] {
            [one, other, ..] => &self.text[one.whole.end..other.whole.start],
            [one] => &self.text[one.whole.end..table.body.end],
            [] => " \\\\\\hline\n",
        };
        let row = |(index, change): (usize, &Change)| {
            let known_row = table.rows.get(index);
            if let Some(row) = known_row.filter(|_| old.get(index) == Some(change)) {
                return self.text[row.whole.clone()].to_string();
            }
            let texts = columns.write(changes, index, &samples);
            let cells = texts.iter().enumerate().map(|(at, text)| {
                let before = known_row.and_then(|row| row.cells.get(at));
                let before = before.map(|cell| &self.text[cell.clone()]);
                match before.filter(|cell| known(cell).is_empty()) {
                    Some(cell) if text.is_empty() => cell.trim().to_string(),
                    _ => written(text),
                }
            });
            cells.collect::<Vec<_>>().join(" & ")
        };
        let rows: Vec<String> = changes.iter().enumerate().map(row).collect();
        rows.join(between)
    }
}

/// The place of `\cover{...}`, and those of the facts in it.
fn cover(bare: &str) -> Option<(Range<usize>, Facts)> {
    let start = bare.find("\\cover")?;
    let (inner, rest) = group(&bare[start + "\\cover".len()..])?;
    let fact = |(key, value): (&str, &str)| {
        let role = KEYS.iter().find(|(known, _)| *known == key)?.1;
        Some((role, place(bare, value)))
    };
    let facts = pairs(inner).into_iter().filter_map(fact).collect();
    Some((start..place(bare, rest).start, facts))
}

/// How words stand in the text. Dates need no places where a line may end.
fn written(text: &str) -> String {
    escape(text).replace("/\\allowbreak{}", "/")
}

/// The words, and nothing for "Cần bổ sung" and the like. `\today` is not known before the document is made.
fn known(text: &str) -> String {
    let text = plain(text);
    if is_missing(&text) {
        String::new()
    } else {
        text
    }
}

impl Opening for TitlePage<'_> {
    fn paper(&self) -> bool {
        self.paper
    }

    fn values(&self) -> BTreeMap<Role, String> {
        let mut values = BTreeMap::new();
        for (role, place) in &self.facts {
            let old: &mut String = values.entry(*role).or_default();
            if old.is_empty() {
                *old = self.value(place);
            }
        }
        values
    }

    fn changes(&self) -> Option<Vec<Change>> {
        let (table, columns) = self.history.as_ref()?;
        let read = |row: &Row| {
            let cells: Vec<String> = row.cells.iter().map(|cell| self.value(cell)).collect();
            columns.read(&cells)
        };
        Some(table.rows.iter().map(read).collect())
    }

    fn change(&self, values: &BTreeMap<Role, String>, changes: &[Change]) -> String {
        let mut places: Vec<(Range<usize>, String)> = Vec::new();
        for (role, place) in &self.facts {
            let Some(new) = values.get(role).map(|new| new.trim()) else {
                continue;
            };
            if new != self.value(place) {
                let new = if new.is_empty() { UNKNOWN } else { new };
                places.push((place.clone(), written(new)));
            }
        }
        let mut more = String::new();
        for (key, role) in KEYS {
            let new = values.get(&role).map_or("", |new| new.trim());
            if !new.is_empty() && self.facts.iter().all(|(known, _)| *known != role) {
                let _ = write!(more, ", {key}={{{}}}", written(new));
            }
        }
        places.extend(self.cover.map(|end| (end..end, more)));
        if let Some((table, columns)) = &self.history
            && self.changes().is_some_and(|old| old != changes)
        {
            let rows = self.rewritten(table, columns, changes);
            let place = match (table.rows.first(), table.rows.last()) {
                (Some(first), Some(last)) => first.whole.start..last.whole.end,
                _ => table.body.start..table.body.end,
            };
            let rows = match table.rows.is_empty() {
                true if !rows.is_empty() => format!("\n{rows} \\\\\\hline\n"),
                _ => rows,
            };
            places.push((place, rows));
        }
        places.sort_by_key(|(place, _)| place.start);
        let mut text = self.text.to_string();
        for (place, new) in places.into_iter().rev() {
            text.replace_range(place, &new);
        }
        text
    }

    fn full_title(&self, values: &BTreeMap<Role, String>) -> String {
        let title = values.get(&Role::Title);
        title.map_or("", |title| title.trim()).into()
    }

    fn has_contents(&self) -> bool {
        self.bare.contains("\\tableofcontents")
    }

    /// All of this is a matter of the file that the document follows, whatever it has a place for. Only the history stays
    /// when there is none.
    fn leave(&self, needs: &Needs, _contents: bool) -> String {
        static PAGES: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\\(?:clearpage|cleardoublepage|newpage|pagebreak(?:\[\d\])?)(?:[^a-zA-Z@]|$)|\\(?:thispagestyle|pagestyle|pagenumbering)\s*\{[^{}]*\}|\\setcounter\s*\{page\}\s*\{[^{}]*\}").unwrap()
        });
        static LISTS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\\(?:tableofcontents|listoffigures|listoftables)\b(?:\s*\\(?:clearpage|newpage)\b)?").unwrap()
        });
        if self.paper {
            return self.text.into();
        }
        let mut gone: Vec<Range<usize>> = self.names.clone().into_iter().collect();
        gone.extend(LISTS.find_iter(&self.bare).map(|found| found.range()));
        if let Some((table, _)) = self.history.as_ref().filter(|_| !needs.history.is_empty()) {
            gone.push(table.whole.clone());
        }
        let front = PAGES.find_iter(&self.bare[..self.end]);
        // The sign behind the name of a command stays.
        gone.extend(front.map(|found| {
            let kept = found
                .as_str()
                .ends_with(|char: char| !matches!(char, '}' | ']') && !char.is_ascii_alphabetic());
            let kept = if kept {
                found.as_str().chars().last().map_or(0, char::len_utf8)
            } else {
                0
            };
            found.start()..found.end() - kept
        }));
        let mut bytes = self.text.as_bytes().to_vec();
        for place in gone {
            blank(&mut bytes, place);
        }
        let text = String::from_utf8(bytes).expect("whole letters were replaced");
        // What stands behind the history, such as its label.
        text.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use fuku_template::house::Field;

    use super::*;

    const SRS: &str = r"\cover{title={Đặc tả yêu cầu}, kind={Tài liệu SRS}, project={Thư viện \& kho}, version={0.2}, date={\today}, author={Cần bổ sung}}
\section*{Lịch sử thay đổi} % mới
\begin{datatable}{W{.15}|W{.2}|X|W{.2}}{\textbf{Phiên bản} & \textbf{Ngày} & \textbf{Nội dung} & \textbf{Người viết}}
0.1 & 20/12/2026 & Tạo mới [[a.txt:1]] & Hoa \\\hline
0.2 & 24/12/2026 & Thêm \textbf{UC05} & Cần bổ sung \\\hline
\end{datatable}
\clearpage
\tableofcontents
\clearpage

\section{Giới thiệu}
\begin{datatable}{X|X}{Phiên bản & Mô tả}
2.0 & Máy chủ \\\hline
\end{datatable}
\clearpage
Hết.
";

    fn needs(history: bool) -> Needs {
        Needs {
            roles: Role::ALL.into(),
            history: history.then_some(Field::Content).into_iter().collect(),
        }
    }

    #[test]
    fn a_cover_tells_what_a_document_is() {
        let page = TitlePage::read(SRS);
        let values = page.values();
        let value = |role: Role| values.get(&role).map(String::as_str);
        assert_eq!(value(Role::Title), Some("Đặc tả yêu cầu"));
        assert_eq!(value(Role::Project), Some("Thư viện & kho"));
        assert_eq!(value(Role::Version), Some("0.2"));
        assert_eq!(
            (value(Role::Date), value(Role::Author)),
            (Some(""), Some(""))
        );
        assert_eq!(value(Role::Approver), None);
        let changes = page.changes().unwrap();
        assert_eq!(changes.len(), 2);
        assert_eq!(
            (&changes[1].content[..], &changes[1].author[..]),
            ("Thêm UC05", "")
        );
        assert!(page.has_contents() && !page.paper());
    }

    #[test]
    fn facts_change_where_they_stand() {
        let page = TitlePage::read(SRS);
        let mut values = page.values();
        let mut changes = page.changes().unwrap();
        assert_eq!(page.change(&values, &changes), SRS);
        values.insert(Role::Title, "SRS 100%".into());
        values.insert(Role::Author, "Hà".into());
        values.insert(Role::Approver, "Minh".into());
        changes.push(Change {
            version: "0.3".into(),
            date: "25/12/2026".into(),
            content: "Sửa & bỏ".into(),
            ..Change::default()
        });
        let text = page.change(&values, &changes);
        assert!(text.contains(r"title={SRS 100\%}"), "{text}");
        assert!(text.contains("author={Hà}, approver={Minh}}\n"), "{text}");
        assert!(
            text.contains(
                "0.1 & 20/12/2026 & Tạo mới [[a.txt:1]] & Hoa \\\\\\hline\n0.2 & 24/12/2026"
            ),
            "{text}"
        );
        assert!(
            text.contains("\\\\\\hline\n0.3 & 25/12/2026 & Sửa \\& bỏ &  \\\\\\hline\n\\end"),
            "{text}"
        );
        let again = TitlePage::read(&text);
        assert_eq!(again.changes().unwrap(), changes);
        assert_eq!(again.values()[&Role::Author], "Hà");
    }

    #[test]
    fn a_history_that_the_user_keeps_comes_behind_the_cover() {
        let change = Change {
            version: "1.0".into(),
            date: "26/12/2026".into(),
            content: "Tạo mới".into(),
            ..Change::default()
        };
        let text = "\\cover{title={SRS}}\n\\section{A}\n";
        let page = TitlePage::read(text);
        assert!(page.takes_history() && page.roles().contains(&Role::Approver));
        let with = page.with_history(std::slice::from_ref(&change));
        assert_eq!(with.lines().nth(1), Some("\\section{A}"));
        let changes = TitlePage::read(&with).changes().unwrap();
        assert_eq!(changes, std::slice::from_ref(&change));
        assert_eq!(page.with_history(&[]), text);
        // It stands in the text already, or there is no page for it.
        let known = TitlePage::read(SRS).with_history(std::slice::from_ref(&change));
        assert_eq!(known, SRS);
        let page = TitlePage::read("\\section{A}\n");
        assert!(!page.takes_history() && page.roles().is_empty());
        assert_eq!(page.with_history(&[change]), "\\section{A}\n");
    }

    #[test]
    fn a_sample_takes_the_pages_before_the_text() {
        let page = TitlePage::read(SRS);
        let left = page.leave(&needs(true), true);
        assert_eq!(left.lines().count(), SRS.lines().count());
        assert_eq!(
            left.lines()
                .position(|line| line == "\\section{Giới thiệu}"),
            Some(10)
        );
        assert!(
            left[..left.find("\\section{").unwrap()].trim().is_empty(),
            "{left}"
        );
        // Later pages end where the document says it.
        assert!(left.contains("\\clearpage\nHết.") && left.contains("Máy chủ"));
        let left = page.leave(&needs(false), true);
        assert!(
            left.contains("\\section*{Lịch sử thay đổi}") && !left.contains("\\cover"),
            "{left}"
        );
    }

    #[test]
    fn short_documents_only_have_a_title() {
        let text = "\\begin{center}{\\Large\\bfseries Biên bản họp}\\\\[4pt]\\end{center}\n\nTóm tắt.\n\n\\section{Nội dung}\n";
        let page = TitlePage::read(text);
        assert_eq!(page.values()[&Role::Title], "Biên bản họp");
        assert_eq!(
            page.leave(&needs(true), false).trim_start(),
            "Tóm tắt.\n\n\\section{Nội dung}"
        );
        let values = [(Role::Title, "Họp giao ban".to_string())].into();
        assert!(
            page.change(&values, &[])
                .starts_with("\\begin{center}{\\Large\\bfseries Họp giao ban}")
        );
        for text in [
            "\\section{Một}\nX",
            "X",
            "\\begin{center}Hình\\end{center}\\includegraphics{a.png}",
        ] {
            let page = TitlePage::read(text);
            assert!(page.changes().is_none(), "{text}");
        }
    }

    #[test]
    fn official_papers_stay_as_they_are() {
        let text = "\\begin{center}{\\bfseries CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM}\\\\Độc lập -- Tự do -- Hạnh phúc\\end{center}\n\\clearpage\n\\section{Căn cứ}\n";
        let page = TitlePage::read(text);
        assert!(page.paper());
        assert_eq!(page.leave(&needs(true), true), text);
    }

    #[test]
    fn a_history_can_have_another_form() {
        let text = "\\cover{title=SRS}\n\\begin{center}\\textbf{LỊCH SỬ THAY ĐỔI}\\end{center}\n\\begin{tabularx}{\\linewidth}{|l|l|X|}\\hline\nNgày & Phiên bản & Mô tả \\\\ \\hline\n1/2/2026 & 1.0 & Tạo mới \\\\ \\hline\n\\end{tabularx}\n\n\\section{A}\n";
        let page = TitlePage::read(text);
        let changes = page.changes().unwrap();
        assert_eq!(
            (&changes[0].date[..], &changes[0].content[..]),
            ("1/2/2026", "Tạo mới")
        );
        let left = page.leave(&needs(true), true);
        assert_eq!(left.trim(), "\\section{A}");
        assert_eq!(page.values()[&Role::Title], "SRS");
    }
}
