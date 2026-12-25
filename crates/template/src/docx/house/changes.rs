//! The table with the history of a document.

use std::{collections::BTreeSet, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{Facts, dates};
use crate::{
    docx::{read::DocxFile, text::paragraph_like},
    model::{Item, Row, Table, clean, loose},
    ooxml::dom::{Dom, Node},
};

/// One line of the history. Many forms have a line for every part that was changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub version: String,
    pub date: String,
    pub author: String,
    pub content: String,
    /// The chapters or requirements that it is about.
    pub part: String,
    /// Nothing means that the first version was added, and that later ones modify it.
    pub kind: Option<Kind>,
    /// Where it comes from, such as the number of a request.
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Added,
    Modified,
    Deleted,
}

/// What a history shows of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Version,
    Date,
    Author,
    Content,
    Part,
    Kind,
    Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Index,
    /// The version that was changed.
    Before,
    Version,
    Date,
    /// Added, modified or deleted.
    Kind,
    /// The same in words, for forms that have no letters.
    Reason,
    Part,
    Source,
    Content,
    Author,
    Reviewer,
    Approver,
}

/// The first one that fits counts.
const COLUMNS: [(Column, &str); 12] = [
    (Column::Index, r"stt|số thứ tự|số tt|tt|no|#"),
    (
        Column::Kind,
        r"a\*.*|\*?a\*?, ?m.*|loại(?: thay đổi)?|(?:change )?type|action",
    ),
    (
        Column::Before,
        r"(?:phiên bản|bản) (?:cũ|trước)|(?:old|previous) version",
    ),
    (
        Column::Version,
        r"phiên bản.*|version.*|new version|ver|rev(?:ision)?(?: no)?|lần (?:ban hành|sửa đổi|sửa)",
    ),
    (
        Column::Date,
        r"ngày.*|thời gian|date.*|(?:effective|change|changed|update|updated|revision|issue) date",
    ),
    (
        Column::Author,
        r"người (?:thực hiện|sửa.*|lập|cập nhật|thay đổi|viết|soạn.*|tạo)|tác giả|authors?|(?:changed|updated|modified|prepared|written|made|revised) by|by",
    ),
    (
        Column::Reviewer,
        r"người (?:kiểm tra|review|rà soát|xem xét)|reviewers?|(?:reviewed|checked) by",
    ),
    (
        Column::Approver,
        r"(?:người )?(?:phê )?duyệt|approvers?|approved by",
    ),
    (
        Column::Part,
        r"(?:mục|phần|chương|trang|vị trí)(?: (?:được )?(?:thay|sửa) đổi)?|changed items?|sections?(?: changed)?",
    ),
    (
        Column::Source,
        r"nguồn gốc.*|căn cứ.*|theo yêu cầu.*|source.*|origin.*",
    ),
    (
        Column::Reason,
        r"lý do(?: (?:thay|sửa) đổi)?|reasons?(?: for change)?",
    ),
    (
        Column::Content,
        r"(?:tóm tắt |chi tiết |lý do ?/? ?)?(?:nội dung|mô tả|diễn giải).*|lý do.*|thay đổi|ghi chú|(?:change |changes? )?(?:description|details|summary).*|changes?(?: made)?|reasons?.*|comments?",
    ),
];

/// The names at the top of a history, and what they are for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Columns(Vec<(String, Option<Column>)>);

/// A history in a sample.
pub struct History {
    /// Id of the table.
    pub table: String,
    columns: Columns,
    /// How many rows stand above the entries.
    heads: usize,
}

impl Column {
    fn of(text: &str) -> Option<Self> {
        static ALL: LazyLock<Vec<(Column, Regex)>> = LazyLock::new(|| {
            let whole = |words: &str| Regex::new(&format!("^(?:{words})$")).unwrap();
            COLUMNS.map(|(column, words)| (column, whole(words))).into()
        });
        let text = loose(&text.replace('\n', " "));
        let found = ALL.iter().find(|(_, words)| words.is_match(&text));
        found.map(|(column, _)| *column)
    }
}

impl Columns {
    /// Nothing when a table is about something else.
    pub fn of(names: &[String]) -> Option<Self> {
        let mut columns: Vec<_> = names
            .iter()
            .map(|name| (name.clone(), Column::of(name)))
            .collect();
        let has = |columns: &[(String, Option<Column>)], column: Column| {
            columns.iter().any(|(_, found)| *found == Some(column))
        };
        if !has(&columns, Column::Content)
            && let Some(reason) = columns
                .iter_mut()
                .find(|(_, found)| *found == Some(Column::Reason))
        {
            // It is the only place for what has changed.
            reason.1 = Some(Column::Content);
        }
        let has = |column: Column| has(&columns, column);
        let known = columns
            .iter()
            .filter(|(_, column)| column.is_some())
            .count();
        let is = has(Column::Content) && (has(Column::Version) || has(Column::Date))
            || known > 2 && has(Column::Version) && has(Column::Date);
        is.then_some(Self(columns))
    }

    pub fn read(&self, cells: &[String]) -> Change {
        let cell = |wanted: Column| {
            let at = self
                .0
                .iter()
                .position(|(_, column)| *column == Some(wanted));
            at.and_then(|at| cells.get(at)).cloned().unwrap_or_default()
        };
        Change {
            version: cell(Column::Version),
            date: cell(Column::Date),
            author: cell(Column::Author),
            content: cell(Column::Content),
            part: cell(Column::Part),
            kind: Kind::of(&cell(Column::Kind)),
            source: cell(Column::Source),
        }
    }

    pub fn fields(&self) -> BTreeSet<Field> {
        let field = |column: Column| match column {
            Column::Version => Some(Field::Version),
            Column::Date => Some(Field::Date),
            Column::Author => Some(Field::Author),
            Column::Content => Some(Field::Content),
            Column::Part => Some(Field::Part),
            Column::Kind | Column::Reason => Some(Field::Kind),
            Column::Source => Some(Field::Source),
            Column::Index | Column::Before | Column::Reviewer | Column::Approver => None,
        };
        let columns = self.0.iter().filter_map(|(_, column)| *column);
        columns.filter_map(field).collect()
    }

    /// The cells for one of the entries. Dates look like those of `samples`.
    pub fn write(&self, changes: &[Change], index: usize, samples: &[String]) -> Vec<String> {
        let change = &changes[index];
        // Several lines can be about one version.
        let mut older = changes[..index].iter().rev();
        let before = older.find(|older| older.version != change.version);
        let cell = |(at, (name, column)): (usize, &(String, Option<Column>))| {
            let sample = samples.get(at).map_or("", |sample| sample);
            column.map_or(String::new(), |column| {
                entry(column, index, change, before, sample, name)
            })
        };
        self.0.iter().enumerate().map(cell).collect()
    }
}

/// The table with the history among the pages before the content.
pub fn find(items: &[Item]) -> Option<History> {
    items.iter().find_map(|item| {
        let Item::Table(table) = item else {
            return None;
        };
        // A row with a name for the table may stand above the names of the columns.
        (0..table.rows.len().min(2)).find_map(|head| {
            let row = row(table, head)?;
            let names: Vec<String> = row.cells.iter().map(|cell| cell.plain()).collect();
            Some(History {
                table: table.id.clone(),
                columns: Columns::of(&names)?,
                heads: head + 1,
            })
        })
    })
}

fn row(table: &Table, index: usize) -> Option<&Row> {
    match table.rows.get(index)? {
        Item::Row(row) => Some(row),
        _ => None,
    }
}

impl Kind {
    fn of(text: &str) -> Option<Self> {
        let text = loose(text);
        Some(match &text[..] {
            "" => return None,
            "a" | "add" | "added" | "new" | "tạo mới" | "thêm" | "thêm mới" => Self::Added,
            "d" | "del" | "delete" | "deleted" | "xóa" | "xoá" | "xóa bỏ" | "bỏ" => {
                Self::Deleted
            }
            _ => Self::Modified,
        })
    }

    fn letter(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
        }
    }

    fn words(self, first: bool) -> &'static str {
        match self {
            Self::Added if first => "Tạo mới",
            Self::Added => "Thêm mới",
            Self::Modified => "Sửa đổi",
            Self::Deleted => "Xóa bỏ",
        }
    }
}

impl History {
    pub fn fields(&self) -> BTreeSet<Field> {
        self.columns.fields()
    }

    /// Writes the entries where those of the sample stood. A form keeps the empty rows that are left.
    pub fn fill(&self, file: &mut DocxFile, facts: &Facts) {
        let table = file.outline.parts[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Table(table) if table.id == self.table => Some(table.clone()),
                _ => None,
            })
            .expect("the table was found in this file");
        let old = &table.rows[self.heads..];
        let is_form = old.iter().all(Item::is_blank);
        let nodes: Vec<Node> = old.iter().map(|row| file.nodes[row.id()]).collect();
        let samples: Vec<String> = match old.first() {
            Some(Item::Row(row)) => row.cells.iter().map(|cell| cell.plain()).collect(),
            _ => Vec::new(),
        };
        let last_head = file.nodes[table.rows[self.heads - 1].id()];
        let dom = &mut file.package.dom;
        let like = nodes.first().copied().unwrap_or(last_head);
        let mut last = last_head;
        for index in 0..facts.changes.len() {
            let row = dom.copy(like);
            let texts = self.columns.write(&facts.changes, index, &samples);
            let cells = dom.children_named(row, "tc").into_iter();
            for (cell, text) in cells.zip(
                texts
                    .iter()
                    .map(String::as_str)
                    .chain(std::iter::repeat("")),
            ) {
                write(dom, cell, text);
            }
            dom.insert_after(row, last);
            last = row;
        }
        let left = if is_form {
            facts.changes.len()
        } else {
            nodes.len()
        };
        for &node in nodes.iter().take(left) {
            dom.detach(node);
        }
    }
}

fn entry(
    column: Column,
    index: usize,
    change: &Change,
    before: Option<&Change>,
    sample: &str,
    name: &str,
) -> String {
    let usual = if before.is_none() {
        Kind::Added
    } else {
        Kind::Modified
    };
    let kind = change.kind.unwrap_or(usual);
    match column {
        Column::Index => (index + 1).to_string(),
        Column::Before => before.map_or(String::new(), |before| before.version.clone()),
        Column::Version => change.version.clone(),
        Column::Date => match dates::read(&change.date) {
            Some(day) => dates::write(day, sample),
            None => change.date.clone(),
        },
        // Forms explain the letters above the table.
        Column::Kind if loose(name).contains("a*") || loose(name).starts_with("a,") => {
            kind.letter().into()
        }
        Column::Kind | Column::Reason => kind.words(before.is_none()).into(),
        Column::Content => change.content.clone(),
        Column::Author => change.author.clone(),
        Column::Part => change.part.clone(),
        Column::Source => change.source.clone(),
        Column::Reviewer | Column::Approver => String::new(),
    }
}

/// Replaces everything in a cell by a text that looks like the first line of it.
pub fn write(dom: &mut Dom, cell: Node, text: &str) {
    let lines = dom.children_named(cell, "p");
    let Some(&first) = lines.first() else { return };
    let new = paragraph_like(dom, first, &clean(text));
    dom.insert_before(new, first);
    for old in dom.children(cell) {
        if old != new && !dom.is(old, "tcPr") {
            dom.detach(old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_known_in_two_languages() {
        for (names, expected) in [
            (
                "STT|Ngày thay đổi|Lý do/Nội dung thay đổi|Phiên bản mới|Người thực hiện",
                vec![
                    Column::Index,
                    Column::Date,
                    Column::Content,
                    Column::Version,
                    Column::Author,
                ],
            ),
            (
                "Effective Date|Changed Items|A*\nM, D|Change Description|New Version",
                vec![
                    Column::Date,
                    Column::Part,
                    Column::Kind,
                    Column::Content,
                    Column::Version,
                ],
            ),
            (
                "Ngày thay đổi|Vị trí thay đổi|Lý do|Nguồn gốc|Phiên bản cũ|Mô tả thay đổi|Phiên bản mới",
                vec![
                    Column::Date,
                    Column::Part,
                    Column::Reason,
                    Column::Source,
                    Column::Before,
                    Column::Content,
                    Column::Version,
                ],
            ),
            (
                "Phiên bản|Ngày|Người sửa|Nội dung thay đổi|Người duyệt",
                vec![
                    Column::Version,
                    Column::Date,
                    Column::Author,
                    Column::Content,
                    Column::Approver,
                ],
            ),
            (
                "Phiên bản cũ|Mô tả thay đổi|Phiên bản mới",
                vec![Column::Before, Column::Content, Column::Version],
            ),
        ] {
            let found: Vec<Column> = names.split('|').filter_map(Column::of).collect();
            assert_eq!(found, expected, "{names}");
        }
        assert_eq!(Column::of("Chức danh"), None);
    }

    fn columns(names: &str) -> Columns {
        let names: Vec<String> = names.split('|').map(Into::into).collect();
        Columns::of(&names).unwrap()
    }

    fn change(version: &str, kind: Option<Kind>, part: &str, content: &str) -> Change {
        Change {
            version: version.into(),
            kind,
            part: part.into(),
            content: content.into(),
            ..Change::default()
        }
    }

    #[test]
    fn a_form_can_ask_for_a_line_for_every_change() {
        let form = columns("Vị trí thay đổi|A*\nM, D|Phiên bản cũ|Mô tả thay đổi|Phiên bản mới");
        let changes = [
            change("0.1", None, "", "Tạo mới"),
            change("0.2", Some(Kind::Added), "UC05", "Thêm UC05"),
            change("0.2", Some(Kind::Deleted), "UC09", "Bỏ UC09"),
            change("0.3", None, "UC05", "Sửa UC05"),
        ];
        let row = |index| form.write(&changes, index, &[]).join("|");
        assert_eq!(row(0), "|A||Tạo mới|0.1");
        assert_eq!(row(1), "UC05|A|0.1|Thêm UC05|0.2");
        assert_eq!(row(2), "UC09|D|0.1|Bỏ UC09|0.2");
        assert_eq!(row(3), "UC05|M|0.2|Sửa UC05|0.3");
        let fields = [Field::Version, Field::Content, Field::Part, Field::Kind];
        assert_eq!(form.fields().into_iter().collect::<Vec<_>>(), fields);
        assert_eq!(form.read(&form.write(&changes, 2, &[])), changes[2]);
    }

    #[test]
    fn a_reason_is_what_has_changed_when_nothing_else_tells() {
        let form = columns("Ngày|Lý do thay đổi|Phiên bản");
        let row = |form: &Columns| {
            form.write(&[change("1.0", None, "", "Bản đầu")], 0, &[])
                .join("|")
        };
        assert_eq!(row(&form), "|Bản đầu|1.0");
        assert_eq!(
            row(&columns("Ngày|Lý do|Mô tả|Phiên bản")),
            "|Tạo mới|Bản đầu|1.0"
        );
    }
}
