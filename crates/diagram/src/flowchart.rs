//! Flowcharts of business processes: what they hold, and how they are written down.

mod layout;
mod route;

pub(crate) use layout::draw;

use std::{collections::BTreeSet, sync::LazyLock};

use regex::Regex;
use unicode_normalization::UnicodeNormalization as _;

use crate::{Picture, Result};

/// More do not fit on a page in a size that can be read.
const MOST_STEPS: usize = 32;
const MOST_LANES: usize = 6;
/// More are hard to take in at once.
const MANY_STEPS: usize = 18;
/// In letters. The details belong into the text around the chart.
const LONG_TEXT: usize = 90;

const FORMS: &str = "Mỗi dòng viết theo một trong các dạng: \"[Tên làn]\", \"B1: Việc cần làm\", \"B2: Câu hỏi?\", \"Bắt đầu -> B1 -> B2\", \"B2 -> B3: Có\", \"B3 -> Kết thúc\"";

/// `B1`, `2.1`, `QT01-B3`. A word without a digit is no id.
const ID: &str = r"[\p{L}\d]*\d[\p{L}\d]*(?:[-_.][\p{L}\d]+)*";
const START: &str = "Bắt đầu";
const END: &str = "Kết thúc";
static LANE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[([^\[\]]+)\]$").unwrap());
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:(?i:bước)\s+)?({ID}|(?i:bắt đầu|kết thúc)(?:\s*\d+)?)\s*:\s*(.+)$"
    ))
    .unwrap()
});
static PLACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:(?i:bước)\s+)?({ID}|(?i:bắt đầu|kết thúc)(?:\s*\d+)?)$"
    ))
    .unwrap()
});
pub(crate) static ARROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*(?:-+>|→|⟶)\s*").unwrap());

#[derive(Clone, Debug, PartialEq)]
pub struct Flowchart {
    /// Who does the steps. Empty when the chart does not say.
    pub lanes: Vec<String>,
    pub steps: Vec<Step>,
    pub(crate) arrows: Vec<Arrow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Empty for the start and the end.
    pub id: String,
    pub text: String,
    /// What happens in a state without changing it.
    pub(crate) inside: Vec<String>,
    /// 0 when there are no lanes.
    pub(crate) lane: usize,
    pub(crate) kind: Kind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Start,
    Step,
    Decision,
    End,
    /// These three are for state diagrams.
    State,
    First,
    Last,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Arrow {
    pub from: usize,
    pub to: usize,
    pub label: String,
}

/// A line of the text, before all steps are known.
struct Draft {
    line: usize,
    from: String,
    to: String,
    label: String,
}

fn kind(key: &str) -> Kind {
    let key = key.to_lowercase();
    if key.starts_with("bắt đầu") {
        Kind::Start
    } else if key.starts_with("kết thúc") {
        Kind::End
    } else {
        Kind::Step
    }
}

/// The same place may be written as `Bước B1` and `B1`, or as `Kết thúc` and `KẾT THÚC`.
fn place(text: &str) -> Option<String> {
    let found = PLACE.captures(text.trim())?;
    Some(key(&found[1]))
}

fn key(id: &str) -> String {
    match kind(id) {
        Kind::Start => id.to_lowercase().replacen("bắt đầu", START, 1),
        Kind::End => id.to_lowercase().replacen("kết thúc", END, 1),
        _ => id.into(),
    }
}

impl Flowchart {
    pub fn parse(text: &str) -> Result<Self> {
        let mut lanes: Vec<String> = Vec::new();
        let mut lane = None;
        // The place, what is done there, and the lane.
        let mut steps: Vec<(String, String, Option<usize>)> = Vec::new();
        let mut arrows: Vec<Draft> = Vec::new();
        for (index, line) in text.nfc().collect::<String>().lines().enumerate() {
            let line = line.trim().trim_start_matches(['-', '*', '•']).trim();
            let number = index + 1;
            let wrong = |problem: String| Err(format!("Dòng {number}: {problem}"));
            if line.is_empty() {
                continue;
            }
            if line.contains("[[") {
                return wrong(
                    "không ghi nguồn trong flowchart. Hãy ghi nguồn ở bảng các bước bên dưới."
                        .into(),
                );
            }
            if let Some(found) = LANE.captures(line) {
                let name = found[1].trim();
                let same = |lane: &String| lane.to_lowercase() == name.to_lowercase();
                lane = Some(lanes.iter().position(same).unwrap_or_else(|| {
                    lanes.push(name.into());
                    lanes.len() - 1
                }));
            } else if let Some(found) = NAMED.captures(line) {
                let (id, text) = (key(&found[1]), found[2].trim());
                let last = ARROW.split(text).last().unwrap_or_default();
                if ARROW.is_match(text) && place(last.split(':').next().unwrap_or(last)).is_some() {
                    return wrong(format!(
                        "chữ trên mũi tên ghi ở cuối dòng, ví dụ \"{id} -> B3: Có\"."
                    ));
                }
                match steps.iter().find(|(known, ..)| *known == id) {
                    Some((_, known, _)) if known != text => {
                        return wrong(format!("{id} đã có nội dung khác là \"{known}\"."));
                    }
                    Some(_) => {}
                    None => steps.push((id, text.into(), lane)),
                }
            } else if ARROW.is_match(line) {
                match drafts(number, line) {
                    Ok(found) => arrows.extend(found),
                    Err(problem) => return wrong(problem),
                }
            } else {
                return wrong(format!("không hiểu được \"{line}\". {FORMS}."));
            }
        }
        if steps.iter().all(|(id, ..)| kind(id) != Kind::Step) {
            return Err(format!("Flowchart chưa có bước nào. {FORMS}."));
        }
        if arrows.is_empty() {
            return Err(format!("Flowchart chưa có mũi tên nào. {FORMS}."));
        }
        let mut missing: Vec<&str> = Vec::new();
        for id in arrows.iter().flat_map(|arrow| [&arrow.from, &arrow.to]) {
            let known = steps.iter().any(|(known, ..)| known == id);
            if !known && kind(id) == Kind::Step && !missing.contains(&&id[..]) {
                missing.push(id);
            }
        }
        if !missing.is_empty() {
            return Err(format!(
                "Chưa có nội dung của {}. Thêm mỗi bước một dòng, ví dụ \"{}: Việc cần làm\".",
                missing.join(", "),
                missing[0]
            ));
        }
        if !lanes.is_empty()
            && let Some((id, ..)) = steps.iter().find(|(.., lane)| lane.is_none())
        {
            return Err(format!(
                "{id} chưa thuộc làn nào. Đã dùng làn thì mọi bước phải nằm dưới một dòng \"[Tên làn]\"."
            ));
        }
        if steps.len() > MOST_STEPS || lanes.len() > MOST_LANES {
            return Err(format!(
                "Flowchart có {} bước và {} làn, quá nhiều để đọc được trên một trang. Hãy tách thành nhiều flowchart theo giai đoạn, mỗi flowchart tối đa {MANY_STEPS} bước và {MOST_LANES} làn.",
                steps.len(),
                lanes.len()
            ));
        }
        build(lanes, steps, arrows)
    }

    /// What can be drawn but is most likely a mistake.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (kind, name) in [(Kind::Start, START), (Kind::End, END)] {
            if !self.steps.iter().any(|step| step.kind == kind) {
                problems.push(format!("Flowchart chưa có \"{name}\""));
            }
        }
        for (index, step) in self.steps.iter().enumerate() {
            let next: Vec<_> = self.arrows.iter().filter(|one| one.from == index).collect();
            if step.kind != Kind::Start && !self.arrows.iter().any(|arrow| arrow.to == index) {
                problems.push(format!("Không có mũi tên nào đi tới {}", step.name()));
            }
            if step.kind != Kind::End && next.is_empty() {
                problems.push(format!(
                    "{} không có bước tiếp theo. Mọi nhánh phải đi tới \"{END}\"",
                    step.name()
                ));
            }
            if step.kind == Kind::Decision && next.len() == 1 {
                problems.push(format!("{} là câu hỏi nhưng chỉ có một nhánh", step.name()));
            }
            if step.kind == Kind::Decision && next.iter().any(|arrow| arrow.label.is_empty()) {
                problems.push(format!(
                    "{} có nhánh chưa ghi điều kiện, ví dụ \"{} -> …: Có\"",
                    step.name(),
                    step.name()
                ));
            }
            let length = step.text.chars().count();
            if length > LONG_TEXT {
                problems.push(format!(
                    "{} dài {length} chữ cái. Trong flowchart chỉ ghi ngắn gọn việc cần làm, chi tiết để ở bảng các bước",
                    step.name()
                ));
            }
        }
        for (index, lane) in self.lanes.iter().enumerate() {
            if !self.steps.iter().any(|step| step.lane == index) {
                problems.push(format!("Làn \"{lane}\" chưa có bước nào"));
            }
        }
        let count = self.ids().count();
        if count > MANY_STEPS {
            problems.push(format!(
                "Flowchart có {count} bước, khó đọc. Nên tách theo giai đoạn, mỗi flowchart tối đa {MANY_STEPS} bước"
            ));
        }
        problems
    }

    /// Of the steps, without the start and the end.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        let ids = self.steps.iter().map(|step| &step.id[..]);
        ids.filter(|id| !id.is_empty())
    }

    /// The chart in words, for people who cannot see it.
    pub fn describe(&self) -> String {
        let mut text = String::from("Flowchart");
        for (index, step) in self.steps.iter().enumerate() {
            let mut next = Vec::new();
            for arrow in self.arrows.iter().filter(|arrow| arrow.from == index) {
                let to = self.steps[arrow.to].name();
                next.push(match &arrow.label[..] {
                    "" => to.to_string(),
                    label => format!("{label} thì {to}"),
                });
            }
            if step.kind == Kind::End {
                continue;
            }
            text.push_str(". ");
            if let Some(lane) = self.lanes.get(step.lane) {
                text.push_str(&format!("{lane}: "));
            }
            if !step.id.is_empty() {
                text.push_str(&format!("{} ", step.id));
            }
            text.push_str(step.text.trim_end_matches('.'));
            if !next.is_empty() {
                text.push_str(&format!(" → {}", next.join(", ")));
            }
        }
        text
    }

    pub fn draw(&self) -> Picture {
        layout::draw(self)
    }
}

impl Step {
    fn name(&self) -> &str {
        if self.id.is_empty() {
            &self.text
        } else {
            &self.id
        }
    }
}

/// `B1, B2 -> B3 -> B4: Có`. The label belongs to the last arrow, so only a single one may have it.
fn drafts(line: usize, text: &str) -> Result<Vec<Draft>> {
    let (text, label) = match text.split_once(':') {
        Some((text, label)) => (text, label.trim()),
        None => (text, ""),
    };
    let mut stops = Vec::new();
    for stop in ARROW.split(text) {
        let mut places = Vec::new();
        for part in stop.split([',', ';']).map(str::trim) {
            match place(part) {
                Some(place) => places.push(place),
                None if part.is_empty() => return Err("thiếu một đầu của mũi tên.".into()),
                None => {
                    return Err(format!(
                        "\"{part}\" không phải mã bước. Hai đầu mũi tên chỉ ghi mã, ví dụ B1 -> B2, còn nội dung ghi ở dòng riêng \"B1: Việc cần làm\"."
                    ));
                }
            }
        }
        stops.push(places);
    }
    if stops.len() > 2 && !label.is_empty() {
        return Err("mũi tên có chữ thì ghi riêng một dòng, ví dụ \"B2 -> B3: Có\".".into());
    }
    let mut found = Vec::new();
    for pair in stops.windows(2) {
        for from in &pair[0] {
            for to in &pair[1] {
                if from == to {
                    return Err(format!("{from} không thể đi tới chính nó."));
                }
                if kind(from) == Kind::End {
                    return Err(format!("sau \"{from}\" không còn bước nào."));
                }
                if kind(to) == Kind::Start {
                    return Err(format!(
                        "không có gì đi trước \"{to}\". Quay lại thì trỏ tới bước đầu tiên."
                    ));
                }
                found.push(Draft {
                    line,
                    from: from.clone(),
                    to: to.clone(),
                    label: label.into(),
                });
            }
        }
    }
    Ok(found)
}

fn build(
    lanes: Vec<String>,
    named: Vec<(String, String, Option<usize>)>,
    drafts: Vec<Draft>,
) -> Result<Flowchart> {
    let mut keys: Vec<String> = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    for (key, text, lane) in named {
        let kind = kind(&key);
        steps.push(Step {
            id: if kind == Kind::Step {
                key.clone()
            } else {
                String::new()
            },
            text,
            inside: Vec::new(),
            lane: lane.unwrap_or(0),
            kind,
        });
        keys.push(key);
    }
    // A start or an end without a line of its own stands next to its step, and there is one in every lane.
    let mut find = |key: &str, neighbour: &str| {
        let known = |keys: &[String], key: &str| keys.iter().position(|one| one == key);
        if let Some(index) = known(&keys, key) {
            return index;
        }
        let lane = known(&keys, neighbour).map_or(0, |index| steps[index].lane);
        let own = format!("{key} {lane}");
        known(&keys, &own).unwrap_or_else(|| {
            keys.push(own);
            steps.push(Step {
                id: String::new(),
                text: if kind(key) == Kind::Start { START } else { END }.into(),
                inside: Vec::new(),
                lane,
                kind: kind(key),
            });
            steps.len() - 1
        })
    };
    let mut arrows: Vec<Arrow> = Vec::new();
    for draft in drafts {
        let (from, to) = (find(&draft.from, &draft.to), find(&draft.to, &draft.from));
        match arrows
            .iter()
            .find(|arrow| (arrow.from, arrow.to) == (from, to))
        {
            Some(known) if known.label != draft.label => {
                return Err(format!(
                    "Dòng {}: đã có mũi tên khác từ {} tới {}. Hãy gộp điều kiện của hai mũi tên.",
                    draft.line, draft.from, draft.to
                ));
            }
            Some(_) => {}
            None => arrows.push(Arrow {
                from,
                to,
                label: draft.label,
            }),
        }
    }
    let labelled: BTreeSet<usize> = (0..steps.len())
        .filter(|index| {
            let own = arrows.iter().filter(|arrow| arrow.from == *index);
            own.filter(|arrow| !arrow.label.is_empty()).count() > 1
        })
        .collect();
    for (index, step) in steps.iter_mut().enumerate() {
        if step.kind == Kind::Step && (step.text.ends_with('?') || labelled.contains(&index)) {
            step.kind = Kind::Decision;
        }
    }
    Ok(Flowchart {
        lanes,
        steps,
        arrows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOKING: &str = "[Nhân viên]\nB1: Chọn phòng và giờ\n[Hệ thống]\nBước B2: Phòng còn trống?\n- B3: Lưu lịch\nBắt đầu -> B1 -> B2\nB2 → B3: Có\nB2 --> B1: Không\nB3 -> KẾT THÚC\n";

    #[test]
    fn every_kind_of_line_is_understood() {
        let chart = Flowchart::parse(BOOKING).unwrap();
        assert_eq!(chart.lanes, ["Nhân viên", "Hệ thống"]);
        let steps: Vec<_> = chart
            .steps
            .iter()
            .map(|step| (&step.id[..], &step.text[..], step.lane, step.kind))
            .collect();
        assert_eq!(
            steps,
            [
                ("B1", "Chọn phòng và giờ", 0, Kind::Step),
                ("B2", "Phòng còn trống?", 1, Kind::Decision),
                ("B3", "Lưu lịch", 1, Kind::Step),
                ("", "Bắt đầu", 0, Kind::Start),
                ("", "Kết thúc", 1, Kind::End),
            ]
        );
        let arrows: Vec<_> = chart
            .arrows
            .iter()
            .map(|arrow| (arrow.from, arrow.to, &arrow.label[..]))
            .collect();
        assert_eq!(
            arrows,
            [
                (3, 0, ""),
                (0, 1, ""),
                (1, 2, "Có"),
                (1, 0, "Không"),
                (2, 4, "")
            ]
        );
        assert!(chart.problems().is_empty(), "{:?}", chart.problems());
        assert_eq!(chart.ids().collect::<Vec<_>>(), ["B1", "B2", "B3"]);
        let words = chart.describe();
        assert!(
            words.contains("Hệ thống: B2 Phòng còn trống? → Có thì B3, Không thì B1. "),
            "{words}"
        );
    }

    #[test]
    fn ends_have_names_and_steps_split_and_join() {
        let text = "1: A\n2: B\n3: C\nBắt đầu: Có yêu cầu\nKết thúc 1: Đã xong\nBắt đầu -> 1, 2 -> 3\n3 -> Kết thúc 1: Tốt\n3 -> Kết thúc 2: Hỏng";
        let chart = Flowchart::parse(text).unwrap();
        assert!(chart.lanes.is_empty() && chart.arrows.len() == 6);
        let texts: Vec<_> = chart.steps.iter().map(|step| &step.text[..]).collect();
        assert_eq!(texts, ["A", "B", "C", "Có yêu cầu", "Đã xong", "Kết thúc"]);
        // Labels on its arrows make a decision of it.
        assert_eq!(chart.steps[2].kind, Kind::Decision);
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có bước nào"),
            ("B1: A", "chưa có mũi tên nào"),
            ("B1: A\nB1 -> B2, B3", "Chưa có nội dung của B2, B3"),
            ("B1: A\nB1: B", "Dòng 2: B1 đã có nội dung khác là \"A\""),
            ("B1: A\nB1 -> Lưu lịch", "\"Lưu lịch\" không phải mã bước"),
            ("B1: A?\nB1: Có -> B2", "\"B1 -> B3: Có\""),
            ("B1 -> B2 -> B3: Có", "ghi riêng một dòng"),
            ("B1 -> B1", "không thể đi tới chính nó"),
            ("Kết thúc -> B1", "không còn bước nào"),
            ("B1 -> Bắt đầu", "không có gì đi trước"),
            ("B1 ->", "thiếu một đầu"),
            ("graph TD", "không hiểu được \"graph TD\""),
            ("B1: A [[a.txt:1]]", "không ghi nguồn"),
            ("B1: A\n[X]\nB2: B\nB1 -> B2", "B1 chưa thuộc làn nào"),
            (
                "1: A\n2: B\n1 -> 2: Có\n1 -> 2: Không",
                "Dòng 4: đã có mũi tên khác",
            ),
        ] {
            let problem = Flowchart::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let many: String = (1..=33).map(|n| format!("B{n}: Tên\n")).collect();
        let many = Flowchart::parse(&format!("{many}B1 -> B2")).unwrap_err();
        assert!(many.contains("Hãy tách"), "{many}");
    }

    #[test]
    fn gaps_in_a_process_are_found() {
        let text = "[A]\nB1: Xem\nB2: Đúng?\nB3: Lạc\n[B]\nB1 -> B2\nB2 -> Kết thúc";
        let problems = Flowchart::parse(text).unwrap().problems();
        for expected in [
            "chưa có \"Bắt đầu\"",
            "Không có mũi tên nào đi tới B1",
            "B2 là câu hỏi nhưng chỉ có một nhánh",
            "B2 có nhánh chưa ghi điều kiện",
            "Không có mũi tên nào đi tới B3",
            "B3 không có bước tiếp theo",
            "Làn \"B\" chưa có bước nào",
        ] {
            let found = problems.iter().any(|problem| problem.contains(expected));
            assert!(found, "{expected}: {problems:?}");
        }
        assert_eq!(problems.len(), 7, "{problems:?}");
    }

    #[test]
    fn a_picture_is_drawn_the_same_every_time() {
        let chart = Flowchart::parse(BOOKING).unwrap();
        let picture = chart.draw();
        assert_eq!(picture, chart.draw());
        assert!(picture.png(2.0).unwrap().starts_with(b"\x89PNG"));
        assert!(picture.width <= 740.0, "{picture:?}");
    }
}
