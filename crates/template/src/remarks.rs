//! What people leave in a Word or Excel file that they got: comments, and changes that Word kept track of.

use std::collections::{BTreeMap, HashMap};

use crate::{
    docx::text::DETACHED,
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// Where a comment stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    /// In a Word file, with the words from before anybody changed them.
    Words {
        /// What was marked. Empty when that was only a place.
        marked: String,
        paragraph: String,
        /// The cells of its row, up to the one with the comment.
        row: Vec<String>,
    },
    /// In an Excel file. Rows and columns start with 0.
    Cell {
        sheet: String,
        row: u32,
        column: u32,
    },
}

/// A comment, with all answers to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    pub spot: Option<Spot>,
    pub by: String,
    pub text: String,
    /// Who answered, and what.
    pub answers: Vec<(String, String)>,
}

impl Remark {
    /// The comment and its answers in one text.
    pub fn told(&self) -> String {
        let mut text = self.text.clone();
        for (by, answer) in &self.answers {
            text.push('\n');
            if !by.is_empty() {
                text.push_str(by);
                text.push_str(": ");
            }
            text.push_str(answer);
        }
        text.trim().into()
    }
}

/// A paragraph, or a row with all of its cells, that was changed while Word kept track. All texts of either side are
/// empty when it is new or gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracked {
    pub by: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// The paragraph or row above, as it was.
    pub near: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remarks {
    pub comments: Vec<Remark>,
    pub changes: Vec<Tracked>,
    /// Who saved the file last.
    pub saved_by: Option<String>,
}

pub fn read_remarks(data: &[u8]) -> Result<Remarks> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let mut remarks = if package.dom.is(root, "workbook") {
        workbook(&mut package, &main, root)?
    } else {
        document(&mut package, &main, root)?
    };
    if let Some(part) = package.related("", "core-properties") {
        let root = package.root(&part)?;
        let name = package.dom.child(root, "lastModifiedBy");
        let name = name.map(|name| package.dom.text(name).trim().to_string());
        remarks.saved_by = name.filter(|name| !name.is_empty());
    }
    Ok(remarks)
}

#[derive(Clone, Copy, PartialEq)]
enum When {
    Before,
    After,
}

const ADDED: [&str; 2] = ["ins", "moveTo"];
const REMOVED: [&str; 2] = ["del", "moveFrom"];

/// What a piece of a run says.
fn said(dom: &Dom, element: Node) -> Option<String> {
    let run = dom.parent(element)?;
    if !dom.is(run, "r") {
        return None;
    }
    Some(match dom.name(element) {
        "t" | "delText" => dom.text(element).replace('\n', " "),
        "br" if !matches!(dom.attr(element, "type"), Some("page" | "column")) => "\n".into(),
        "cr" => "\n".into(),
        "tab" | "ptab" => " ".into(),
        "noBreakHyphen" => "-".into(),
        _ => return None,
    })
}

fn words(dom: &Dom, within: Node, when: When) -> String {
    let other = if when == When::Before { ADDED } else { REMOVED };
    let skip = |name: &str| DETACHED.contains(&name) || other.contains(&name);
    let pieces = dom.descend(within, skip).into_iter();
    let text: String = pieces.filter_map(|piece| said(dom, piece)).collect();
    text.trim().into()
}

/// The cells of a row.
fn cells(dom: &Dom, row: Node, when: When) -> Vec<(Node, String)> {
    let all = dom.descend(row, |name| name == "tc").into_iter();
    let cells = all.filter(|&one| dom.is(one, "tc"));
    let read = cells.map(|cell| {
        let paragraphs = dom.find(cell, &["p"]).into_iter();
        let lines = paragraphs.map(|paragraph| words(dom, paragraph, when));
        let lines: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
        (cell, lines.join("\n"))
    });
    read.collect()
}

/// The cells of a row up to the one with a paragraph, or none outside of tables.
fn row_of(dom: &Dom, paragraph: Node) -> Vec<String> {
    let Some(cell) = dom.closest(paragraph, "tc") else {
        return Vec::new();
    };
    let row = dom.closest(cell, "tr").unwrap_or(cell);
    let mut cells = cells(dom, row, When::Before);
    let last = cells.iter().position(|(one, _)| *one == cell);
    cells.truncate(last.map_or(0, |last| last + 1));
    cells.into_iter().map(|(_, text)| text).collect()
}

/// A comment as it is written, before it is known where it stands and which ones answer it.
struct Note {
    by: String,
    text: String,
    answers: Vec<(String, String)>,
    /// What the answers name.
    id: String,
    parent: Option<String>,
    settled: bool,
}

/// Puts the answers below what they answer. What was settled is left out.
fn threads(notes: Vec<Note>) -> Vec<Note> {
    let mut all: Vec<Note> = Vec::new();
    for note in notes {
        let place = note.parent.as_ref();
        let first = place.and_then(|parent| all.iter().position(|one| one.id == *parent));
        match first {
            Some(first) => all[first].answers.push((note.by, note.text)),
            None => all.push(note),
        }
    }
    all.retain(|note| !note.settled && !(note.text.is_empty() && note.answers.is_empty()));
    all
}

/// The comments of a Word file, by their ids.
fn notes(package: &mut Package, main: &str) -> Result<HashMap<String, Note>> {
    let Some(part) = package.related(main, "comments") else {
        return Ok(HashMap::new());
    };
    let root = package.root(&part)?;
    // Which paragraph a comment ends with, what that answers, and whether it is settled.
    let mut more: HashMap<String, (Option<String>, bool)> = HashMap::new();
    if let Some(part) = package.related(main, "commentsExtended") {
        let root = package.root(&part)?;
        let dom = &package.dom;
        for one in dom.children_named(root, "commentEx") {
            let attr = |name| dom.attr(one, name).map(str::to_string);
            let settled = matches!(dom.attr(one, "done"), Some("1" | "true"));
            if let Some(id) = attr("paraId") {
                more.insert(id, (attr("paraIdParent"), settled));
            }
        }
    }
    let dom = &package.dom;
    let mut numbers: HashMap<String, String> = HashMap::new();
    let mut notes = Vec::new();
    for comment in dom.children_named(root, "comment") {
        let paragraphs = dom.find(comment, &["p"]);
        let text: Vec<String> = paragraphs
            .iter()
            .map(|paragraph| words(dom, *paragraph, When::After))
            .collect();
        let number = dom.attr(comment, "id").unwrap_or_default().to_string();
        let last = paragraphs.last().and_then(|last| dom.attr(*last, "paraId"));
        let id = last.map_or_else(|| format!("#{number}"), Into::into);
        let (parent, settled) = more.get(&id).cloned().unwrap_or_default();
        numbers.insert(id.clone(), number);
        notes.push(Note {
            answers: Vec::new(),
            by: dom
                .attr(comment, "author")
                .unwrap_or_default()
                .trim()
                .into(),
            text: text.join("\n").trim().into(),
            id,
            parent,
            settled,
        });
    }
    let threads = threads(notes).into_iter();
    Ok(threads
        .filter_map(|note| Some((numbers.remove(&note.id)?, note)))
        .collect())
}

fn document(package: &mut Package, main: &str, root: Node) -> Result<Remarks> {
    let mut notes = notes(package, main)?;
    let dom = &package.dom;
    // What is marked by comments that have begun and not ended, with the paragraph where that starts.
    let mut open: BTreeMap<String, (String, Option<Node>)> = BTreeMap::new();
    let mut marked: HashMap<String, (String, Option<Node>)> = HashMap::new();
    let mut remarks = Remarks::default();
    for element in dom.descend(root, |name| DETACHED.contains(&name)) {
        let id = || dom.attr(element, "id").unwrap_or_default().to_string();
        match dom.name(element) {
            "commentRangeStart" => {
                open.insert(id(), (String::new(), None));
            }
            "commentRangeEnd" => {
                if let Some(range) = open.remove(&id()) {
                    marked.insert(id(), range);
                }
            }
            "commentReference" => {
                let Some(note) = notes.remove(&id()) else {
                    continue;
                };
                let (text, first) = marked.remove(&id()).unwrap_or_default();
                let paragraph = first.or_else(|| dom.closest(element, "p"));
                let spot = paragraph.map(|paragraph| Spot::Words {
                    marked: text.trim().into(),
                    paragraph: words(dom, paragraph, When::Before),
                    row: row_of(dom, paragraph),
                });
                remarks.comments.push(Remark {
                    answers: note.answers,
                    spot,
                    by: note.by,
                    text: note.text,
                });
            }
            "p" => open.values_mut().for_each(|(text, _)| text.push('\n')),
            _ => {
                let Some(text) = said(dom, element).filter(|_| !open.is_empty()) else {
                    continue;
                };
                let new = ADDED
                    .iter()
                    .any(|name| dom.closest(element, name).is_some());
                for (words, first) in open.values_mut() {
                    *first = first.or_else(|| dom.closest(element, "p"));
                    if !new {
                        words.push_str(&text);
                    }
                }
            }
        }
    }
    // Those in headers and footnotes.
    let mut others: Vec<(String, Note)> = notes.into_iter().collect();
    others.sort_by_key(|(id, _)| id.parse().unwrap_or(u32::MAX));
    remarks
        .comments
        .extend(others.into_iter().map(|(_, note)| Remark {
            answers: note.answers,
            spot: None,
            by: note.by,
            text: note.text,
        }));
    remarks.changes = tracked(dom, root);
    Ok(remarks)
}

fn tracked(dom: &Dom, root: Node) -> Vec<Tracked> {
    let mut changes = Vec::new();
    let mut near = Vec::new();
    let skip = |name: &str| DETACHED.contains(&name) || matches!(name, "tr" | "p");
    for one in dom.descend(root, skip) {
        let read = |when| match dom.name(one) {
            "tr" => cells(dom, one, when)
                .into_iter()
                .map(|cell| cell.1)
                .collect(),
            _ => vec![words(dom, one, when)],
        };
        if !matches!(dom.name(one), "tr" | "p") {
            continue;
        }
        let before: Vec<String> = read(When::Before);
        let blank = before.iter().all(String::is_empty);
        let inside = dom.descend(one, |name| DETACHED.contains(&name));
        // The newest one counts, as the file may have been sent with changes in it.
        let changes_inside = inside.into_iter().filter(|&one| {
            let name = dom.name(one);
            ADDED.contains(&name) || REMOVED.contains(&name)
        });
        let change = changes_inside.reduce(|newest, one| {
            if dom.attr(one, "date") > dom.attr(newest, "date") {
                one
            } else {
                newest
            }
        });
        if let Some(change) = change {
            let after = read(When::After);
            if before != after {
                changes.push(Tracked {
                    by: dom.attr(change, "author").unwrap_or_default().trim().into(),
                    before: before.clone(),
                    after,
                    near: near.clone(),
                });
            }
        }
        if !blank {
            near = before;
        }
    }
    changes
}

/// The place of a cell such as `B5`: its row and its column, both from 0.
fn place(name: &str) -> Option<(u32, u32)> {
    let digits = name.find(|char: char| char.is_ascii_digit())?;
    let (letters, digits) = name.split_at(digits);
    let column = letters.bytes().try_fold(0u32, |column, letter| {
        let letter = letter.to_ascii_uppercase();
        let value = letter.is_ascii_uppercase().then(|| letter - b'A' + 1)?;
        column.checked_mul(26)?.checked_add(value.into())
    })?;
    let row: u32 = digits.parse().ok()?;
    Some((row.checked_sub(1)?, column.checked_sub(1)?))
}

fn workbook(package: &mut Package, main: &str, root: Node) -> Result<Remarks> {
    let mut people: HashMap<String, String> = HashMap::new();
    for (_, list) in package.related_roots(main, "person")? {
        let dom = &package.dom;
        for person in dom.children_named(list, "person") {
            let attr = |name| dom.attr(person, name).unwrap_or_default().to_string();
            people.insert(attr("id"), attr("displayName"));
        }
    }
    let targets: HashMap<String, String> = package
        .relationships(main)
        .into_iter()
        .map(|rel| (rel.id, rel.target))
        .collect();
    let mut sheets = Vec::new();
    for sheet in package.dom.find(root, &["sheet"]) {
        let dom = &package.dom;
        let link = dom.link_name(sheet);
        let id = link.and_then(|link| {
            dom.attributes(sheet)
                .iter()
                .find(|(name, _)| **name == *link)
        });
        let target = id.and_then(|(_, id)| targets.get(id));
        if let (Some(name), Some(target)) = (dom.attr(sheet, "name"), target) {
            sheets.push((name.to_string(), target.clone()));
        }
    }
    let mut remarks = Remarks::default();
    for (sheet, part) in sheets {
        let mut found: BTreeMap<(u32, u32), Vec<Note>> = BTreeMap::new();
        for (_, list) in package.related_roots(&part, "threadedComment")? {
            let dom = &package.dom;
            for one in dom.children_named(list, "threadedComment") {
                let attr = |name| dom.attr(one, name).unwrap_or_default();
                let text = dom.child(one, "text").map(|text| dom.text(text));
                if let Some(at) = place(attr("ref")) {
                    found.entry(at).or_default().push(Note {
                        answers: Vec::new(),
                        by: people.get(attr("personId")).cloned().unwrap_or_default(),
                        text: text.unwrap_or_default().trim().into(),
                        id: attr("id").into(),
                        parent: dom.attr(one, "parentId").map(Into::into),
                        settled: matches!(attr("done"), "1" | "true"),
                    });
                }
            }
        }
        for (_, list) in package.related_roots(&part, "comments")? {
            let dom = &package.dom;
            let authors: Vec<String> = dom
                .find(list, &["author"])
                .into_iter()
                .map(|author| dom.text(author).trim().into())
                .collect();
            for one in dom.find(list, &["comment"]) {
                // Older programs get a copy of the threads.
                let Some(at) = dom.attr(one, "ref").and_then(place) else {
                    continue;
                };
                if found.contains_key(&at) {
                    continue;
                }
                let author = dom
                    .attr(one, "authorId")
                    .and_then(|id| id.parse::<usize>().ok());
                let by = author
                    .and_then(|at| authors.get(at))
                    .cloned()
                    .unwrap_or_default();
                let pieces = dom.find(one, &["t"]).into_iter();
                let text: String = pieces.map(|piece| dom.text(piece)).collect();
                // Excel starts a note with the name of its author.
                let text = text.trim();
                let named = text
                    .strip_prefix(&by[..])
                    .and_then(|rest| rest.strip_prefix(':'));
                let text = named.filter(|_| !by.is_empty()).unwrap_or(text).trim();
                found.entry(at).or_default().push(Note {
                    answers: Vec::new(),
                    by,
                    text: text.into(),
                    id: String::new(),
                    parent: None,
                    settled: false,
                });
            }
        }
        for ((row, column), notes) in found {
            let threads = threads(notes).into_iter();
            remarks.comments.extend(threads.map(|note| Remark {
                answers: note.answers,
                spot: Some(Spot::Cell {
                    sheet: sheet.clone(),
                    row,
                    column,
                }),
                by: note.by,
                text: note.text,
            }));
        }
    }
    Ok(remarks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::file;

    /// The relationships of a part, with the kind and the target of each.
    fn relations(all: &[(&str, &str)]) -> String {
        let one = |(at, (kind, target)): (usize, &(&str, &str))| {
            format!(r#"<Relationship Id="rId{at}" Type="http://x/{kind}" Target="{target}"/>"#)
        };
        let all: String = all.iter().enumerate().map(one).collect();
        format!("<Relationships>{all}</Relationships>")
    }

    fn word(body: &str, comments: &str, more: &str) -> Vec<u8> {
        let wide = r#"xmlns:w="w" xmlns:w14="w14" xmlns:w15="w15""#;
        let main = relations(&[
            ("officeDocument", "word/document.xml"),
            ("core-properties", "docProps/core.xml"),
        ]);
        let parts = relations(&[
            ("comments", "comments.xml"),
            ("commentsExtended", "commentsExtended.xml"),
        ]);
        file(&[
            ("_rels/.rels", &main),
            ("word/_rels/document.xml.rels", &parts),
            (
                "docProps/core.xml",
                "<cp:coreProperties><cp:lastModifiedBy> Lan </cp:lastModifiedBy></cp:coreProperties>",
            ),
            (
                "word/document.xml",
                &format!("<w:document {wide}><w:body>{body}</w:body></w:document>"),
            ),
            (
                "word/comments.xml",
                &format!("<w:comments {wide}>{comments}</w:comments>"),
            ),
            (
                "word/commentsExtended.xml",
                &format!("<w15:commentsEx {wide}>{more}</w15:commentsEx>"),
            ),
        ])
    }

    fn run(text: &str) -> String {
        format!(r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
    }

    fn added(by: &str, text: &str) -> String {
        format!(r#"<w:ins w:id="9" w:author="{by}">{}</w:ins>"#, run(text))
    }

    fn removed(by: &str, text: &str) -> String {
        let run = run(text).replace("w:t", "w:delText");
        format!(r#"<w:del w:id="9" w:author="{by}">{run}</w:del>"#)
    }

    fn start(id: u32) -> String {
        format!(r#"<w:commentRangeStart w:id="{id}"/>"#)
    }

    fn end(id: u32) -> String {
        format!(r#"<w:commentRangeEnd w:id="{id}"/><w:r><w:commentReference w:id="{id}"/></w:r>"#)
    }

    fn comment(id: u32, by: &str, text: &str) -> String {
        let text = run(text);
        format!(
            r#"<w:comment w:id="{id}" w:author="{by}"><w:p w14:paraId="A{id}"><w:r><w:annotationRef/></w:r>{text}</w:p></w:comment>"#
        )
    }

    /// With the answers in the text.
    fn told(comments: Vec<Remark>) -> Vec<Remark> {
        let told = comments.into_iter().map(|one| Remark {
            text: one.told(),
            answers: Vec::new(),
            ..one
        });
        told.collect()
    }

    #[test]
    fn the_newest_change_tells_who_it_was() {
        let change = |by: &str, at: &str, text: &str| {
            let change = added(by, text);
            change.replace("w:author", &format!(r#"w:date="{at}" w:author"#))
        };
        let body = format!(
            "<w:p>{}{}{}</w:p>",
            change("Lan", "2027-01-01T08:00:00Z", "một "),
            change("Minh", "2027-01-03T08:00:00Z", "hai "),
            change("Lan", "2027-01-01T08:00:00Z", "ba"),
        );
        let found = read_remarks(&word(&body, "", "")).unwrap();
        assert_eq!(found.changes[0].by, "Minh");
    }

    fn texts(all: &[&str]) -> Vec<String> {
        all.iter().map(|text| text.to_string()).collect()
    }

    #[test]
    fn comments_in_word_keep_their_place_and_their_answers() {
        let cell = |text: &str| format!("<w:tc><w:p>{text}</w:p></w:tc>");
        let row = [
            cell(&run("UC02")),
            cell(&format!("{}{}{}", start(1), run("Hủy lịch"), end(1))),
            cell(&run("Bệnh nhân")),
        ];
        let body = [
            format!(
                "<w:p>{}{}{}{}{}{}{}</w:p>",
                run("Hủy trước "),
                start(0),
                removed("Minh", "24 giờ"),
                added("Minh", "12 giờ"),
                run(" làm việc"),
                end(0),
                run(".")
            ),
            format!("<w:tbl><w:tr>{}</w:tr></w:tbl>", row.concat()),
            format!("<w:p>{}{}</w:p>", run("Đổi lịch"), end(4)),
        ];
        let comments = [
            comment(0, "Lan", "Sao lại 24 giờ?"),
            comment(1, "Minh", "Ai được hủy?"),
            comment(2, "Hoa", "Lễ tân nữa"),
            comment(3, "Hoa", "Xong rồi"),
            comment(4, "", "Thiếu mục này"),
            comment(5, "Hoa", "Ở đầu trang"),
        ];
        let more = r#"<w15:commentEx w15:paraId="A2" w15:paraIdParent="A1" w15:done="0"/><w15:commentEx w15:paraId="A3" w15:done="1"/>"#;
        let found = read_remarks(&word(&body.concat(), &comments.concat(), more)).unwrap();
        let words = |marked: &str, paragraph: &str, row: &[&str]| {
            Some(Spot::Words {
                marked: marked.into(),
                paragraph: paragraph.into(),
                row: texts(row),
            })
        };
        let remark = |spot, by: &str, text: &str| Remark {
            answers: Vec::new(),
            spot,
            by: by.into(),
            text: text.into(),
        };
        let paragraph = "Hủy trước 24 giờ làm việc.";
        assert_eq!(
            told(found.comments),
            [
                remark(
                    words("24 giờ làm việc", paragraph, &[]),
                    "Lan",
                    "Sao lại 24 giờ?"
                ),
                remark(
                    words("Hủy lịch", "Hủy lịch", &["UC02", "Hủy lịch"]),
                    "Minh",
                    "Ai được hủy?\nHoa: Lễ tân nữa"
                ),
                remark(words("", "Đổi lịch", &[]), "", "Thiếu mục này"),
                remark(None, "Hoa", "Ở đầu trang"),
            ]
        );
        assert_eq!(found.saved_by.as_deref(), Some("Lan"));
        assert_eq!(found.changes.len(), 1);
        assert_eq!(found.changes[0].after, ["Hủy trước 12 giờ làm việc."]);
    }

    #[test]
    fn tracked_changes_are_read_by_paragraph_and_row() {
        let cell = |text: &str| format!("<w:tc><w:p>{text}</w:p><w:p/></w:tc>");
        let body = [
            format!("<w:p>{}</w:p>", run("Giờ mở cửa")),
            format!("<w:p>{}</w:p>", added("Lan", "Mở cửa cả Chủ nhật.")),
            "<w:p/>".into(),
            format!(
                r#"<w:p>{}<w:ins w:author="Hoa">{}</w:ins></w:p>"#,
                run("Phí khám: "),
                removed("Lan", "100")
            ),
            format!(
                "<w:tbl><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>",
                cell(&run("BR01")),
                cell(&format!("{}{}", removed("Minh", "24"), added("Minh", "12"))),
                cell(&added("Minh", "BR02")),
                cell(&added("Minh", "Báo lễ tân")),
            ),
            format!("<w:p>{}</w:p>", removed("Lan", "Bỏ câu này.")),
        ];
        let change = |by: &str, before: &[&str], after: &[&str], near: &[&str]| Tracked {
            by: by.into(),
            before: texts(before),
            after: texts(after),
            near: texts(near),
        };
        assert_eq!(
            read_remarks(&word(&body.concat(), "", "")).unwrap().changes,
            [
                change("Lan", &[""], &["Mở cửa cả Chủ nhật."], &["Giờ mở cửa"]),
                change("Minh", &["BR01", "24"], &["BR01", "12"], &["Phí khám:"]),
                change("Minh", &["", ""], &["BR02", "Báo lễ tân"], &["BR01", "24"]),
                change("Lan", &["Bỏ câu này."], &[""], &["BR01", "24"]),
            ]
        );
    }

    #[test]
    fn notes_and_threads_in_excel_are_read_with_their_cells() {
        let main = relations(&[("officeDocument", "xl/workbook.xml")]);
        let book = relations(&[
            ("worksheet", "worksheets/sheet1.xml"),
            ("worksheet", "worksheets/sheet2.xml"),
            ("person", "persons/person.xml"),
        ]);
        let first = relations(&[("comments", "../comments1.xml")]);
        let second = relations(&[
            ("comments", "../comments2.xml"),
            (
                "threadedComment",
                "../threadedComments/threadedComment1.xml",
            ),
        ]);
        let sheet = "<worksheet><sheetData/></worksheet>";
        let note = |place: &str, text: &str| {
            format!(
                r#"<comments><authors><author>Lan</author></authors><commentList><comment ref="{place}" authorId="0"><text>{text}</text></comment></commentList></comments>"#
            )
        };
        let data = file(&[
            ("_rels/.rels", &main),
            ("xl/_rels/workbook.xml.rels", &book),
            (
                "xl/workbook.xml",
                r#"<workbook xmlns:r="r"><sheets><sheet name="Đăng nhập" sheetId="1" r:id="rId0"/><sheet name="Hủy" sheetId="2" r:id="rId1"/></sheets></workbook>"#,
            ),
            ("xl/worksheets/sheet1.xml", sheet),
            ("xl/worksheets/sheet2.xml", sheet),
            ("xl/worksheets/_rels/sheet1.xml.rels", &first),
            ("xl/worksheets/_rels/sheet2.xml.rels", &second),
            (
                "xl/persons/person.xml",
                r#"<personList><person displayName="Minh" id="{1}"/></personList>"#,
            ),
            (
                "xl/comments1.xml",
                &note("AB12", "<r><t>Lan:</t></r><r><t>\nSai số</t></r>"),
            ),
            (
                "xl/comments2.xml",
                &note("C3", "<t>[Threaded comment] Your version of Excel…</t>"),
            ),
            (
                "xl/threadedComments/threadedComment1.xml",
                r#"<ThreadedComments><threadedComment ref="C3" personId="{1}" id="{a}"><text>Thiếu bước</text></threadedComment><threadedComment ref="C3" personId="{2}" id="{b}" parentId="{a}"><text>Đã thêm</text></threadedComment><threadedComment ref="D4" personId="{1}" id="{c}" done="1"><text>Xong</text></threadedComment></ThreadedComments>"#,
            ),
        ]);
        let remark = |sheet: &str, row, column, by: &str, text: &str| Remark {
            answers: Vec::new(),
            spot: Some(Spot::Cell {
                sheet: sheet.into(),
                row,
                column,
            }),
            by: by.into(),
            text: text.into(),
        };
        let found = read_remarks(&data).unwrap();
        assert_eq!(
            told(found.comments),
            [
                remark("Đăng nhập", 11, 27, "Lan", "Sai số"),
                remark("Hủy", 2, 2, "Minh", "Thiếu bước\nĐã thêm"),
            ]
        );
        assert_eq!(found.saved_by, None);
        assert!(read_remarks(b"x").is_err());
    }
}
