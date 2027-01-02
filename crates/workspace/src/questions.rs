//! Questions for the customer: what is open in all documents, how it is sent to them, and what they have answered.

use std::{cmp::Reverse, collections::HashMap, fmt::Write as _, fs};

use fuku_template::{Spot, read_outline, read_remarks};
use serde::{Deserialize, Serialize};

use crate::{
    OWN, Point, Project, Reply, Result,
    conversation::now,
    excel::{self, Sheet},
    open,
    returned::{Piece, cut, pieces},
    spelled::letters,
};

/// Something open, with all documents that have it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Asked {
    #[serde(flatten)]
    pub point: Point,
    /// The first one is that of the place.
    pub documents: Vec<String>,
    /// What was answered before, although it is still open.
    pub before: Option<Answered>,
}

/// An answer that has been given. The project keeps it, whatever becomes of the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answered {
    pub question: String,
    pub answer: String,
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub documents: Vec<String>,
    #[serde(default)]
    pub place: String,
    /// Seconds since 1970. Nothing for one that has just been given.
    #[serde(default)]
    pub time: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Questions {
    pub open: Vec<Asked>,
    /// Newest first.
    pub answered: Vec<Answered>,
}

/// A question as it stands in the file for the customer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Posed {
    pub question: String,
    /// Written out beside the question.
    pub options: Vec<String>,
    /// What can be picked as the answer.
    pub choices: Vec<String>,
    pub proposal: Option<String>,
    pub answer: String,
    pub by: Option<String>,
    pub documents: Vec<String>,
    pub place: String,
    /// The day of the answer. Those without one are still open.
    pub date: Option<String>,
}

/// The answers in a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Replies {
    /// To open points, in their words.
    pub known: Vec<Reply>,
    /// To something that is not open.
    pub unknown: Vec<Reply>,
}

const ANSWERS: &str = "answers.json";
/// More than any project has. Older ones are dropped.
const MOST_ANSWERS: usize = 2000;
/// Longer cells are no names of columns.
const LONGEST_NAME: usize = 40;
/// An open point has to be this long to be found inside another text.
const SHORTEST: usize = 8;

/// Which columns of a table hold what.
struct Columns {
    question: usize,
    answer: usize,
    by: Option<usize>,
    note: Option<usize>,
}

impl Columns {
    /// Nothing when the row does not name them.
    fn of(cells: &[String]) -> Option<Self> {
        let names: Vec<String> = cells
            .iter()
            .map(|cell| cell.trim().to_lowercase())
            .collect();
        let name = |name: &&String| name.chars().count() <= LONGEST_NAME && !name.contains('?');
        if !names.iter().all(|one| name(&one)) {
            return None;
        }
        let starts = |words: &[&str]| {
            let fits = |name: &String| words.iter().any(|word| name.starts_with(word));
            names.iter().position(fits)
        };
        let answer = starts(&["trả lời", "câu trả lời", "phản hồi", "đáp án", "answer"])?;
        let asks = ["câu hỏi", "question", "nội dung", "vấn đề", "điểm cần"];
        let question = asks.iter().find_map(|word| {
            let mut fits = names.iter().enumerate();
            fits.find(|(at, name)| *at != answer && name.contains(word))
        });
        Some(Self {
            question: question?.0,
            answer,
            by: starts(&[
                "người trả lời",
                "người phản hồi",
                "người xác nhận",
                "answered by",
            ]),
            note: starts(&["ghi chú", "note", "remark"]),
        })
    }
}

/// The open point that a question from a file is about. It can be written with an introduction or with its options.
fn about<'a>(question: &str, open: &'a [Asked]) -> Option<&'a Point> {
    let (bare, whole) = (letters(&open::options(question).0), letters(question));
    let all = || open.iter().map(|asked| &asked.point);
    let same = all().find(|point| letters(&point.text) == bare);
    same.or_else(|| {
        let known = all().map(|point| (letters(&point.text), point));
        let inside = known.filter(|(text, _)| text.len() >= SHORTEST && whole.contains(text));
        inside
            .max_by_key(|(text, _)| text.len())
            .map(|(_, point)| point)
    })
}

impl Project {
    /// What the user or the customer has to decide in all documents. The same question stands there once.
    pub fn questions(&self) -> Questions {
        let answered = self.answered();
        let mut open: Vec<Asked> = Vec::new();
        let mut known: HashMap<String, usize> = HashMap::new();
        for name in self.documents.list() {
            for point in self.open_points(&name).unwrap_or_default() {
                let key = letters(&point.text);
                let Some(asked) = known.get(&key).map(|at| &mut open[*at]) else {
                    known.insert(key.clone(), open.len());
                    let same = |one: &&Answered| letters(&one.question) == key;
                    open.push(Asked {
                        point,
                        documents: vec![name.clone()],
                        before: answered.iter().find(same).cloned(),
                    });
                    continue;
                };
                if !asked.documents.contains(&name) {
                    asked.documents.push(name.clone());
                }
                // A list of questions tells more than a remark in the text.
                let Point {
                    options, proposal, ..
                } = &mut asked.point;
                if options.is_empty() {
                    *options = point.options;
                }
                if proposal.is_none() {
                    *proposal = point.proposal;
                }
                asked.point.remark &= point.remark;
            }
        }
        open.sort_by_key(|asked| asked.point.remark);
        Questions { open, answered }
    }

    /// Newest first.
    fn answered(&self) -> Vec<Answered> {
        let data = fs::read(self.files.root().join(OWN).join(ANSWERS));
        let kept = data
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok());
        kept.unwrap_or_default()
    }

    fn write_answers(&self, answers: &[Answered]) -> Result<()> {
        let data = serde_json::to_vec(answers).map_err(|error| error.to_string())?;
        fs::write(self.files.root().join(OWN).join(ANSWERS), data)
            .map_err(|error| format!("Không ghi được câu trả lời: {error}"))
    }

    /// Remembers what has been answered. Another answer to the same question does not hide the earlier one.
    pub fn keep_answers(&self, given: Vec<Answered>) -> Result<()> {
        let mut all = self.answered();
        let key = |one: &Answered| (letters(&one.question), letters(&one.answer));
        for one in given {
            all.retain(|known| key(known) != key(&one));
            let time = if one.time == 0 { now() } else { one.time };
            all.push(Answered { time, ..one });
        }
        all.sort_by_key(|one| Reverse(one.time));
        all.truncate(MOST_ANSWERS);
        self.write_answers(&all)
    }

    pub fn forget_answer(&self, answer: &Answered) -> Result<()> {
        let mut all = self.answered();
        all.retain(|known| known != answer);
        self.write_answers(&all)
    }

    /// Gives a document another name, also where its answers are kept.
    pub fn rename_document(&self, name: &str, new: &str) -> Result<()> {
        self.documents.rename(name, new)?;
        self.follow_name(name, new)?;
        self.rename_in_conflicts(name, new)?;
        self.rename_in_accepted(name, new)?;
        self.rename_in_runs(name, new)?;
        let mut all = self.answered();
        let names = all.iter_mut().flat_map(|one| &mut one.documents);
        let mut found = false;
        for known in names.filter(|known| *known == name) {
            *known = new.into();
            found = true;
        }
        if found {
            self.write_answers(&all)?;
        }
        Ok(())
    }

    /// An Excel file with questions, in which the customer writes the answers. Answers with a day come on a sheet of
    /// their own.
    pub fn export_questions(&self, posed: &[Posed]) -> Result<Vec<u8>> {
        let (done, open): (Vec<&Posed>, Vec<&Posed>) =
            posed.iter().partition(|one| one.date.is_some());
        if open.is_empty() && done.is_empty() {
            return Err("Chưa có câu hỏi nào để xuất.".into());
        }
        type Column = (&'static str, fn(&Posed) -> String);
        let question: Column = ("Câu hỏi", |one| one.question.clone());
        let answer: Column = ("Trả lời", |one| one.answer.clone());
        let by: Column = ("Người trả lời", |one| {
            one.by.clone().unwrap_or_default()
        });
        let document: Column = ("Tài liệu", |one| one.documents.join(", "));
        let place: Column = ("Mục", |one| one.place.clone());
        let sheet = |name: &str, posed: &[&Posed], columns: &[Column], blank: &[&str]| {
            // Nobody misses a column without anything in it, unless it is there to be filled in.
            let used = |(name, value): &&Column| {
                blank.contains(name) || posed.iter().any(|one| !value(one).trim().is_empty())
            };
            let columns: Vec<&Column> = columns.iter().filter(used).collect();
            let head = columns.iter().map(|(name, _)| name.to_string());
            let mut rows: Vec<Vec<String>> = vec![["STT".into()].into_iter().chain(head).collect()];
            rows.extend(posed.iter().enumerate().map(|(at, one)| {
                let cells = columns.iter().map(|(_, value)| value(one));
                [(at + 1).to_string()].into_iter().chain(cells).collect()
            }));
            let places = columns.iter().enumerate();
            let places = places.filter(|(_, (name, _))| blank.contains(name));
            Sheet {
                name: name.into(),
                rows,
                blank: places.map(|(at, _)| at + 1).collect(),
                choices: posed.iter().map(|one| one.choices.clone()).collect(),
            }
        };
        let mut sheets = Vec::new();
        if !open.is_empty() {
            let columns = [
                question,
                ("Phương án", |one| one.options.join("\n")),
                ("Đề xuất", |one| {
                    one.proposal.clone().unwrap_or_default()
                }),
                answer,
                by,
                ("Ghi chú", |_| String::new()),
                document,
                place,
            ];
            let blank = ["Trả lời", "Người trả lời", "Ghi chú"];
            sheets.push(sheet("Q&A", &open, &columns, &blank));
        }
        if !done.is_empty() {
            let date: Column = ("Ngày", |one| one.date.clone().unwrap_or_default());
            let columns = [question, answer, by, date, document, place];
            let mut known = sheet("Đã trả lời", &done, &columns, &[]);
            known.choices.clear();
            sheets.push(known);
        }
        excel::write_sheets(&sheets, &self.files)
    }

    /// Reads answers from a Word or Excel file with a table of questions. Changes nothing.
    pub fn read_replies(&self, data: &[u8]) -> Result<Replies> {
        let outline = read_outline(data).map_err(|error| error.to_string())?;
        let remarks = read_remarks(data).unwrap_or_default();
        let Questions { open, answered } = self.questions();
        let all = pieces(&outline);
        // Notes at a cell of a row belong to its question.
        let mut beside: HashMap<usize, Vec<String>> = HashMap::new();
        for remark in &remarks.comments {
            let here = |piece: &Piece| match &remark.spot {
                Some(Spot::Cell { sheet, row, .. }) => {
                    piece.at.as_ref() == Some(&(sheet.clone(), row + 1))
                }
                Some(Spot::Words { row, .. }) => !row.is_empty() && piece.cells.starts_with(row),
                None => false,
            };
            if let Some(at) = all.iter().position(here) {
                let text = match &remark.by[..] {
                    "" => remark.text.clone(),
                    by => format!("{by}: {}", remark.text),
                };
                beside.entry(at).or_default().push(text);
            }
        }
        let (mut columns, mut tables, mut sheet) = (None, 0, None);
        let mut found = Replies::default();
        for (at, piece) in all.iter().enumerate() {
            let name = piece.at.as_ref().map(|(name, _)| name);
            if !piece.row || name != sheet {
                (columns, sheet) = (None, name);
            }
            if !piece.row {
                continue;
            }
            if let Some(named) = Columns::of(&piece.cells) {
                (columns, tables) = (Some(named), tables + 1);
                continue;
            }
            let Some(columns) = &columns else { continue };
            let cell = |at: usize| piece.cells.get(at).map_or("", |cell| cell.trim());
            let (question, answer) = (cell(columns.question), cell(columns.answer));
            let mut answer = answer.to_string();
            let notes = columns.note.map(cell).filter(|note| !note.is_empty());
            let notes = notes.map(Into::into).into_iter();
            for note in notes.chain(beside.remove(&at).unwrap_or_default()) {
                let gap = if answer.is_empty() { "" } else { ". " };
                let end = answer.trim_end_matches('.').len();
                answer.truncate(end);
                let _ = write!(answer, "{gap}Ghi chú: {note}");
            }
            if letters(question).is_empty() || letters(&answer).is_empty() {
                continue;
            }
            let by = columns.by.map(cell).filter(|by| !by.is_empty());
            let by = by.map(Into::into).or_else(|| remarks.saved_by.clone());
            let point = about(question, &open);
            let known = answered.iter().any(|one| {
                letters(question).contains(&letters(&one.question))
                    && letters(&one.answer) == letters(&answer)
            });
            // What the file only repeats as a record.
            if point.is_none() && known {
                continue;
            }
            let list = if point.is_some() {
                &mut found.known
            } else {
                &mut found.unknown
            };
            let question = point.map_or(question, |point| &point.text).to_string();
            match list.iter_mut().find(|reply| reply.question == question) {
                Some(reply) if letters(&reply.answer) != letters(&answer) => {
                    let _ = write!(reply.answer, "; {answer}");
                }
                Some(_) => {}
                None => list.push(Reply {
                    question,
                    answer,
                    by,
                }),
            }
        }
        if tables == 0 {
            return Err("Không thấy bảng nào có cột Câu hỏi và cột Trả lời trong file này.".into());
        }
        if found == Replies::default() {
            return Err("Chưa có câu trả lời nào trong file này.".into());
        }
        Ok(found)
    }

    /// Open and answered questions for the agent, in words.
    pub(crate) fn describe_questions(&self) -> String {
        let Questions { open, answered } = self.questions();
        let mut text = String::new();
        let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        for (title, remark) in [("Đang chờ trả lời", false), ("Đang giả định", true)] {
            let some = open.iter().filter(|asked| asked.point.remark == remark);
            let some: Vec<&Asked> = some.collect();
            if some.is_empty() {
                continue;
            }
            let _ = writeln!(text, "{title} ({}):", some.len());
            for Asked {
                point,
                documents,
                before,
            } in some
            {
                let place = [&documents.join(", ")[..], &point.place];
                let place = place.into_iter().filter(|one| !one.is_empty());
                let place = place.collect::<Vec<_>>().join(" · ");
                let _ = write!(text, "- [{place}] {}", line(&point.text));
                if !point.options.is_empty() {
                    let _ = write!(text, " {}", point.options.join(" / "));
                }
                if let Some(proposal) = &point.proposal {
                    let _ = write!(text, " (đề xuất: {})", line(proposal));
                }
                if let Some(before) = before {
                    let _ = write!(text, " → từng được trả lời: {}", line(&before.answer));
                }
                text.push('\n');
            }
        }
        if !answered.is_empty() {
            let _ = writeln!(text, "Đã trả lời ({}), mới nhất trước:", answered.len());
            for one in &answered {
                let by = one.by.as_ref().map(|by| format!(" ({by})"));
                let _ = writeln!(
                    text,
                    "- {} → {}{}",
                    line(&one.question),
                    line(&one.answer),
                    by.unwrap_or_default()
                );
            }
        }
        if text.is_empty() {
            return "Không có câu hỏi nào đang mở, cũng chưa có câu trả lời nào được ghi lại."
                .into();
        }
        cut(text)
    }

    /// How many questions have been answered, for what the agent is told about the project.
    pub(crate) fn count_answers(&self) -> usize {
        self.answered().len()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn project() -> (tempfile::TempDir, Arc<Project>) {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        (folder, project)
    }

    fn save(project: &Project, name: &str, text: &str) {
        let documents = &project.documents;
        documents.next_turn();
        documents.save(name, text, &project.files).unwrap();
    }

    const SRS: &str = "# SRS\n\n## Hủy lịch\n\nHủy trước 24 giờ (Giả định, cần xác nhận).\n\n\
        ## Điểm cần xác nhận\n\n| STT | Câu hỏi | Đề xuất |\n|---|---|---|\n\
        | 1 | Có được đổi lịch không? | Có, một lần |\n| 2 | Ai duyệt bác sĩ? | |\n";
    const LIST: &str = "# Câu hỏi\n\n| Mã | Câu hỏi | Trả lời |\n|---|---|---|\n\
        | Q01 | Có được đổi lịch không?<br>A. Có<br>B. Không | |\n| Q02 | Mấy phòng khám? | |\n";

    fn posed(question: &str, answer: &str) -> Posed {
        Posed {
            question: question.into(),
            answer: answer.into(),
            documents: vec!["SRS.docx".into()],
            place: "Điểm cần xác nhận".into(),
            ..Posed::default()
        }
    }

    fn reply(question: &str, answer: &str, by: Option<&str>) -> Reply {
        Reply {
            question: question.into(),
            answer: answer.into(),
            by: by.map(Into::into),
        }
    }

    #[test]
    fn the_same_question_of_several_documents_is_asked_once() {
        let (_folder, project) = project();
        save(&project, "SRS.docx", SRS);
        save(&project, "Câu hỏi.xlsx", LIST);
        let open = project.questions().open;
        let texts: Vec<_> = open.iter().map(|one| &one.point.text[..]).collect();
        assert_eq!(
            texts,
            [
                "Có được đổi lịch không?",
                "Mấy phòng khám?",
                "Ai duyệt bác sĩ?",
                "Hủy trước 24 giờ"
            ]
        );
        assert_eq!(open[0].documents, ["Câu hỏi.xlsx", "SRS.docx"]);
        assert_eq!(open[0].point.options, ["A. Có", "B. Không"]);
        assert_eq!(open[0].point.proposal.as_deref(), Some("Có, một lần"));
        assert!(open[3].point.remark);
    }

    #[test]
    fn a_customer_answers_in_the_file() {
        let (_folder, project) = project();
        save(&project, "SRS.docx", SRS);
        let mut first = posed("Có được đổi lịch không?", "Có, một lần");
        first.choices = vec!["Có, một lần".into(), "Không".into()];
        first.by = Some("Lan".into());
        let rows = [
            first,
            posed("Ai duyệt bác sĩ?", ""),
            posed("Nhờ xác nhận: Hủy trước 24 giờ", "12"),
            posed("Có bán bảo hiểm không?", "Chưa cần"),
        ];
        let file = project.export_questions(&rows).unwrap();
        let sheets = read_outline(&file).unwrap();
        let head = pieces(&sheets).into_iter().map(|piece| piece.cells);
        let head: Vec<Vec<String>> = head.collect();
        assert_eq!(
            head[0],
            [
                "STT",
                "Câu hỏi",
                "Trả lời",
                "Người trả lời",
                "Ghi chú",
                "Tài liệu",
                "Mục"
            ]
        );
        // What can be picked stands on a sheet of its own.
        assert_eq!(head.last().unwrap()[..2], ["Có, một lần", "Không"]);
        let found = project.read_replies(&file).unwrap();
        assert_eq!(
            found.known,
            [
                reply("Có được đổi lịch không?", "Có, một lần", Some("Lan")),
                reply("Hủy trước 24 giờ", "12", None),
            ]
        );
        assert_eq!(
            found.unknown,
            [reply("Có bán bảo hiểm không?", "Chưa cần", None)]
        );
        let refused = |text: &str| {
            save(&project, "Khác.xlsx", text);
            let documents = &project.documents;
            let file = documents.export("Khác.xlsx", None, &project.files, false);
            project.read_replies(&file.unwrap()).unwrap_err()
        };
        assert!(refused("# A\n\n| Mã | Tên |\n|---|---|\n| 1 | 2 |\n").contains("Không thấy bảng"));
        assert!(refused(LIST).contains("Chưa có câu trả lời"));
    }

    #[test]
    fn answers_stay_when_the_document_goes_on() {
        let (_folder, project) = project();
        save(&project, "SRS.docx", SRS);
        let answered = |question: &str, answer: &str| Answered {
            question: question.into(),
            answer: answer.into(),
            by: Some("Lan".into()),
            documents: vec!["SRS.docx".into()],
            place: String::new(),
            time: 0,
        };
        let given = [
            answered("Có được đổi lịch không?", "Có"),
            answered("Mấy phòng khám?", "Ba"),
        ];
        project.keep_answers(given.to_vec()).unwrap();
        project
            .keep_answers(vec![answered("Có được đổi lịch không?", "Có.")])
            .unwrap();
        let Questions { open, answered } = project.questions();
        let texts = |all: &[Answered]| -> Vec<String> {
            let texts = all.iter().map(|one| one.answer.clone());
            texts.collect()
        };
        assert_eq!(texts(&answered).len(), 2);
        assert!(answered.iter().all(|one| one.time > 0));
        // The document has not followed yet.
        assert_eq!(open[0].before.as_ref().unwrap().answer, "Có.");
        assert_eq!(open[1].before, None);

        let told = project.describe_questions();
        assert!(told.contains("Đang chờ trả lời (2):\n- [SRS.docx · Điểm cần xác nhận] Có được đổi lịch không? (đề xuất: Có, một lần) → từng được trả lời: Có.\n"), "{told}");
        assert!(told.contains("- Mấy phòng khám? → Ba (Lan)\n"), "{told}");

        // A file that repeats what is known brings nothing new.
        let mut known = posed("Mấy phòng khám?", "Ba");
        known.date = Some("24/12/2026".into());
        let rows = [posed("Ai duyệt bác sĩ?", "Trưởng khoa"), known];
        let file = project.export_questions(&rows).unwrap();
        let found = project.read_replies(&file).unwrap();
        assert_eq!(
            found.known,
            [reply("Ai duyệt bác sĩ?", "Trưởng khoa", None)]
        );
        assert_eq!(found.unknown, []);

        project
            .rename_document("SRS.docx", "Đặt lịch.docx")
            .unwrap();
        let answered = project.questions().answered;
        assert!(
            answered
                .iter()
                .all(|one| one.documents == ["Đặt lịch.docx"])
        );
        project.forget_answer(&answered[0]).unwrap();
        assert_eq!(project.questions().answered, answered[1..]);
    }
}
