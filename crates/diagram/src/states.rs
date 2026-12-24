//! State diagrams: which states something goes through, and what takes it from one to the next.

use std::{collections::BTreeMap, sync::LazyLock};

use regex::Regex;
use unicode_normalization::UnicodeNormalization as _;

use crate::{
    Picture, Result,
    flowchart::{ARROW, Arrow, Flowchart, Kind, Step, draw},
};

/// More do not fit on a page in a size that can be read.
const MOST_STATES: usize = 24;
const MOST_CHANGES: usize = 60;
/// More are hard to take in at once.
const MANY_STATES: usize = 12;
/// In letters.
const LONG_NAME: usize = 40;
const LONG_EVENT: usize = 45;

const FORMS: &str = "Mỗi dòng viết theo một trong các dạng: \"Bắt đầu -> Chờ duyệt\", \"Chờ duyệt -> Đã duyệt: Quản lý duyệt\", \"Chờ duyệt, Đã duyệt -> Đã hủy: Khách hủy\", \"Đã hủy -> Kết thúc\"";
const START: &str = "bắt đầu";
const END: &str = "kết thúc";
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

#[derive(Clone, Debug, PartialEq)]
pub struct States {
    /// In the order in which they are written.
    names: Vec<String>,
    /// The start and the end are the numbers behind the names.
    changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq)]
struct Change {
    from: usize,
    to: usize,
    /// Several may do the same.
    events: Vec<String>,
}

/// Both stand for places that are no states.
const FIRST: usize = usize::MAX - 1;
const LAST: usize = usize::MAX;

/// How names are compared.
pub fn same(name: &str) -> String {
    SPACES
        .replace_all(name.trim(), " ")
        .nfc()
        .collect::<String>()
        .to_lowercase()
}

impl States {
    pub fn parse(text: &str) -> Result<Self> {
        let mut states = Self {
            names: Vec::new(),
            changes: Vec::new(),
        };
        for (index, line) in text.nfc().collect::<String>().lines().enumerate() {
            let line = line.trim().trim_start_matches(['-', '*', '•']).trim();
            if !line.is_empty() {
                states
                    .read(line)
                    .map_err(|problem| format!("Dòng {}: {problem}", index + 1))?;
            }
        }
        if states.changes.is_empty() || states.names.is_empty() {
            return Err(format!("Sơ đồ chưa có trạng thái nào. {FORMS}."));
        }
        if states.names.len() > MOST_STATES || states.changes.len() > MOST_CHANGES {
            return Err(format!(
                "Sơ đồ có {} trạng thái và {} mũi tên, quá nhiều để đọc được trên một trang. Hãy tách mỗi đối tượng một sơ đồ, tối đa {MANY_STATES} trạng thái.",
                states.names.len(),
                states.changes.len()
            ));
        }
        Ok(states)
    }

    fn read(&mut self, line: &str) -> Result<()> {
        if line.contains("[[") {
            return Err(
                "không ghi nguồn trong sơ đồ. Hãy ghi nguồn ở bảng chuyển trạng thái bên dưới."
                    .into(),
            );
        }
        if !ARROW.is_match(line) {
            return Err(format!("không hiểu được \"{line}\". {FORMS}."));
        }
        let (path, event) = line.split_once(':').unwrap_or((line, ""));
        let event = event.trim();
        if ARROW.is_match(event) || !ARROW.is_match(path) {
            return Err(
                "chữ trên mũi tên ghi ở cuối dòng, ví dụ \"Chờ duyệt -> Đã duyệt: Quản lý duyệt\"."
                    .into(),
            );
        }
        let mut stops = Vec::new();
        for stop in ARROW.split(path) {
            let mut places = Vec::new();
            for name in stop.split([',', ';']).map(str::trim) {
                if name.is_empty() {
                    return Err("thiếu một đầu của mũi tên.".into());
                }
                places.push(self.place(name));
            }
            stops.push(places);
        }
        if stops.len() > 2 && !event.is_empty() {
            return Err(
                "mũi tên có chữ thì ghi riêng một dòng, ví dụ \"Chờ duyệt -> Đã duyệt: Quản lý duyệt\"."
                    .into(),
            );
        }
        for pair in stops.windows(2) {
            for from in &pair[0] {
                for to in &pair[1] {
                    self.change(*from, *to, event)?;
                }
            }
        }
        Ok(())
    }

    fn place(&mut self, name: &str) -> usize {
        let key = same(name);
        match &key[..] {
            START => FIRST,
            END => LAST,
            _ => {
                let known = self.names.iter().position(|known| same(known) == key);
                known.unwrap_or_else(|| {
                    self.names.push(name.into());
                    self.names.len() - 1
                })
            }
        }
    }

    fn change(&mut self, from: usize, to: usize, event: &str) -> Result<()> {
        if from == LAST {
            return Err("sau \"Kết thúc\" không còn trạng thái nào.".into());
        }
        if to == FIRST {
            return Err("không có gì đi trước \"Bắt đầu\".".into());
        }
        if (from, to) == (FIRST, LAST) {
            return Err("giữa \"Bắt đầu\" và \"Kết thúc\" phải có trạng thái.".into());
        }
        if from == to && event.is_empty() {
            return Err(
                "việc không làm đổi trạng thái thì phải ghi tên, ví dụ \"Đang mượn -> Đang mượn: Gia hạn\"."
                    .into(),
            );
        }
        let known = self
            .changes
            .iter()
            .position(|change| (change.from, change.to) == (from, to));
        let index = known.unwrap_or_else(|| {
            self.changes.push(Change {
                from,
                to,
                events: Vec::new(),
            });
            self.changes.len() - 1
        });
        let events = &mut self.changes[index].events;
        if !event.is_empty() && !events.iter().any(|known| same(known) == same(event)) {
            events.push(event.into());
        }
        Ok(())
    }

    fn name(&self, place: usize) -> &str {
        match place {
            FIRST => "Bắt đầu",
            LAST => "Kết thúc",
            _ => &self.names[place],
        }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// From where to where, without the start and the end.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        let inside = |change: &&Change| change.from != FIRST && change.to != LAST;
        let changes = self.changes.iter().filter(inside);
        changes.map(|change| (self.name(change.from), self.name(change.to)))
    }

    /// What can be drawn but is most likely a mistake.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !self.changes.iter().any(|change| change.from == FIRST) {
            problems
                .push("Sơ đồ trạng thái chưa có \"Bắt đầu -> …\" chỉ trạng thái đầu tiên".into());
        } else {
            let mut reached = vec![FIRST];
            let mut next = 0;
            while let Some(from) = reached.get(next).copied() {
                next += 1;
                for change in self.changes.iter().filter(|change| change.from == from) {
                    if !reached.contains(&change.to) {
                        reached.push(change.to);
                    }
                }
            }
            for (index, name) in self.names.iter().enumerate() {
                if !reached.contains(&index) {
                    problems.push(format!(
                        "Không có cách nào đi từ \"Bắt đầu\" tới trạng thái \"{name}\""
                    ));
                }
            }
        }
        for (index, name) in self.names.iter().enumerate() {
            let own = self.changes.iter().filter(|change| change.from == index);
            let own: Vec<_> = own.collect();
            if own.iter().all(|change| change.to == index) {
                problems.push(format!(
                    "Trạng thái \"{name}\" không có lối ra. Nếu là trạng thái cuối thì thêm \"{name} -> Kết thúc\""
                ));
            }
            let mut events: BTreeMap<String, usize> = BTreeMap::new();
            for event in own.iter().flat_map(|change| &change.events) {
                *events.entry(same(event)).or_default() += 1;
            }
            for (event, _) in events.iter().filter(|(_, count)| **count > 1) {
                problems.push(format!(
                    "Từ \"{name}\", \"{event}\" dẫn tới nhiều trạng thái. Ghi thêm điều kiện để phân biệt, ví dụ \"{event} [quá hạn]\""
                ));
            }
            if name.chars().count() > LONG_NAME {
                problems.push(format!(
                    "Tên trạng thái \"{name}\" dài quá {LONG_NAME} chữ cái"
                ));
            }
        }
        for change in &self.changes {
            let arrow = format!("\"{} -> {}\"", self.name(change.from), self.name(change.to));
            if change.events.is_empty() && change.from != FIRST && change.to != LAST {
                problems.push(format!("{arrow} chưa ghi việc gì làm đổi trạng thái"));
            }
            for event in &change.events {
                if event.chars().count() > LONG_EVENT {
                    problems.push(format!(
                        "Chữ trên {arrow} dài quá {LONG_EVENT} chữ cái. Chi tiết để ở bảng chuyển trạng thái"
                    ));
                }
            }
        }
        if self.names.len() > MANY_STATES {
            problems.push(format!(
                "Sơ đồ có {} trạng thái, khó đọc. Nên tách mỗi đối tượng một sơ đồ, tối đa {MANY_STATES} trạng thái",
                self.names.len()
            ));
        }
        problems
    }

    /// The diagram in words, for people who cannot see it.
    pub fn describe(&self) -> String {
        let mut text = String::from("Sơ đồ trạng thái");
        for change in &self.changes {
            text.push_str(&format!(
                ". {} → {}",
                self.name(change.from),
                self.name(change.to)
            ));
            if !change.events.is_empty() {
                text.push_str(&format!(" khi {}", change.events.join("; ")));
            }
        }
        text
    }

    pub fn draw(&self) -> Picture {
        draw(&self.chart())
    }

    /// States are placed in the same way as the steps of a process.
    pub(crate) fn chart(&self) -> Flowchart {
        let step = |text: &str, kind, inside| Step {
            id: String::new(),
            text: text.into(),
            inside,
            lane: 0,
            kind,
        };
        let mut steps = Vec::new();
        for (index, name) in self.names.iter().enumerate() {
            // What does not change the state is written into it.
            let own = self
                .changes
                .iter()
                .find(|change| (change.from, change.to) == (index, index));
            let inside = own.map(|change| change.events.clone()).unwrap_or_default();
            steps.push(step(name, Kind::State, inside));
        }
        let mut places = BTreeMap::new();
        for (place, kind) in [(FIRST, Kind::First), (LAST, Kind::Last)] {
            let used = |change: &Change| change.from == place || change.to == place;
            if self.changes.iter().any(used) {
                places.insert(place, steps.len());
                steps.push(step("", kind, Vec::new()));
            }
        }
        let place = |place: usize| places.get(&place).copied().unwrap_or(place);
        let moving = self
            .changes
            .iter()
            .filter(|change| change.from != change.to);
        let arrows = moving.map(|change| Arrow {
            from: place(change.from),
            to: place(change.to),
            label: change.events.join("; "),
        });
        Flowchart {
            lanes: Vec::new(),
            steps,
            arrows: arrows.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOAN: &str = "Bắt đầu -> Đã đặt trước: Bạn đọc đặt\nĐã đặt trước → Đang mượn: Nhận sách\n- Đang mượn -> đang  mượn: Gia hạn\nĐang mượn --> Quá hạn: Hết hạn\nĐang mượn, Quá hạn -> Đã trả: Trả sách\nĐã đặt trước -> Đã hủy: Quá 2 ngày\nĐã đặt trước -> Đã hủy: Bạn đọc hủy\nĐã trả, Đã hủy -> Kết thúc\n";

    #[test]
    fn states_are_known_by_their_names() {
        let states = States::parse(LOAN).unwrap();
        assert_eq!(
            states.names(),
            ["Đã đặt trước", "Đang mượn", "Quá hạn", "Đã trả", "Đã hủy"]
        );
        assert_eq!(states.problems(), [""; 0]);
        let words = states.describe();
        for expected in [
            "Đã đặt trước → Đã hủy khi Quá 2 ngày; Bạn đọc hủy.",
            "Đang mượn → Đang mượn khi Gia hạn.",
            "Quá hạn → Đã trả khi Trả sách.",
        ] {
            assert!(words.contains(expected), "{expected}: {words}");
        }
        let chart = states.chart();
        assert_eq!(chart.steps[1].inside, ["Gia hạn"]);
        assert_eq!((chart.steps.len(), chart.arrows.len()), (7, 8));
        assert_eq!(states.draw(), states.draw());
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có trạng thái nào"),
            ("Chờ duyệt", "Dòng 1: không hiểu được"),
            ("A -> B: x [[a.txt:1]]", "không ghi nguồn"),
            ("A: x -> B", "ghi ở cuối dòng"),
            ("A -> B -> C: x", "ghi riêng một dòng"),
            ("A ->", "thiếu một đầu"),
            ("A -> A", "phải ghi tên"),
            ("Kết thúc -> A", "không còn trạng thái"),
            ("A -> Bắt đầu", "không có gì đi trước"),
            ("Bắt đầu -> Kết thúc", "phải có trạng thái"),
        ] {
            let problem = States::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let many: String = (0..25)
            .map(|n| format!("A{n} -> A{}: x\n", n + 1))
            .collect();
        assert!(States::parse(&many).unwrap_err().contains("Hãy tách"));
    }

    #[test]
    fn gaps_in_a_life_are_found() {
        let text =
            "Bắt đầu -> A\nA -> B: Duyệt\nA -> C: duyệt\nB -> A\nD -> A: Mở lại\nC -> C: Sửa";
        let problems = States::parse(text).unwrap().problems();
        for expected in [
            "tới trạng thái \"D\"",
            "\"C\" không có lối ra",
            "Từ \"A\", \"duyệt\" dẫn tới nhiều",
            "\"B -> A\" chưa ghi",
        ] {
            let found = problems.iter().any(|problem| problem.contains(expected));
            assert!(found, "{expected}: {problems:?}");
        }
        assert_eq!(problems.len(), 4, "{problems:?}");
        let text = "A -> Kết thúc";
        assert!(States::parse(text).unwrap().problems()[0].contains("chưa có \"Bắt đầu"));
    }
}
