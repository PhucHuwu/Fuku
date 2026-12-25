//! What is still open in a document: questions without an answer, and what the agent has assumed.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::LazyLock,
};

use regex::Regex;
use serde::Serialize;

use crate::{
    Document, Project, Result,
    checks::{Line, lines_of},
    documents::{Citation, SLIDES, Version},
    markdown,
};

/// Something that the user has to decide.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Point {
    /// The chapter, and the row.
    pub place: String,
    pub text: String,
    /// Answers to choose from, such as `A. Có`.
    pub options: Vec<String>,
    /// What the agent would do.
    pub proposal: Option<String>,
    /// Only a remark somewhere in the text. The others stand in a list that is made for them.
    pub remark: bool,
}

/// What a document consists of, and what it is based on.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Facts {
    pub words: usize,
    /// Sheets in a workbook, and slides in a presentation.
    pub chapters: usize,
    pub tables: usize,
    pub rows: usize,
    pub diagrams: usize,
    /// The files that it cites, and how often.
    pub sources: Vec<(String, usize)>,
    pub versions: Vec<Version>,
}

const OPEN: &str = "cần xác nhận";
/// The agent writes this behind what it has assumed.
static MARK: LazyLock<Regex> = LazyLock::new(|| {
    let mark = r"\([^()]*cần xác nhận[^()]*\)|\[[^\[\]]*cần xác nhận[^\[\]]*\]";
    Regex::new(&format!(r"(?i)\s*(?:{mark})")).unwrap()
});
/// Chapters that list what is open.
const LISTS: [&str; 5] = [
    OPEN,
    "cần làm rõ",
    "chưa chốt",
    "vấn đề còn mở",
    "câu hỏi còn mở",
];
/// What the columns with the important words are called.
const MATTERS: [&str; 5] = ["nội dung", "câu hỏi", "vấn đề", "điểm", "giả định"];
/// Rows and items that only stay as a record.
const SETTLED: [&str; 4] = ["đã xác nhận", "đã chốt", "đã trả lời", "đã duyệt"];
const NOTHING: [&str; 3] = ["không có", "không còn", "chưa có"];

fn has(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

fn starts(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.starts_with(word))
}

/// Where the text is marked. Quoted marks only explain what they mean.
fn marks(text: &str) -> impl Iterator<Item = Range<usize>> {
    let found = MARK.find_iter(text).map(|mark| mark.range());
    found.filter(|mark| !text[..mark.start].ends_with(['"', '“', '«', '\'', '`']))
}

/// The sentence around a mark, without the mark.
fn sentence(text: &str, mark: Range<usize>) -> String {
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?]\s+|\n").unwrap());
    let before = &text[..mark.start];
    let start = END.find_iter(before).last().map_or(0, |end| end.end());
    let after = &text[mark.end..];
    let end = END.find(after).map_or(after.len(), |end| end.start());
    let words = format!("{}{}", &before[start..], &after[..end]);
    let words = MARK.replace_all(&words, "");
    words.trim().trim_end_matches(['.', ';', ',']).into()
}

impl Line {
    fn cells(&self) -> Vec<&str> {
        self.text.split(" | ").map(str::trim).collect()
    }

    pub(crate) fn headers(&self) -> Vec<String> {
        let headers = self
            .head
            .split(" | ")
            .map(|name| name.trim().to_lowercase());
        headers.collect()
    }

    /// The cell in the first column whose name fits.
    fn below(&self, fits: impl Fn(&str) -> bool) -> Option<&str> {
        self.table?;
        let at = self.headers().iter().position(|name| fits(name))?;
        self.cells().get(at).copied()
    }

    /// The words that say the most in a row.
    fn matter(&self) -> String {
        let bare = |cell: &str| MARK.replace_all(cell, "").trim().to_string();
        let named = MATTERS
            .iter()
            .find_map(|word| self.below(|name| name.contains(word)));
        let named = named.map(bare).filter(|cell| !cell.is_empty());
        let cells = self.cells().into_iter().map(bare);
        let longest = || cells.max_by_key(|cell| cell.chars().count());
        named.or_else(longest).unwrap_or_default()
    }

    /// What the row is about: its id, or the name of its only value.
    fn row(&self) -> Option<&str> {
        static ID: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^\p{Lu}[\p{Lu}\d._-]*\d$").unwrap());
        self.table?;
        let cells = self.cells();
        let name = cells.len() == 2 && marks(cells[0]).next().is_none();
        (name || ID.is_match(cells[0])).then_some(cells[0])
    }

    /// The answer that the agent would choose. A dash means that it knows none.
    fn proposal(&self) -> Option<String> {
        let cell = self.below(|name| name.contains("đề xuất") && !name.starts_with("người"))?;
        let words = MARK.replace_all(cell, "").trim().to_string();
        words.contains(char::is_alphanumeric).then_some(words)
    }

    /// Something that nobody has answered, in a table with questions.
    fn unanswered(&self) -> Option<bool> {
        let answer = self
            .below(|name| name.starts_with("trả lời") || name == "câu trả lời" || name == "đáp án");
        answer.map(str::is_empty)
    }

    /// Something in a list of open points that is not settled yet.
    fn listed(&self) -> bool {
        let settled = |cell: &&str| starts(cell, &SETTLED) && !cell.contains('?');
        (self.item || self.table.is_some())
            && !self.cells().iter().any(settled)
            && !starts(&self.matter(), &NOTHING)
    }

    /// What the agent has marked.
    fn marked(&self) -> Vec<String> {
        let cells = self.cells();
        // Such as a person or a date that nobody has named.
        let lacking: Vec<String> = cells
            .iter()
            .zip(self.head.split(" | "))
            .filter(|(cell, _)| self.table.is_some() && cell.to_lowercase() == OPEN)
            .map(|(_, name)| name.trim().to_string())
            .collect();
        if !lacking.is_empty() {
            return vec![format!("{}: {}?", self.matter(), lacking.join(", "))];
        }
        let marked = cells
            .iter()
            .flat_map(|cell| marks(cell).map(|mark| sentence(cell, mark)));
        let marked: Vec<String> = marked.collect();
        // The mark can stand in a cell of its own.
        if marked.iter().any(String::is_empty) {
            return vec![self.matter()];
        }
        if marked.is_empty() && cells.iter().any(|cell| starts(cell, &[OPEN])) {
            return vec![self.matter()];
        }
        marked
    }
}

/// Parts a question from the answers below it, such as `A. Có` and `B. Không`.
pub(crate) fn options(text: &str) -> (String, Vec<String>) {
    static OPTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-H][.)]\s+\S").unwrap());
    let lines = text.lines().map(str::trim);
    let (options, words): (Vec<&str>, Vec<&str>) = lines.partition(|line| OPTION.is_match(line));
    if options.len() < 2 {
        return (text.into(), Vec::new());
    }
    let options = options.into_iter().map(Into::into).collect();
    (words.join("\n").trim().into(), options)
}

impl Project {
    /// What the user has to decide in the newest version of a document.
    pub fn open_points(&self, name: &str) -> Result<Vec<Point>> {
        let mut document = self.documents.load(name, None)?;
        document.text = markdown::without_sources(&document.text);
        let (mut points, mut known) = (Vec::new(), BTreeSet::new());
        let mut chapter = String::new();
        for line in lines_of(&document, &self.files) {
            if line.heading() {
                chapter = line.text;
                continue;
            }
            let listed = match line.unanswered() {
                Some(true) => true,
                Some(false) => continue,
                None => has(&chapter, &LISTS) && line.listed(),
            };
            let found = if listed {
                vec![line.matter()]
            } else {
                line.marked()
            };
            let place = [Some(&chapter[..]), line.row()];
            let place = place.into_iter().flatten().filter(|one| !one.is_empty());
            let place = place.collect::<Vec<_>>().join(" · ");
            let proposal = line.proposal();
            for text in found {
                let same: String = text.to_lowercase().split_whitespace().collect();
                if text.is_empty() || !known.insert(same) {
                    continue;
                }
                let (text, options) = options(&text);
                points.push(Point {
                    place: place.clone(),
                    text,
                    options,
                    proposal: proposal.clone(),
                    remark: !listed,
                });
            }
        }
        points.sort_by_key(|point| point.remark);
        Ok(points)
    }

    pub fn facts(&self, name: &str) -> Result<Facts> {
        let document = self.documents.load(name, None)?;
        let mut sources = BTreeMap::new();
        for found in Citation::all(&document.text) {
            *sources.entry(found.path).or_insert(0) += 1;
        }
        let mut sources: Vec<(String, usize)> = sources.into_iter().collect();
        sources.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let diagrams = document.diagrams().len();
        let bare = Document {
            text: markdown::without_sources(&document.text),
            ..document
        };
        let lines = lines_of(&bare, &self.files);
        let words = |text: &str| {
            let words = text.split_whitespace();
            words
                .filter(|word| word.contains(char::is_alphanumeric))
                .count()
        };
        let tables: BTreeSet<usize> = lines.iter().filter_map(|line| line.table).collect();
        // Below the title of a slide, headings only start its cards.
        let deepest = if name.ends_with(SLIDES) { 2 } else { 6 };
        let chapter = |line: &&Line| (1..=deepest).contains(&line.level);
        Ok(Facts {
            words: lines.iter().map(|line| words(&line.text)).sum(),
            chapters: lines.iter().filter(chapter).count(),
            tables: tables.len(),
            rows: lines.iter().filter(|line| line.table.is_some()).count(),
            diagrams,
            sources,
            versions: self.documents.history(name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(name: &str, text: &str) -> Vec<Point> {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.txt"), "Mỗi ca 20 phút\n").unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        project.documents.save(name, text, &project.files).unwrap();
        project.open_points(name).unwrap()
    }

    fn point(place: &str, text: &str, remark: bool) -> Point {
        Point {
            place: place.into(),
            text: text.into(),
            options: Vec::new(),
            proposal: None,
            remark,
        }
    }

    #[test]
    fn open_points_come_before_what_is_only_marked() {
        let text = "# SRS\n\nChỗ ghi \"(Giả định, cần xác nhận)\" là đề xuất.\n\n## Đặt lịch\n\n\
            Mỗi ca 20 phút [[a.txt:1]]. Hủy trước 24 giờ (Giả định, cần xác nhận). Hết.\n\n\
            | Mục | Nội dung |\n|---|---|\n| Actor | Bệnh nhân; lễ tân (Giả định, cần xác nhận) |\n\n\
            ## Phi chức năng\n\n| Mã | Yêu cầu | Ghi chú |\n|---|---|---|\n\
            | NFR01 | Trang tải trong 3 giây **(Giả định, cần xác nhận)** | |\n\
            | NFR02 | Chạy được trên Chrome và Edge | (Giả định, cần xác nhận) |\n\
            | NFR03 | Xem Điểm cần xác nhận ở cuối | |\n\n\
            ## Điểm cần xác nhận\n\nKhách hàng trả lời giúp:\n\n\
            | STT | Nội dung | Ảnh hưởng tới | Người trả lời |\n|---|---|---|---|\n\
            | 1 | Có được đổi lịch không? | UC02 | Lễ tân trưởng của phòng khám |\n\
            | 2 | Đã duyệt rồi có hủy được không? | UC02 | Khách hàng |\n\
            | 3 | Thanh toán khi đặt | UC01 | Đã xác nhận ngày 12/5 |\n";
        assert_eq!(
            open("SRS.docx", text),
            [
                point("Điểm cần xác nhận", "Có được đổi lịch không?", false),
                point(
                    "Điểm cần xác nhận",
                    "Đã duyệt rồi có hủy được không?",
                    false
                ),
                point("Đặt lịch", "Hủy trước 24 giờ", true),
                point("Đặt lịch · Actor", "Bệnh nhân; lễ tân", true),
                point("Phi chức năng · NFR01", "Trang tải trong 3 giây", true),
                point(
                    "Phi chức năng · NFR02",
                    "Chạy được trên Chrome và Edge",
                    true
                ),
            ]
        );
        let none = "# SRS\n\n## Điểm cần xác nhận\n\n- Không có.\n";
        assert!(open("SRS.docx", none).is_empty());
    }

    #[test]
    fn questions_without_an_answer_are_open() {
        let text = "# Câu hỏi\n\n| Mã | Chủ đề | Câu hỏi | Phương án đề xuất | Trả lời |\n|---|---|---|---|---|\n\
            | Q01 | Lịch | Có được đổi lịch không?<br>A. Có<br>B. Không | A, trước 24 giờ | |\n\
            | Q02 | Tiền | Trả trước hay sau? | Trả sau | Trả sau |\n";
        let mut wanted = point("Câu hỏi · Q01", "Có được đổi lịch không?", false);
        wanted.options = vec!["A. Có".into(), "B. Không".into()];
        wanted.proposal = Some("A, trước 24 giờ".into());
        assert_eq!(open("Câu hỏi làm rõ.xlsx", text), [wanted]);
    }

    #[test]
    fn the_agent_proposes_answers() {
        let text = "# SRS\n\n## Điểm cần xác nhận\n\n\
            | STT | Nội dung | Đề xuất | Người đề xuất |\n|---|---|---|---|\n\
            | 1 | Hủy trước bao lâu? | 24 giờ (Giả định, cần xác nhận) [[a.txt:1]] | Lan |\n\
            | 2 | Danh sách bác sĩ lấy từ đâu? | – | Lan |\n\
            | 3 | Ai duyệt? | | Lan |\n";
        let points = open("SRS.docx", text);
        let proposals = points.iter().map(|point| point.proposal.as_deref());
        assert_eq!(proposals.collect::<Vec<_>>(), [Some("24 giờ"), None, None]);
        let named = text.replace("| Đề xuất |", "| Ghi chú |");
        let points = open("SRS.docx", &named);
        assert!(points.iter().all(|point| point.proposal.is_none()));
    }

    #[test]
    fn what_a_meeting_left_open_is_found() {
        let text = "# Biên bản\n\n## Việc cần làm\n\n| STT | Việc | Người làm | Hạn |\n|---|---|---|---|\n\
            | 1 | Chốt các điểm cần xác nhận | Mai | 01/12 |\n\
            | 2 | Lấy báo giá máy tính bảng | Cần xác nhận | Cần xác nhận |\n\n\
            ## Vấn đề còn mở\n\n| STT | Vấn đề | Tình trạng |\n|---|---|---|\n\
            | 1 | Cho khách đặt phòng | Để bàn sau, vì Vũ lo ngại về bảo mật |\n";
        assert_eq!(
            open("Biên bản.docx", text),
            [
                point("Vấn đề còn mở", "Cho khách đặt phòng", false),
                point(
                    "Việc cần làm",
                    "Lấy báo giá máy tính bảng: Người làm, Hạn?",
                    true
                ),
            ]
        );
    }

    #[test]
    fn professional_documents_have_open_points_too() {
        let text = "\\documentclass{article}\n\\begin{document}\n\\section{Quy tắc}\nKhóa sau 5 lần sai (Giả định, cần xác nhận).\n\
            \\section{Điểm cần xác nhận}\nCác điểm sau:\n\\begin{itemize}\n\\item Ai duyệt lịch?\n\\end{itemize}\n\\end{document}\n";
        assert_eq!(
            open("SRS.pdf", text),
            [
                point("Điểm cần xác nhận", "Ai duyệt lịch?", false),
                point("Quy tắc", "Khóa sau 5 lần sai", true),
            ]
        );
    }

    #[test]
    fn a_document_tells_what_it_consists_of() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::write(folder.path().join(name), "Một\nHai\n").unwrap();
        }
        let project = Project::open(folder.path(), None).unwrap();
        let text = "# SRS\n\nMỗi ca 20 phút [[b.txt:1]] – [[a.txt:1]] [[b.txt:2]].\n\n| Mã | Tên |\n|---|---|\n| 1 | Đặt lịch |\n| 2 | Hủy |\n";
        let save = |text: &str| {
            let saved = project.documents.save("SRS.docx", text, &project.files);
            saved.unwrap();
        };
        save(text);
        project.documents.next_turn();
        save(&text.replace("Hủy", "Đổi"));
        let facts = project.facts("SRS.docx").unwrap();
        assert_eq!((facts.words, facts.chapters), (10, 1));
        assert_eq!((facts.tables, facts.rows, facts.diagrams), (1, 2, 0));
        assert_eq!(facts.sources, [("b.txt".into(), 2), ("a.txt".into(), 1)]);
        let versions: Vec<u32> = facts.versions.iter().map(|one| one.version).collect();
        assert_eq!(versions, [1, 2]);
    }
}
