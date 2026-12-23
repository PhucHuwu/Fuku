//! One document in the making. Everything here is saved after every step.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    pack::{Pack, SectionView, Shape},
    source::{Passage, Source},
};

/// The user's answers count as a source with this id.
pub const ANSWERS: &str = "HD";

/// Content of a section: field → text, table → rows.
pub type Entry = BTreeMap<String, Text>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    Text(String),
    Rows(Vec<Entry>),
}

impl Text {
    pub fn as_text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Rows(_) => "",
        }
    }

    pub fn as_rows(&self) -> &[Entry] {
        match self {
            Self::Text(_) => &[],
            Self::Rows(rows) => rows,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub pack: String,
    /// Seconds since 1970.
    pub changed: u64,
    /// What the user filled in about the document, by field.
    #[serde(default)]
    pub info: BTreeMap<String, String>,
    #[serde(default)]
    pub sources: Vec<Source>,
    /// None until the agent has read the sources.
    #[serde(default)]
    pub questions: Option<Vec<Question>>,
    #[serde(default)]
    pub outline: Option<Outline>,
    #[serde(default)]
    pub sections: BTreeMap<String, Section>,
    /// The last number given out for each kind of id. Numbers are never used again.
    #[serde(default)]
    pub counters: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub text: String,
    /// Why the answer matters.
    pub why: String,
    pub options: Vec<String>,
    #[serde(default)]
    pub answer: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub title: String,
    pub items: Vec<Planned>,
}

/// An item of the outline that will be written, such as a use case.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    /// Such as `UC01`. Stays the same for good. Empty for a new item.
    #[serde(default)]
    pub id: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub content: Entry,
    /// Ids of the passages it is based on.
    pub sources: Vec<String>,
    /// Statements that no source backs up.
    pub assumptions: Vec<String>,
    /// Counts the changes, so that test cases can tell when they are out of date.
    pub version: u32,
    pub approved: bool,
}

/// A section to write, with what is known about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub title: String,
    pub shape: Shape,
    pub planned: Option<Planned>,
}

impl Project {
    /// All sections in the order of the document.
    pub fn targets(&self, pack: &Pack) -> Vec<Target> {
        let fixed = |section: SectionView| Target {
            id: section.id,
            title: section.title,
            shape: section.shape,
            planned: None,
        };
        let (before, after) = pack.sections();
        let mut targets: Vec<Target> = before.into_iter().map(fixed).collect();
        targets.extend(self.planned().map(|planned| Target {
            id: planned.id.clone(),
            title: format!("{} – {}", planned.id, planned.title),
            shape: pack.unit(),
            planned: Some(planned.clone()),
        }));
        targets.extend(after.into_iter().map(fixed));
        targets
    }

    pub fn target(&self, pack: &Pack, id: &str) -> Option<Target> {
        self.targets(pack)
            .into_iter()
            .find(|target| target.id == id)
    }

    pub fn planned(&self) -> impl Iterator<Item = &Planned> {
        let groups = self.outline.iter().flat_map(|outline| &outline.groups);
        groups.flat_map(|group| &group.items)
    }

    pub fn next_id(&mut self, prefix: &str) -> String {
        let counter = self.counters.entry(prefix.into()).or_default();
        *counter += 1;
        match prefix {
            "TL" => format!("{prefix}{counter}"),
            _ => format!("{prefix}{counter:02}"),
        }
    }

    /// The user's answers as a source, so that requirements can refer to them.
    pub fn answers(&self) -> Option<Source> {
        let questions = self.questions.iter().flatten();
        let passages: Vec<Passage> = questions
            .filter(|question| !question.answer.trim().is_empty())
            .map(|question| Passage {
                id: format!("{ANSWERS}.{}", question.id),
                text: format!("Hỏi: {}\nĐáp: {}", question.text, question.answer.trim()),
                ..Passage::default()
            })
            .collect();
        (!passages.is_empty()).then(|| Source {
            id: ANSWERS.into(),
            name: "Câu trả lời của người dùng".into(),
            passages,
        })
    }

    pub fn all_sources(&self) -> Vec<Source> {
        self.sources.iter().cloned().chain(self.answers()).collect()
    }

    /// Ids that do not belong to any passage.
    pub fn unknown_sources<'a>(&self, ids: impl IntoIterator<Item = &'a String>) -> Vec<String> {
        let sources = self.all_sources();
        let known: HashSet<&str> = sources
            .iter()
            .flat_map(|source| &source.passages)
            .map(|passage| passage.id.as_str())
            .collect();
        let unknown: BTreeSet<&String> = ids
            .into_iter()
            .filter(|id| !known.contains(id.as_str()))
            .collect();
        unknown.into_iter().cloned().collect()
    }

    /// Titles of the sections that refer to a source.
    pub fn uses_of(&self, pack: &Pack, source: &str) -> Vec<String> {
        let prefix = format!("{source}.");
        let cites = |id: &String| id.starts_with(&prefix);
        self.targets(pack)
            .into_iter()
            .filter(|target| {
                let planned = target.planned.iter().flat_map(|planned| &planned.sources);
                let section = self.sections.get(&target.id);
                planned
                    .chain(section.iter().flat_map(|section| &section.sources))
                    .any(cites)
                    || section.is_some_and(|section| {
                        row_sources(&target.shape, &section.content)
                            .iter()
                            .any(cites)
                    })
            })
            .map(|target| target.title)
            .collect()
    }

    /// Replaces the outline. New items get an id; ids that Fuku never gave out are not accepted.
    pub fn set_outline(&mut self, mut outline: Outline, prefix: &str) -> Result<(), String> {
        let known: HashSet<String> = self.planned().map(|planned| planned.id.clone()).collect();
        let mut seen = HashSet::new();
        outline.groups.retain(|group| !group.items.is_empty());
        for group in &mut outline.groups {
            group.title = one_line(&group.title);
            if group.title.is_empty() {
                return Err("Mỗi nhóm cần có tên.".into());
            }
            for item in &mut group.items {
                item.title = one_line(&item.title);
                if item.title.is_empty() {
                    return Err(format!("Nhóm \"{}\" có một mục chưa có tên.", group.title));
                }
                if item.id.is_empty() {
                    item.id = self.next_id(prefix);
                } else if !known.contains(&item.id) {
                    return Err(format!(
                        "Dàn ý cũ không có mã {}. Mục mới thì để trống mã.",
                        item.id
                    ));
                }
                if !seen.insert(item.id.clone()) {
                    return Err(format!("Mã {} bị dùng hai lần.", item.id));
                }
            }
        }
        for id in known.difference(&seen) {
            self.sections.remove(id);
        }
        self.outline = Some(outline);
        Ok(())
    }

    /// Saves the content of a section after checking it. The message lists every problem at once.
    pub fn save_section(
        &mut self,
        target: &Target,
        mut content: Entry,
        sources: Vec<String>,
        assumptions: Vec<String>,
        strict: bool,
    ) -> Result<(), String> {
        let mut problems = Vec::new();
        check(&target.shape, &mut content, strict, &mut problems);
        let rows = row_sources(&target.shape, &content);
        let sources = unique(sources);
        let unknown = self.unknown_sources(sources.iter().chain(&rows));
        if !unknown.is_empty() {
            problems.push(format!("Không có đoạn nào mang mã {}.", unknown.join(", ")));
        }
        let assumptions: Vec<String> =
            unique(assumptions.iter().map(|text| one_line(text)).collect());
        let rows_cite = target
            .shape
            .tables
            .iter()
            .any(|table| table.citations.is_some());
        if strict && sources.is_empty() && assumptions.is_empty() && !rows_cite {
            problems.push("Cần ghi mã đoạn nguồn vào sources. Nếu không có nguồn nào thì ghi điều đã giả định vào assumptions.".into());
        }
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        self.number_rows(target, &mut content);
        let version = self
            .sections
            .get(&target.id)
            .map_or(0, |section| section.version);
        self.sections.insert(
            target.id.clone(),
            Section {
                content,
                sources,
                assumptions,
                version: version + 1,
                approved: false,
            },
        );
        Ok(())
    }

    /// Gives an id to rows that are requirements. Rows keep the ids they had.
    fn number_rows(&mut self, target: &Target, content: &mut Entry) {
        for table in &target.shape.tables {
            let (Some(code), Some(prefix)) = (&table.code, &table.prefix) else {
                continue;
            };
            let old = self.sections.get(&target.id);
            let old_rows = old.and_then(|section| section.content.get(&table.name));
            let mut free: HashSet<String> = old_rows
                .iter()
                .flat_map(|rows| rows.as_rows())
                .filter_map(|row| row.get(code))
                .map(|id| id.as_text().to_string())
                .collect();
            if let Some(Text::Rows(rows)) = content.get_mut(&table.name) {
                for row in rows {
                    let id = row.get(code).map(|id| id.as_text().to_string());
                    let id = id.filter(|id| free.remove(id));
                    let id = id.unwrap_or_else(|| self.next_id(prefix));
                    row.insert(code.clone(), Text::Text(id));
                }
            }
        }
    }
}

/// Ids of passages named in the rows of tables.
fn row_sources(shape: &Shape, content: &Entry) -> Vec<String> {
    let mut found = Vec::new();
    for table in &shape.tables {
        if let (Some(column), Some(rows)) = (&table.citations, content.get(&table.name)) {
            for row in rows.as_rows() {
                found.extend(
                    row.get(column)
                        .map_or(Vec::new(), |text| ids(text.as_text())),
                );
            }
        }
    }
    found
}

/// Ids in a cell, such as "TL1.3, TL1.4".
pub fn ids(text: &str) -> Vec<String> {
    let parts = text.split([',', ';', ' ', '\n']).map(str::trim);
    unique(parts.map(Into::into).collect())
}

fn unique(texts: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    texts
        .into_iter()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty() && seen.insert(text.clone()))
        .collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Checks content against the shape of its section and tidies it. The user may leave things empty, the agent may not.
fn check(shape: &Shape, content: &mut Entry, strict: bool, problems: &mut Vec<String>) {
    let mut wanted = HashSet::new();
    for field in &shape.fields {
        wanted.insert(field.name.clone());
        match content.get_mut(&field.name) {
            Some(Text::Text(text)) => {
                *text = if field.long {
                    text.trim_end().into()
                } else {
                    one_line(text)
                };
                if strict && text.trim().is_empty() {
                    problems.push(format!("Trường {} đang trống.", field.name));
                }
            }
            Some(Text::Rows(_)) => problems.push(format!("Trường {} phải là chữ.", field.name)),
            None if strict => problems.push(format!("Thiếu trường {}.", field.name)),
            None => {}
        }
    }
    for table in &shape.tables {
        wanted.insert(table.name.clone());
        let rows = match content.get_mut(&table.name) {
            Some(Text::Rows(rows)) => rows,
            Some(Text::Text(_)) => {
                problems.push(format!("Bảng {} phải là danh sách các dòng.", table.name));
                continue;
            }
            None => {
                if strict {
                    problems.push(format!("Thiếu bảng {}.", table.name));
                }
                continue;
            }
        };
        for (index, row) in rows.iter_mut().enumerate() {
            let place = format!("Bảng {}, dòng {}", table.name, index + 1);
            for column in &table.columns {
                let own = [&table.code, &table.citations];
                let optional = own.contains(&&Some(column.name.clone()));
                match row.get_mut(&column.name) {
                    Some(Text::Text(text)) => {
                        *text = if column.long {
                            text.trim_end().into()
                        } else {
                            one_line(text)
                        };
                        if strict && !optional && text.is_empty() {
                            problems.push(format!("{place}: cột {} đang trống.", column.name));
                        }
                    }
                    Some(Text::Rows(_)) => {
                        problems.push(format!("{place}: cột {} phải là chữ.", column.name));
                    }
                    None if strict && !optional => {
                        problems.push(format!("{place}: thiếu cột {}.", column.name));
                    }
                    None => {}
                }
            }
            for name in row.keys() {
                if !table.columns.iter().any(|column| &column.name == name) {
                    problems.push(format!("{place}: không có cột {name}."));
                }
            }
        }
    }
    for name in content.keys().filter(|name| !wanted.contains(*name)) {
        problems.push(format!("Mục này không có trường {name}."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::srs;

    fn project() -> Project {
        let mut project = Project::default();
        let source = crate::read_source("TL1", "a.txt", "Một\n\nHai\n\nBa".as_bytes()).unwrap();
        project.sources.push(source);
        project
    }

    fn item(id: &str, title: &str) -> Planned {
        Planned {
            id: id.into(),
            title: title.into(),
            summary: String::new(),
            sources: vec!["TL1.2".into()],
        }
    }

    fn outline(items: Vec<Planned>) -> Outline {
        Outline {
            groups: vec![Group {
                title: "Nhóm".into(),
                items,
            }],
        }
    }

    fn row(cells: &[(&str, &str)]) -> Entry {
        cells
            .iter()
            .map(|(name, text)| (name.to_string(), Text::Text(text.to_string())))
            .collect()
    }

    fn nfr(rows: Vec<Entry>) -> Entry {
        Entry::from([("ds_nfr".to_string(), Text::Rows(rows))])
    }

    #[test]
    fn ids_of_the_outline_never_change_or_come_back() {
        let mut project = project();
        project
            .set_outline(outline(vec![item("", "A"), item("", "B")]), "UC")
            .unwrap();
        let ids = |project: &Project| {
            project
                .planned()
                .map(|item| item.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&project), ["UC01", "UC02"]);
        project.sections.insert("UC02".into(), Section::default());
        // B goes, C comes, and C must not be mistaken for B.
        project
            .set_outline(outline(vec![item("", "C"), item("UC01", "A")]), "UC")
            .unwrap();
        assert_eq!(ids(&project), ["UC03", "UC01"]);
        assert!(project.sections.is_empty());
        let error = project
            .set_outline(outline(vec![item("UC09", "D")]), "UC")
            .unwrap_err();
        assert!(error.contains("UC09"), "{error}");
        assert_eq!(ids(&project), ["UC03", "UC01"]);
    }

    #[test]
    fn every_problem_of_a_section_is_reported_at_once() {
        let mut project = project();
        let target = project.target(srs(), "tong-quan").unwrap();
        let content = Entry::from([
            ("boi_canh".to_string(), Text::Text(" ".into())),
            ("la".to_string(), Text::Text("x".into())),
            (
                "ds_vai_tro".to_string(),
                Text::Rows(vec![row(&[("vai_tro", "Lễ tân"), ("tuoi", "3")])]),
            ),
        ]);
        let error = project
            .save_section(&target, content, vec!["TL1.9".into()], vec![], true)
            .unwrap_err();
        for part in [
            "boi_canh đang trống",
            "Thiếu trường rang_buoc",
            "thiếu cột mo_ta_vai_tro",
            "không có cột tuoi",
            "không có trường la",
            "mã TL1.9",
        ] {
            assert!(error.contains(part), "{part} not in {error}");
        }
        assert!(project.sections.is_empty());
    }

    #[test]
    fn requirements_in_tables_keep_their_ids() {
        let mut project = project();
        let target = project.target(srs(), "phi-chuc-nang").unwrap();
        let requirement = |id: &str, text: &str, sources: &str| {
            row(&[
                ("ma_nfr", id),
                ("nhom_nfr", "Hiệu năng"),
                ("yeu_cau_nfr", text),
                ("nguon_nfr", sources),
            ])
        };
        let rows = vec![requirement("", "A", "TL1.1"), requirement("NFR77", "B", "")];
        project
            .save_section(&target, nfr(rows), vec![], vec![], true)
            .unwrap();
        let ids = |project: &Project| -> Vec<String> {
            let rows = &project.sections["phi-chuc-nang"].content["ds_nfr"];
            rows.as_rows()
                .iter()
                .map(|row| row["ma_nfr"].as_text().to_string())
                .collect()
        };
        assert_eq!(ids(&project), ["NFR01", "NFR02"]);
        let rows = vec![
            requirement("NFR02", "B", ""),
            requirement("NFR02", "C", ""),
            requirement("", "D", ""),
        ];
        project
            .save_section(&target, nfr(rows), vec![], vec![], true)
            .unwrap();
        assert_eq!(ids(&project), ["NFR02", "NFR03", "NFR04"]);
        assert_eq!(project.sections["phi-chuc-nang"].version, 2);
        let wrong = vec![requirement("", "A", "TL1.1, TL7.1")];
        let error = project
            .save_section(&target, nfr(wrong), vec![], vec![], true)
            .unwrap_err();
        assert_eq!(error, "Không có đoạn nào mang mã TL7.1.");
    }

    #[test]
    fn answers_can_be_cited_and_uses_are_found() {
        let mut project = project();
        let question = |id: &str, answer: &str| Question {
            id: id.into(),
            text: "Ai dùng?".into(),
            why: String::new(),
            options: vec![],
            answer: answer.into(),
        };
        project.questions = Some(vec![question("1", " "), question("2", "Lễ tân")]);
        let known = ["HD.2".to_string()];
        assert!(project.unknown_sources(&known).is_empty());
        assert_eq!(project.unknown_sources(&["HD.1".to_string()]), ["HD.1"]);
        project
            .set_outline(outline(vec![item("", "A")]), "UC")
            .unwrap();
        assert_eq!(project.uses_of(srs(), "TL1"), ["UC01 – A"]);
        assert!(project.uses_of(srs(), "TL").is_empty());
    }
}
