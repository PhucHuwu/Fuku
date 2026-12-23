//! Use case diagrams: what they hold, and how they are written down.

mod layout;

use std::{collections::BTreeSet, sync::LazyLock};

use regex::Regex;
use unicode_normalization::UnicodeNormalization as _;

use crate::{Picture, Result};

/// More do not fit on a page in a size that can be read.
const MOST_CASES: usize = 30;
const MOST_ACTORS: usize = 10;
/// More are hard to take in at once.
const MANY_CASES: usize = 15;

const FORMS: &str = "Mỗi dòng viết theo một trong các dạng: \"Hệ thống: tên\", \"Tác nhân -> UC01, UC02\", \"UC03 -> Hệ thống ngoài\", \"Tác nhân A kế thừa Tác nhân B\", \"UC01: Tên use case\", \"UC02 include UC01\", \"UC03 extend UC02\"";

static ID: &str = r"[A-Z]{2,}[A-Z0-9]*(?:[-_.][A-Z0-9]+)*?[-_.]?\d+(?:\.\d+)*";
static NAMED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^({ID})\s*:\s*(.+)$")).unwrap());
static RELATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^({ID})\s+(?:<<|«)?(?i:(include|extend)s?)(?:>>|»)?\s+(.+)$"
    ))
    .unwrap()
});
static INHERITS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)\s+(?i:kế thừa)\s+(.+)$").unwrap());
static ONLY_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("^{ID}$")).unwrap());

#[derive(Clone, Debug, PartialEq)]
pub struct UseCases {
    /// Title of the frame around the use cases.
    pub system: String,
    pub actors: Vec<Actor>,
    pub cases: Vec<Case>,
    /// Actor and use case.
    links: Vec<(usize, usize)>,
    /// Both ends are use cases. The arrow goes from the first to the last.
    relations: Vec<(usize, Relation, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub name: String,
    parent: Option<usize>,
    /// Takes part when the system asks it to, and stands on the right.
    secondary: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Relation {
    Include,
    Extend,
}

impl Relation {
    fn label(self) -> &'static str {
        match self {
            Self::Include => "«include»",
            Self::Extend => "«extend»",
        }
    }
}

impl UseCases {
    pub fn parse(text: &str) -> Result<Self> {
        let mut found = Self {
            system: String::new(),
            actors: Vec::new(),
            cases: Vec::new(),
            links: Vec::new(),
            relations: Vec::new(),
        };
        for (index, line) in text.nfc().collect::<String>().lines().enumerate() {
            let line = line.trim().trim_start_matches(['-', '*', '•']).trim();
            if !line.is_empty() {
                found
                    .line(line)
                    .map_err(|problem| format!("Dòng {}: {problem}", index + 1))?;
            }
        }
        if found.cases.is_empty() {
            return Err(format!("Sơ đồ chưa có use case nào. {FORMS}."));
        }
        let nameless = found.cases.iter().filter(|case| case.name.is_empty());
        let nameless: Vec<_> = nameless.map(|case| &case.id[..]).collect();
        if !nameless.is_empty() {
            return Err(format!(
                "Chưa có tên của {}. Thêm mỗi use case một dòng, ví dụ \"{}: Tên use case\".",
                nameless.join(", "),
                nameless[0]
            ));
        }
        if found.cases.len() > MOST_CASES || found.actors.len() > MOST_ACTORS {
            return Err(format!(
                "Sơ đồ có {} use case và {} tác nhân, quá nhiều để đọc được trên một trang. Hãy tách thành nhiều sơ đồ theo nhóm chức năng, mỗi sơ đồ tối đa {MANY_CASES} use case.",
                found.cases.len(),
                found.actors.len()
            ));
        }
        found.check_parents()?;
        found.sort();
        Ok(found)
    }

    /// Puts the use cases in the order of their ids, as links may name them in any order.
    fn sort(&mut self) {
        let key = |case: &Case| {
            let start = case
                .id
                .trim_end_matches(|char: char| char.is_ascii_digit() || char == '.');
            let numbers = case.id[start.len()..].split('.');
            let numbers: Vec<u64> = numbers.filter_map(|part| part.parse().ok()).collect();
            (start.to_string(), numbers)
        };
        let mut order: Vec<usize> = (0..self.cases.len()).collect();
        order.sort_by_key(|case| key(&self.cases[*case]));
        let mut places = vec![0; order.len()];
        for (place, case) in order.iter().enumerate() {
            places[*case] = place;
        }
        self.cases = order.iter().map(|case| self.cases[*case].clone()).collect();
        for (_, case) in &mut self.links {
            *case = places[*case];
        }
        for (from, _, to) in &mut self.relations {
            (*from, *to) = (places[*from], places[*to]);
        }
    }

    fn line(&mut self, line: &str) -> Result<()> {
        if let Some((head, name)) = line.split_once(':')
            && matches!(&head.trim().to_lowercase()[..], "hệ thống" | "system")
        {
            self.system = name.trim().into();
        } else if let Some((from, to)) = line.split_once("->").or_else(|| line.split_once('→')) {
            self.link(from.trim_end_matches('-'), to)?;
        } else if let Some(found) = RELATED.captures(line) {
            let relation = if found[2].eq_ignore_ascii_case("include") {
                Relation::Include
            } else {
                Relation::Extend
            };
            let from = self.case(&found[1]);
            for id in ids(&found[3])? {
                let to = self.case(id);
                if from == to {
                    return Err(format!("{id} không thể {} chính nó.", &found[2]));
                }
                let known = |(a, _, b): &(usize, Relation, usize)| {
                    (*a, *b) == (from, to) || (*a, *b) == (to, from)
                };
                if !self.relations.iter().any(known) {
                    self.relations.push((from, relation, to));
                }
            }
        } else if let Some(found) = NAMED.captures(line) {
            let case = self.case(&found[1]);
            let name = &mut self.cases[case].name;
            if !name.is_empty() && *name != found[2] {
                return Err(format!("{} đã có tên khác là \"{name}\".", &found[1]));
            }
            *name = found[2].into();
        } else if let Some(found) = INHERITS.captures(line) {
            let (child, parent) = (self.actor(&found[1]), self.actor(&found[2]));
            self.actors[child].parent = Some(parent);
        } else {
            return Err(format!("không hiểu được \"{line}\". {FORMS}."));
        }
        Ok(())
    }

    fn link(&mut self, from: &str, to: &str) -> Result<()> {
        let from: Vec<_> = parts(from).collect();
        let to: Vec<_> = parts(to).collect();
        if from.is_empty() || to.is_empty() {
            return Err("thiếu một đầu của mũi tên.".into());
        }
        // The system calls an actor when the use case comes first.
        let called = from.iter().all(|part| ONLY_ID.is_match(part));
        let (actors, cases) = if called { (to, from) } else { (from, to) };
        if let Some(id) = actors.iter().find(|part| ONLY_ID.is_match(part)) {
            return Err(format!(
                "\"{id}\" là mã use case nên không nối bằng ->. Giữa hai use case, dùng include hoặc extend."
            ));
        }
        let cases = ids(&cases.join(","))?
            .into_iter()
            .map(|id| self.case(id))
            .collect::<Vec<_>>();
        for name in actors {
            let known = self.actors.len();
            let actor = self.actor(name);
            if actor == known {
                self.actors[actor].secondary = called;
            } else {
                self.actors[actor].secondary &= called;
            }
            for case in &cases {
                if !self.links.contains(&(actor, *case)) {
                    self.links.push((actor, *case));
                }
            }
        }
        Ok(())
    }

    fn case(&mut self, id: &str) -> usize {
        let known = self.cases.iter().position(|case| case.id == id);
        known.unwrap_or_else(|| {
            self.cases.push(Case {
                id: id.into(),
                name: String::new(),
            });
            self.cases.len() - 1
        })
    }

    fn actor(&mut self, name: &str) -> usize {
        let name = name.trim();
        let same = |actor: &Actor| actor.name.to_lowercase() == name.to_lowercase();
        self.actors.iter().position(same).unwrap_or_else(|| {
            self.actors.push(Actor {
                name: name.into(),
                parent: None,
                secondary: false,
            });
            self.actors.len() - 1
        })
    }

    fn check_parents(&self) -> Result<()> {
        for start in 0..self.actors.len() {
            let mut next = self.actors[start].parent;
            for _ in 0..self.actors.len() {
                next = next.and_then(|actor| self.actors[actor].parent);
            }
            if next.is_some() {
                return Err(format!(
                    "Tác nhân \"{}\" kế thừa vòng tròn.",
                    self.actors[start].name
                ));
            }
        }
        Ok(())
    }

    /// What can be drawn but is most likely a mistake.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (index, case) in self.cases.iter().enumerate() {
            let linked = self.links.iter().any(|(_, to)| *to == index);
            let related = |(from, _, to): &(usize, Relation, usize)| *from == index || *to == index;
            if !linked && !self.relations.iter().any(related) {
                problems.push(format!(
                    "{} chưa nối với tác nhân hay use case nào",
                    case.id
                ));
            }
        }
        for (index, actor) in self.actors.iter().enumerate() {
            let linked = self.links.iter().any(|(from, _)| *from == index);
            let parent = |actor: &Actor| actor.parent == Some(index);
            if !linked && actor.parent.is_none() && !self.actors.iter().any(parent) {
                problems.push(format!(
                    "Tác nhân \"{}\" chưa nối với use case nào",
                    actor.name
                ));
            }
        }
        if self.cases.len() > MANY_CASES {
            problems.push(format!(
                "Sơ đồ có {} use case, khó đọc. Nên tách theo nhóm chức năng, mỗi sơ đồ tối đa {MANY_CASES} use case",
                self.cases.len()
            ));
        }
        problems
    }

    /// The diagram in words, for people who cannot see it.
    pub fn describe(&self) -> String {
        let mut text = String::from("Sơ đồ use case");
        if !self.system.is_empty() {
            text = format!("{text} của {}", self.system);
        }
        for (index, actor) in self.actors.iter().enumerate() {
            let links = self.links.iter().filter(|(from, _)| *from == index);
            let cases: BTreeSet<usize> = links.map(|(_, case)| *case).collect();
            let cases = cases.into_iter().map(|case| &self.cases[case]);
            let cases: Vec<_> = cases
                .map(|case| format!("{} {}", case.id, case.name))
                .collect();
            if !cases.is_empty() {
                text = format!("{text}. {}: {}", actor.name, cases.join(", "));
            }
        }
        text
    }

    pub fn draw(&self) -> Picture {
        layout::draw(self)
    }
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
}

fn ids(text: &str) -> Result<Vec<&str>> {
    let ids: Vec<_> = parts(text).collect();
    match ids.iter().find(|id| !ONLY_ID.is_match(id)) {
        Some(other) => Err(format!(
            "\"{other}\" không phải mã use case. Ở đây chỉ ghi mã, ví dụ UC01, UC02, còn tên ghi ở dòng riêng \"UC01: Tên use case\"."
        )),
        None if ids.is_empty() => Err("thiếu mã use case.".into()),
        None => Ok(ids),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: &str = "Hệ thống: Phần mềm thư viện\nThủ thư -> UC01, UC02, UC03\nHọc sinh → UC03\nQuản trị viên kế thừa Thủ thư\nUC02 -> Dịch vụ email\nUC01: Cho mượn sách\nUC02: Nhắc hạn trả\n- UC03: Tra cứu sách\nUC04: Kiểm tra thẻ\nUC01 <<include>> UC04\n";

    #[test]
    fn every_kind_of_line_is_understood() {
        let diagram = UseCases::parse(LIBRARY).unwrap();
        assert_eq!(diagram.system, "Phần mềm thư viện");
        let actors: Vec<_> = diagram
            .actors
            .iter()
            .map(|actor| (&actor.name[..], actor.parent, actor.secondary))
            .collect();
        assert_eq!(
            actors,
            [
                ("Thủ thư", None, false),
                ("Học sinh", None, false),
                ("Quản trị viên", Some(0), false),
                ("Dịch vụ email", None, true),
            ]
        );
        assert_eq!(diagram.links, [(0, 0), (0, 1), (0, 2), (1, 2), (3, 1)]);
        assert_eq!(diagram.relations, [(0, Relation::Include, 3)]);
        assert!(diagram.problems().is_empty());
        assert!(
            diagram
                .describe()
                .contains("Học sinh: UC03 Tra cứu sách. Dịch vụ email: UC02 Nhắc hạn trả")
        );
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có use case nào"),
            ("A -> UC01", "Chưa có tên của UC01"),
            ("A -> Đăng nhập", "Dòng 1: \"Đăng nhập\" không phải mã"),
            ("UC01 -> UC02", "dùng include hoặc extend"),
            ("UC01: A\nUC01: B", "Dòng 2: UC01 đã có tên khác là \"A\""),
            ("UC01: A\nUC01 include UC01", "chính nó"),
            ("UC01: A\ngraph TD", "không hiểu được \"graph TD\""),
            ("UC01: A\nX kế thừa Y\nY kế thừa X", "kế thừa vòng tròn"),
        ] {
            let problem = UseCases::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let many: String = (1..=31).map(|n| format!("UC{n:02}: Tên\n")).collect();
        assert!(UseCases::parse(&many).unwrap_err().contains("Hãy tách"));
        let lost = UseCases::parse("UC01: A\nUC02: B\nX -> UC01")
            .unwrap()
            .problems();
        assert_eq!(lost, ["UC02 chưa nối với tác nhân hay use case nào"]);
    }

    #[test]
    fn a_picture_is_drawn_the_same_every_time() {
        let diagram = UseCases::parse(LIBRARY).unwrap();
        let picture = diagram.draw();
        assert_eq!(picture, diagram.draw());
        let png = picture.png(2.0).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(
            picture.width < 800.0 && picture.height > 150.0,
            "{picture:?}"
        );
    }
}
