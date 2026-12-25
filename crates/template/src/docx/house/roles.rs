//! What the texts of a cover say: the name of the document, its version, who wrote it and so on.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::dates::{self, Day};
use crate::model::{clean, clean_with_origins, loose};

/// Something that a cover says about a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Title,
    Project,
    Customer,
    Company,
    Code,
    ProjectCode,
    Version,
    Date,
    Status,
    Author,
    Reviewer,
    Approver,
}

/// What people write beside a value. The first one that fits counts.
const LABELS: [(Role, &str); 12] = [
    (
        Role::ProjectCode,
        r"mã(?: số| hiệu)? dự án|project (?:code|id|no|number)",
    ),
    (
        Role::Code,
        r"mã(?: số| hiệu)?(?: tài liệu)?|số hiệu|ký hiệu|số|document (?:code|id|no|number|ref|reference)|doc\.? (?:code|id|no)|reference",
    ),
    (
        Role::Title,
        r"(?:tên |tiêu đề )?tài liệu|tiêu đề|document(?: name| title)?|title",
    ),
    (
        Role::Project,
        r"(?:tên )?(?:dự án|hệ thống|phần mềm|sản phẩm|ứng dụng)|(?:project|system|product)(?: name| title)?",
    ),
    (
        Role::Customer,
        r"(?:tên )?khách hàng|chủ đầu tư|đơn vị (?:yêu cầu|sử dụng|thụ hưởng)|bên a|(?:customer|client)(?: name)?",
    ),
    (
        Role::Company,
        r"(?:tên )?công ty|đơn vị(?: thực hiện| phát triển| lập| tư vấn)?|nhà thầu|bên b|company(?: name)?|organi[sz]ation|vendor|supplier",
    ),
    (
        Role::Version,
        r"phiên bản(?: số| hiện tại| tài liệu)?|lần ban hành|(?:document )?version(?: no| number)?|ver|rev(?:ision)?(?: no)?",
    ),
    (
        Role::Date,
        r"ngày(?: ban hành| hiệu lực| lập| tạo| cập nhật| phát hành| viết| hoàn thành| tháng)?|thời gian|(?:issue|issued|effective|release|creation|created|update|updated|last updated|publish) date|date(?: of issue)?",
    ),
    (Role::Status, r"trạng thái|tình trạng|status"),
    (
        Role::Author,
        r"(?:người )?(?:lập|viết|soạn|soạn thảo|biên soạn|thực hiện)|người tạo|tác giả|authors?|(?:prepared|written|created|drafted) by|originator",
    ),
    (
        Role::Reviewer,
        r"(?:người )?(?:kiểm tra|rà soát|soát xét|xem xét|review)|(?:reviewed|checked|verified) by|reviewers?",
    ),
    (
        Role::Approver,
        r"(?:người )?(?:duyệt|phê duyệt)|approved by|approvers?|approval",
    ),
];

/// Text in brackets that people are meant to replace, such as `<Project Name>`.
static BLANK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:<|\[|«|\{)+\s*([^<>\[\]«»{}]+?)\s*(?:>|\]|»|\})+$").unwrap());

impl Role {
    pub const ALL: [Self; 12] = [
        Self::Title,
        Self::Project,
        Self::Customer,
        Self::Company,
        Self::Code,
        Self::ProjectCode,
        Self::Version,
        Self::Date,
        Self::Status,
        Self::Author,
        Self::Reviewer,
        Self::Approver,
    ];

    /// The role that a label such as "Người duyệt" or "Mã tài liệu (Document code)" announces.
    pub fn of(label: &str) -> Option<Self> {
        static ALL: LazyLock<Vec<(Role, Regex)>> = LazyLock::new(|| {
            let whole = |words: &str| Regex::new(&format!("^(?:{words})$")).unwrap();
            LABELS.map(|(role, words)| (role, whole(words))).into()
        });
        let label = loose(label);
        // Labels in two languages, and notes behind a label.
        let parts = label.split(['/', '(', ')', '\n']).map(loose);
        std::iter::once(label.clone())
            .chain(parts)
            .find_map(|label| {
                let found = ALL.iter().find(|(_, words)| words.is_match(&label));
                found.map(|(role, _)| *role)
            })
    }

    /// Somebody who signs after the document is written.
    pub fn signs_later(self) -> bool {
        matches!(self, Self::Reviewer | Self::Approver)
    }

    pub fn is_person(self) -> bool {
        self == Self::Author || self.signs_later()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Tên tài liệu",
            Self::Project => "Tên dự án",
            Self::Customer => "Khách hàng",
            Self::Company => "Công ty",
            Self::Code => "Mã tài liệu",
            Self::ProjectCode => "Mã dự án",
            Self::Version => "Phiên bản",
            Self::Date => "Ngày",
            Self::Status => "Trạng thái",
            Self::Author => "Người viết",
            Self::Reviewer => "Người review",
            Self::Approver => "Người duyệt",
        }
    }

    /// Whether the value may contain a dash, so that what follows one still belongs to it.
    fn has_dashes(self) -> bool {
        !matches!(self, Self::Code | Self::Version | Self::Date)
    }

    fn is_name(self) -> bool {
        matches!(
            self,
            Self::Title | Self::Project | Self::Customer | Self::Company
        )
    }
}

/// What a text says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    This(Role),
    /// Something that somebody adds by hand later, such as the day of a signature.
    Later,
}

/// A piece of a line that says one thing, such as "Version: 1.2" or a name between tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// Where it stands in the line.
    pub place: Range<usize>,
    pub text: String,
    /// What it says, and where the value stands in the line.
    pub found: Option<(Says, Range<usize>)>,
}

/// Splits the lines of a cell or a paragraph and finds what they say. `label` is what stands beside or above them.
pub fn units(lines: &[&str], label: Option<Role>) -> Vec<Vec<Unit>> {
    // The role of the next value, and the person that everything is about.
    let mut waiting = label;
    let mut person = label.filter(|role| role.is_person());
    let mut all: Vec<Vec<Unit>> = lines
        .iter()
        .map(|line| of_line(line, &mut waiting, &mut person))
        .collect();
    if let Some(role) = waiting {
        // Nothing stands behind or below the label yet.
        let place = match lines
            .iter()
            .zip(&all)
            .rposition(|(_, units)| !units.is_empty())
        {
            Some(index) if label.is_none() => Some((index, lines[index].trim_end().len())),
            None if !lines.is_empty() => Some((0, 0)),
            _ => None,
        };
        if let Some((index, at)) = place {
            all[index].push(Unit {
                place: at..at,
                text: String::new(),
                found: Some((Says::This(role), at..at)),
            });
        }
    }
    all
}

fn of_line(line: &str, waiting: &mut Option<Role>, person: &mut Option<Role>) -> Vec<Unit> {
    static APART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\t\n]+|[ \u{a0}]{2,}").unwrap());
    static JOINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s[–—|-]\s").unwrap());
    let mut all: Vec<Unit> = Vec::new();
    for part in split(line, 0..line.len(), &APART) {
        // The piece whose value goes on behind a dash, as in "Customer: ABC – Hanoi".
        let mut open: Option<usize> = None;
        for place in split(line, part, &JOINT) {
            let text = clean(&line[place.clone()]);
            if text.is_empty() {
                continue;
            }
            let found = match labelled(line, &place) {
                Some((role, value)) if value.is_empty() => {
                    *waiting = Some(role);
                    None
                }
                Some(found) => {
                    *waiting = None;
                    Some(found)
                }
                None => match waiting.take() {
                    Some(role) => Some((role, behind_name(line, &place))),
                    None => obvious(line, &place),
                },
            };
            if found.is_none()
                && waiting.is_none()
                && let Some(last) = open.map(|index| &mut all[index])
                && let Some((_, value)) = &mut last.found
            {
                value.end = place.end;
                last.place.end = place.end;
                last.text = clean(&line[last.place.clone()]);
                continue;
            }
            let goes_on = |(role, value): &(Role, Range<usize>)| {
                role.has_dashes() && value.start > place.start
            };
            open = found.as_ref().is_some_and(goes_on).then_some(all.len());
            if let Some(role) = found.as_ref().map(|(role, _)| *role).or(*waiting)
                && role.is_person()
            {
                *person = Some(role);
            }
            let found = found.map(|(role, value)| {
                let later = role == Role::Date && person.is_some_and(Role::signs_later);
                (if later { Says::Later } else { Says::This(role) }, value)
            });
            all.push(Unit { place, text, found });
        }
    }
    all
}

/// Parts of a range that stand between matches, without the space around them.
fn split(line: &str, range: Range<usize>, between: &Regex) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut from = range.start;
    let gaps = between.find_iter(&line[range.clone()]);
    let gaps: Vec<_> = gaps
        .map(|gap| range.start + gap.start()..range.start + gap.end())
        .collect();
    for gap in gaps {
        parts.push(trim(line, from..gap.start));
        from = gap.end;
    }
    parts.push(trim(line, from..range.end));
    parts
}

fn trim(line: &str, range: Range<usize>) -> Range<usize> {
    let text = &line[range.clone()];
    let start = range.start + (text.len() - text.trim_start().len());
    start..start + text.trim().len()
}

/// "Version: 1.2" says that the version is 1.2.
fn labelled(line: &str, place: &Range<usize>) -> Option<(Role, Range<usize>)> {
    let (at, sign) = line[place.clone()]
        .char_indices()
        .find(|(_, char)| matches!(char, ':' | '：'))?;
    let role = Role::of(&line[place.start..place.start + at])?;
    let value = place.start + at + sign.len_utf8()..place.end;
    Some((role, trim(line, value)))
}

/// Without "Họ tên:" in front of the name of a person.
fn behind_name(line: &str, place: &Range<usize>) -> Range<usize> {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:họ (?:và )?tên|full name|name)\s*:\s*").unwrap());
    let start = NAME.find(&line[place.clone()]).map_or(0, |name| name.end());
    place.start + start..place.end
}

/// What a text says without a label: a version, a date, or a place that wants to be filled.
fn obvious(line: &str, place: &Range<usize>) -> Option<(Role, Range<usize>)> {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:v|ver|version|phiên bản|rev)\.?\s*([<\[]?x\.x[>\]]?|\d+(?:\.\d+)+)$")
            .unwrap()
    });
    /// What a paper is about: "Về việc xây dựng phần mềm ABC".
    static SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:về việc|v/v)\b.*?\b((?:dự án|hệ thống|phần mềm|ứng dụng|trang web|website|cổng|nền tảng)\b.*)$")
            .unwrap()
    });
    /// Papers begin with "Hà Nội, 09/2026".
    static TOWN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\p{Lu}[\p{L}.]*(?: (?:\p{Lu}[\p{L}.]*|phố)){0,5}, *$").unwrap()
    });
    let text = clean_with_origins(&line[place.clone()]);
    let original = |range: Range<usize>| {
        let (start, end) = text.original(range.start, range.end);
        place.start + start..place.start + end
    };
    if let Some(found) = VERSION.captures(&text.text) {
        return Some((Role::Version, original(found.get(1)?.range())));
    }
    if let Some(blank) = BLANK.captures(&text.text)
        && let Some(role) = Role::of(&blank[1])
    {
        return Some((role, place.clone()));
    }
    if let Some(found) = SUBJECT.captures(&text.text) {
        return Some((Role::Project, original(found.get(1)?.range())));
    }
    // A date in a sentence is about something else.
    let date = dates::find(&text.text)?;
    let before = &text.text[..date.start];
    let alone =
        before.is_empty() || before.ends_with([',', ' ']) && date.len() * 2 >= text.text.len();
    (alone || TOWN.is_match(before)).then(|| (Role::Date, original(date)))
}

/// What a cover says when it has no labels, from its longest and largest lines.
pub fn is_title(text: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:đặc tả|tài liệu|hồ sơ|yêu cầu|phân tích|thiết kế|giải pháp|kịch bản|kế hoạch|quy trình|báo cáo|biên bản|hướng dẫn|đề xuất|specifications?|requirements?|srs|urd|brd|frs|design|solution|test plan|test cases?|manual|guide|report|minutes|proposal)\b").unwrap()
    });
    WORDS.is_match(text)
}

pub fn is_project(text: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:dự án|hệ thống|phần mềm|ứng dụng|trang web|website|cổng|nền tảng|project|system|application|platform)\b").unwrap()
    });
    WORDS.is_match(text)
}

pub fn is_company(text: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:tổng )?(?:công ty|cty|tập đoàn|ngân hàng|trung tâm|viện|sở|bộ|cục|ủy ban|ubnd|trường|bệnh viện|phòng|khoa|đơn vị)\b|\b(?:jsc|llc|ltd|corp|corporation|inc|group|software|solutions)\.?$").unwrap()
    });
    WORDS.is_match(text)
}

/// The motto of the country, lines of signs and the like are never replaced.
pub fn is_ornament(text: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^cộng hòa xã hội chủ nghĩa|^cộng hoà xã hội chủ nghĩa|^độc lập\b|^\(ký|^[\W_o0]*$").unwrap()
    });
    WORDS.is_match(text)
}

/// Whether a text only holds the place for a real one.
pub fn is_blank(text: &str) -> bool {
    static SIGNS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^[.…_\s]*$|^x[x._\s-]*$|^(?:d{1,2}|m{1,2})[/.-](?:d{1,2}|m{1,2})[/.-]y{4}$",
        )
        .unwrap()
    });
    BLANK.is_match(text) || SIGNS.is_match(text)
}

/// A name without the words in front of it that only say what it names.
pub fn core(name: &str) -> String {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:(?:tài liệu|dự án|hệ thống|phần mềm|ứng dụng|project|system) )+").unwrap()
    });
    let name = loose(name);
    WORDS.replace(&name, "").into_owned()
}

fn is_upper(text: &str) -> bool {
    let mut letters = text.chars().filter(|char| char.is_alphabetic());
    letters.clone().count() > 1 && letters.all(|char| !char.is_lowercase())
}

/// What stands in place of `old`, if anything changes. A real text of the sample must not stay without a value:
/// it is about another project.
pub fn written(says: Says, old: &str, value: Option<&str>, today: Day) -> Option<String> {
    let old = clean(old);
    let empty = old.is_empty() || is_blank(&old);
    let Says::This(role) = says else {
        return (!empty).then(String::new);
    };
    if role == Role::Date {
        let day = value.and_then(dates::read).unwrap_or(today);
        return Some(dates::write(day, &old));
    }
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return (!empty && role != Role::Company).then(|| format!("[{}]", role.name()));
    };
    Some(match role {
        Role::Version => number(value).into(),
        // Forms often have the name of the file there.
        Role::Code => match ending(&old).filter(|_| ending(value).is_none()) {
            Some(ending) => format!("{value}{ending}"),
            None => value.into(),
        },
        _ if role.is_name() && is_upper(&old) && !empty => value.to_uppercase(),
        _ => value.into(),
    })
}

/// ".docx" of the name of a file.
fn ending(name: &str) -> Option<&str> {
    let at = name.rfind('.')?;
    let known = [".docx", ".doc", ".docm", ".pdf", ".xlsx", ".xls"];
    known
        .contains(&&name[at..].to_lowercase()[..])
        .then(|| &name[at..])
}

/// "0.1" of "0.1 (draft)".
fn number(version: &str) -> &str {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)*").unwrap());
    NUMBER
        .find(version)
        .map_or(version, |number| number.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every value of a line and what it says. Nothing stands for what is written later.
    fn said(line: &str, label: Option<Role>) -> Vec<(Option<Role>, &str)> {
        let units = units(&[line], label).remove(0).into_iter();
        let found = units.filter_map(|unit| unit.found);
        found
            .map(|(says, value)| {
                let role = match says {
                    Says::This(role) => Some(role),
                    Says::Later => None,
                };
                (role, &line[value])
            })
            .collect()
    }

    #[test]
    fn labels_tell_what_a_line_says() {
        for (line, expected) in [
            ("Phiên bản: 2.1", vec![(Role::Version, "2.1")]),
            (
                "DỰ ÁN: HỆ THỐNG QUẢN LÝ NHÂN SỰ",
                vec![(Role::Project, "HỆ THỐNG QUẢN LÝ NHÂN SỰ")],
            ),
            (
                "Khách hàng: Công ty ABC – Chi nhánh Hà Nội",
                vec![(Role::Customer, "Công ty ABC – Chi nhánh Hà Nội")],
            ),
            (
                "Document Code: <xxx_SRS> – v<x.x>",
                vec![(Role::Code, "<xxx_SRS>"), (Role::Version, "<x.x>")],
            ),
            (
                "Mã tài liệu (Document code): AT-01",
                vec![(Role::Code, "AT-01")],
            ),
            (
                "ORIGINATOR:\t<Name>\t\t<Date>",
                vec![(Role::Author, "<Name>"), (Role::Date, "<Date>")],
            ),
            ("Người duyệt: ", vec![(Role::Approver, "")]),
            (
                "Hà Nội, tháng 08 năm 2025",
                vec![(Role::Date, "tháng 08 năm 2025")],
            ),
            ("HÀ NỘI, 09/2026", vec![(Role::Date, "09/2026")]),
            (
                "Thành phố Hồ Chí Minh, ngày 5 tháng 3 năm 2026",
                vec![(Role::Date, "ngày 5 tháng 3 năm 2026")],
            ),
            ("Mã hiệu dự án: YC-xxx", vec![(Role::ProjectCode, "YC-xxx")]),
            ("Theo biên bản họp, 12/10/2026", vec![]),
            (
                "[Tên công ty]\t\t[Tên tài liệu]",
                vec![
                    (Role::Company, "[Tên công ty]"),
                    (Role::Title, "[Tên tài liệu]"),
                ],
            ),
            ("BM Digital\tĐặc tả\tv0.9", vec![(Role::Version, "0.9")]),
            ("02ae-BM/PM/HDCV/ABC v2/1\tInternal use", vec![]),
            (
                "Ban hành theo quyết định số 12 ngày 01/02/2024 của giám đốc công ty",
                vec![],
            ),
        ] {
            let expected: Vec<_> = expected
                .into_iter()
                .map(|(role, value)| (Some(role), value))
                .collect();
            assert_eq!(said(line, None), expected, "{line}");
        }
        assert_eq!(said("", Some(Role::Code)), [(Some(Role::Code), "")]);
        // Who approves does so on another day.
        assert_eq!(
            said("APPROVAL:\tLý Văn Nam\t12/09/2025", None),
            [(Some(Role::Approver), "Lý Văn Nam"), (None, "12/09/2025")]
        );
    }

    #[test]
    fn a_label_reaches_the_lines_below_it() {
        let lines = ["", "Họ tên: Lý Văn Nam", "Trưởng phòng", "Ngày: 12/09/2025"];
        let units = units(&lines, Some(Role::Reviewer));
        let found = |line: usize| {
            let (says, value) = units[line].first()?.found.clone()?;
            Some((says, &lines[line][value]))
        };
        assert_eq!(found(1), Some((Says::This(Role::Reviewer), "Lý Văn Nam")));
        assert_eq!((found(0), found(2)), (None, None));
        assert_eq!(found(3), Some((Says::Later, "12/09/2025")));
    }

    #[test]
    fn names_between_dashes_are_apart() {
        let line = "Hệ thống Đặt lịch khám – Đặc tả yêu cầu phần mềm";
        let units = units(&[line], None).remove(0);
        let texts: Vec<String> = units.into_iter().map(|unit| unit.text).collect();
        assert_eq!(texts, ["Hệ thống Đặt lịch khám", "Đặc tả yêu cầu phần mềm"]);
    }

    #[test]
    fn values_are_written_like_those_of_the_sample() {
        let today = Day {
            year: 2026,
            month: 12,
            day: 25,
        };
        let new = |role, old, value| written(Says::This(role), old, value, today);
        assert_eq!(
            new(Role::Project, "HỆ THỐNG CŨ", Some("Đặt lịch")).unwrap(),
            "ĐẶT LỊCH"
        );
        assert_eq!(
            new(Role::Version, "1.2", Some("0.1 (nháp)")).unwrap(),
            "0.1"
        );
        assert_eq!(
            new(Role::Date, "tháng 08 năm 2025", None).unwrap(),
            "tháng 12 năm 2026"
        );
        assert_eq!(
            new(Role::Date, "1/8/2025", Some("5/2/2026")).unwrap(),
            "05/02/2026"
        );
        // Nothing of the old project stays.
        assert_eq!(
            new(Role::Customer, "Dệt may", None).unwrap(),
            "[Khách hàng]"
        );
        assert_eq!(new(Role::Approver, "<Name>", None), None);
        assert_eq!(new(Role::Approver, "", Some(" ")), None);
        assert_eq!(new(Role::Company, "Sao Mai", None), None);
        let code = |old, value| new(Role::Code, old, Some(value)).unwrap();
        assert_eq!(code("GP-YC-xxx.docx", "GP-01"), "GP-01.docx");
        assert_eq!(code("GP-YC-xxx.docx", "GP-01.docx"), "GP-01.docx");
        assert_eq!(code("GP-YC-xxx", "GP-01"), "GP-01");
        let later = |old| written(Says::Later, old, Some("x"), today);
        assert_eq!(later("12/09/2025").as_deref(), Some(""));
        assert_eq!(later("<Date>"), None);
    }
}
