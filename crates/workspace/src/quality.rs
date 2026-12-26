//! Whether requirements are written so that others can build and test them, by rules that need no AI. The rules follow
//! what INCOSE and EARS ask for.

use std::{collections::BTreeMap, sync::LazyLock};

use regex::Regex;
use serde::Serialize;

use crate::{
    Project,
    checks::{VAGUE, kind},
    trace::Subject,
};

/// Ids that begin like this belong to requirements. The first ones are the longest.
const KINDS: [&str; 13] = [
    "NFR", "PCN", "REQ", "YCPCN", "YCCN", "FR", "BR", "UR", "SR", "RQ", "US", "YC", "CN",
];
const QUALITIES: [&str; 3] = ["NFR", "PCN", "YCPCN"];
/// How fast, how much, how often: these need a number.
const MEASURED: [&str; 12] = [
    "phản hồi",
    "hiệu năng",
    "tốc độ",
    "tải trang",
    "chịu tải",
    "đồng thời",
    "cùng lúc",
    "sẵn sàng",
    "gián đoạn",
    "dung lượng",
    "sao lưu",
    "khôi phục",
];
const STORY: &str = "US";
/// More than nobody can test, these leave open what has to be done.
const ESCAPES: [&str; 7] = [
    "khi cần thiết",
    "nếu cần",
    "tùy trường hợp",
    "tuỳ trường hợp",
    "trong khả năng",
    "nếu được",
    "bao gồm nhưng không giới hạn",
];
/// These only tell something together with a number.
const SPEEDS: [&str; 5] = ["nhanh", "ổn định", "thuận tiện", "đơn giản", "bảo mật cao"];
/// Words of a sentence that is too long to follow.
const LONGEST: usize = 60;
/// Fewer words do not tell what has to be done.
const SHORTEST: usize = 5;

/// Words that oblige somebody.
static DUTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:phải|không được|cho phép|cần phải|bắt buộc|shall|must)\b").unwrap()
});
static EITHER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"và\s*/\s*hoặc|and\s*/\s*or").unwrap());
static ACCEPTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"acceptance|tiêu chí|điều kiện chấp nhận|\bgiven\b|\bwhen\b|\bac\d").unwrap()
});
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.;!?]\s+|\n| \| ").unwrap());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fault {
    /// Words that nobody can test.
    Vague,
    /// It leaves open whether or when it applies.
    Escape,
    /// Several requirements with one id.
    Several,
    /// A quality without a number.
    Unmeasured,
    Short,
    Long,
    /// Another id says the same.
    Twice,
    /// A user story without acceptance criteria.
    Unaccepted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Remark {
    pub fault: Fault,
    /// What it is about: words of the requirement or another id.
    pub words: String,
}

/// A requirement, and what makes it hard to build or to test.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quality {
    #[serde(flatten)]
    pub about: Subject,
    pub remarks: Vec<Remark>,
}

fn has(text: &str, word: &str) -> bool {
    let whole = |at: usize| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        ![before, after]
            .into_iter()
            .flatten()
            .any(char::is_alphanumeric)
    };
    text.match_indices(word).any(|(at, _)| whole(at))
}

/// Words of somebody else, often with a question about them.
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"[^\"\n]*\"|“[^”\n]*”").unwrap());

/// What a requirement says, without its id and in small letters.
fn plain(id: &str, text: &str) -> String {
    text.replacen(id, "", 1).to_lowercase()
}

/// `row` holds only what stands in one row of a table.
fn remarks(id: &str, text: &str, row: bool) -> Vec<Remark> {
    let text = plain(id, text);
    let said = QUOTED.replace_all(&text, "\"\"");
    let kind = kind(id);
    let mut found = Vec::new();
    let mut add = |fault, words: &str| {
        found.push(Remark {
            fault,
            words: words.trim().into(),
        });
    };
    let number = text.contains(|char: char| char.is_ascii_digit());
    for word in VAGUE.iter().filter(|word| has(&said, word)) {
        add(Fault::Vague, word);
    }
    let covered = |word: &str| {
        VAGUE
            .iter()
            .any(|vague| vague.contains(word) && has(&said, vague))
    };
    for word in SPEEDS
        .iter()
        .filter(|word| has(&said, word) && !covered(word))
    {
        if !number {
            add(Fault::Vague, word);
        }
    }
    for word in ESCAPES.iter().filter(|word| has(&said, word)) {
        add(Fault::Escape, word);
    }
    let words = |text: &str| text.split_whitespace().count();
    if let Some(either) = EITHER.find(&said) {
        add(Fault::Several, either.as_str());
    } else if row {
        let duties = SENTENCE.split(&text).filter(|one| DUTY.is_match(one));
        if duties.count() > 2 {
            add(Fault::Several, "");
        }
    }
    if QUALITIES.contains(&kind) && !number && MEASURED.iter().any(|word| has(&said, word)) {
        add(Fault::Unmeasured, "");
    }
    if words(&text.replace('|', " ")) < SHORTEST {
        add(Fault::Short, "");
    }
    let long = SENTENCE.split(&text).find(|one| words(one) > LONGEST);
    if let Some(long) = long {
        let start: Vec<&str> = long.split_whitespace().take(8).collect();
        add(Fault::Long, &format!("{}…", start.join(" ")));
    }
    if kind == STORY && !row && !ACCEPTED.is_match(&text) {
        add(Fault::Unaccepted, "");
    }
    found
}

/// What it obliges to, to find two that say the same.
fn core(id: &str, text: &str) -> String {
    let text = plain(id, text);
    text.chars().filter(|char| char.is_alphanumeric()).collect()
}

impl Project {
    /// All requirements in the documents of Fuku, in their order.
    pub fn qualities(&self) -> Vec<Quality> {
        let mut first: BTreeMap<String, String> = BTreeMap::new();
        let requirements = self.requirements().into_iter();
        let requirements = requirements.filter(|(about, ..)| KINDS.contains(&kind(&about.id)));
        requirements
            .map(|(about, text, row)| {
                let mut remarks = remarks(&about.id, &text, row);
                match first.get(&core(&about.id, &text)) {
                    Some(other) => remarks.push(Remark {
                        fault: Fault::Twice,
                        words: other.clone(),
                    }),
                    None => {
                        first.insert(core(&about.id, &text), about.id.clone());
                    }
                }
                Quality { about, remarks }
            })
            .collect()
    }

    /// The remarks about one document, for the agent.
    pub(crate) fn weak_requirements(&self, name: &str) -> Vec<String> {
        let all = self.qualities().into_iter();
        let weak = all.filter(|one| one.about.document == name && !one.remarks.is_empty());
        weak.map(|one| {
            let remarks: Vec<String> = one.remarks.iter().map(Remark::told).collect();
            format!("{}: {}", one.about.id, remarks.join("; "))
        })
        .collect()
    }
}

impl Remark {
    fn told(&self) -> String {
        let words = &self.words;
        match self.fault {
            Fault::Vague => format!("\"{words}\" không đo được"),
            Fault::Escape => format!("\"{words}\" để ngỏ khi nào phải làm"),
            Fault::Several if words.is_empty() => "gộp nhiều yêu cầu trong một mã".into(),
            Fault::Several => format!("\"{words}\" gộp nhiều yêu cầu"),
            Fault::Unmeasured => "chưa có con số để đo".into(),
            Fault::Short => "quá ngắn, chưa rõ phải làm gì".into(),
            Fault::Long => format!("câu quá dài: \"{words}\""),
            Fault::Twice => format!("trùng với {words}"),
            Fault::Unaccepted => "chưa có acceptance criteria".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faults(id: &str, text: &str, row: bool) -> Vec<Fault> {
        let remarks = remarks(id, text, row);
        remarks.into_iter().map(|remark| remark.fault).collect()
    }

    #[test]
    fn a_clear_requirement_has_no_remarks() {
        for (id, text) in [
            (
                "FR01",
                "FR01 | Khi khách bấm Đặt lịch, hệ thống phải gửi mã OTP tới số điện thoại đã nhập | Cao",
            ),
            (
                "NFR01",
                "NFR01 | Trang danh sách phải hiện trong 2 giây với 200 người dùng cùng lúc",
            ),
            (
                "BR01",
                "BR01 | Khách chỉ được hủy lịch trước giờ khám ít nhất 2 giờ",
            ),
        ] {
            assert_eq!(faults(id, text, true), [], "{text}");
        }
    }

    #[test]
    fn what_nobody_can_test_is_found() {
        let cases = [
            (
                "NFR02",
                "Hệ thống phải phản hồi nhanh chóng cho người dùng",
                vec![Fault::Vague, Fault::Unmeasured],
            ),
            (
                "NFR04",
                "Dữ liệu trên đường truyền phải được mã hóa bằng HTTPS",
                vec![],
            ),
            (
                "NFR03",
                "Hệ thống phải chạy ổn định trong giờ cao điểm",
                vec![Fault::Vague],
            ),
            (
                "FR02",
                "Hệ thống phải gửi thông báo cho khách khi cần thiết",
                vec![Fault::Escape],
            ),
            (
                "FR03",
                "Hệ thống phải gửi email và/hoặc SMS cho khách",
                vec![Fault::Several],
            ),
            ("FR04", "Quản lý lịch", vec![Fault::Short]),
            (
                "FR05",
                "Hệ thống phải nhắc lịch trước 1 ngày (cần xác nhận)",
                // The page about open points tells that.
                vec![],
            ),
        ];
        for (id, text, wanted) in cases {
            assert_eq!(
                faults(id, &format!("{id} | {text}"), true),
                wanted,
                "{text}"
            );
        }
        let several =
            "FR06 | Hệ thống phải lưu lịch. Hệ thống phải gửi email. Hệ thống phải khóa giờ đó.";
        assert_eq!(faults("FR06", several, true), [Fault::Several]);
        // Somebody asks what the customer has meant.
        let asked = "FR07 | Hệ thống phải cho thủ thư ghi mượn sách | Nguồn ghi \"nhanh chóng\": tối đa bao lâu?";
        assert_eq!(faults("FR07", asked, true), []);
        // A section may well have several sentences.
        assert_eq!(faults("FR06", several, false), []);
        let story = "US01 Đặt lịch\nLà bệnh nhân, tôi muốn đặt lịch để không phải chờ";
        assert_eq!(faults("US01", story, false), [Fault::Unaccepted]);
        let story = format!("{story}\nAcceptance criteria\nGiven tôi đã đăng nhập");
        assert_eq!(faults("US01", &story, false), []);
    }

    #[test]
    fn requirements_of_all_documents_are_read() {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let text = "# SRS\n\n| Mã | Nội dung |\n|---|---|\n| FR01 | Hệ thống phải gửi mã OTP khi khách đăng ký |\n| FR02 | Hệ thống phải gửi mã OTP khi khách đăng ký |\n| API01 | Gửi mã |\n";
        project
            .documents
            .save("SRS.docx", text, &project.files)
            .unwrap();
        let found = project.qualities();
        let ids: Vec<_> = found.iter().map(|one| &*one.about.id).collect();
        assert_eq!(ids, ["FR01", "FR02"]);
        assert!(found[0].remarks.is_empty());
        assert_eq!(
            project.weak_requirements("SRS.docx"),
            ["FR02: trùng với FR01"]
        );
        assert!(project.weak_requirements("Khác.docx").is_empty());
    }
}
