//! What moves between places: data between processes and stores, and people between screens.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, End, INK, LINE},
    flowchart::ARROW,
    graph::{Edge, place},
    lines::{Label, NAME, SMALL, TEXT, each, same},
};

const MOST: usize = 24;
const MARGIN: f32 = 14.0;
const BAR: f32 = 20.0;
const DOT: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moving {
    Data,
    People,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flows {
    moving: Moving,
    places: Vec<Place>,
    moves: Vec<Move>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    /// Somebody or something outside.
    Outside,
    Process,
    Store,
    Screen,
    Start,
}

#[derive(Clone, Debug, PartialEq)]
struct Place {
    id: String,
    text: String,
    sort: Sort,
}

#[derive(Clone, Debug, PartialEq)]
struct Move {
    from: usize,
    to: usize,
    label: String,
}

const DATA: &str = "Tiến trình viết \"P1: Nhận đơn hàng\", kho dữ liệu viết \"D1: Đơn hàng\", luồng viết \"Khách hàng -> P1: Thông tin đơn\", \"P1 -> D1: Đơn mới\"";
const PEOPLE: &str =
    "Màn hình viết \"MH01: Đăng nhập\", bước chuyển viết \"MH01 -> MH02: Đăng nhập đúng\"";
static ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z]{1,8}[-_]?\d+(?:\.\d+)*$").unwrap());

impl Flows {
    pub fn parse(moving: Moving, text: &str) -> Result<Self> {
        let mut flows = Self {
            moving,
            places: Vec::new(),
            moves: Vec::new(),
        };
        let forms = if moving == Moving::Data { DATA } else { PEOPLE };
        each(text, |line| flows.read(line, forms))?;
        let unnamed = flows.places.iter().filter(|place| place.text.is_empty());
        let unnamed: Vec<_> = unnamed.map(|place| &place.id[..]).collect();
        if !unnamed.is_empty() {
            return Err(format!(
                "Chưa có tên của {}. Thêm dòng \"{}: Tên\".",
                unnamed.join(", "),
                unnamed[0]
            ));
        }
        if flows.moves.is_empty() {
            return Err(format!("Sơ đồ chưa có mũi tên nào. {forms}."));
        }
        if flows.places.len() > MOST {
            return Err(format!(
                "Sơ đồ có {} ô, quá nhiều để đọc được trên một trang. Hãy tách thành nhiều sơ đồ.",
                flows.places.len()
            ));
        }
        Ok(flows)
    }

    fn read(&mut self, line: &str, forms: &str) -> Result<()> {
        let (path, label) = line.split_once(':').unwrap_or((line, ""));
        let (path, label) = (path.trim(), label.trim());
        if !ARROW.is_match(path) {
            if !ID.is_match(path) || label.is_empty() {
                return Err(format!("không hiểu được \"{line}\". {forms}."));
            }
            if ARROW.is_match(label) {
                return Err("chữ trên mũi tên ghi ở cuối dòng, sau dấu hai chấm.".into());
            }
            let index = self.place(path)?;
            let known = &mut self.places[index].text;
            if !known.is_empty() && same(known) != same(label) {
                return Err(format!("{path} đã có tên khác là \"{known}\"."));
            }
            *known = label.into();
            return Ok(());
        }
        let mut stops = Vec::new();
        for stop in ARROW.split(path) {
            let mut places = Vec::new();
            for name in stop.split([',', ';']).map(str::trim) {
                if name.is_empty() {
                    return Err("thiếu một đầu của mũi tên.".into());
                }
                places.push(self.place(name)?);
            }
            stops.push(places);
        }
        if stops.len() > 2 && !label.is_empty() {
            return Err("mũi tên có chữ thì ghi riêng một dòng.".into());
        }
        for pair in stops.windows(2) {
            for (from, to) in pair[0]
                .iter()
                .flat_map(|from| pair[1].iter().map(move |to| (*from, *to)))
            {
                if from == to {
                    return Err("hai đầu mũi tên phải khác nhau.".into());
                }
                if self.places[to].sort == Sort::Start {
                    return Err("không có gì đi trước \"Bắt đầu\".".into());
                }
                let known = self
                    .moves
                    .iter_mut()
                    .find(|known| (known.from, known.to) == (from, to));
                match known {
                    Some(known) if same(&known.label) != same(label) => {
                        known.label = format!("{}; {label}", known.label);
                    }
                    Some(_) => {}
                    None => self.moves.push(Move {
                        from,
                        to,
                        label: label.into(),
                    }),
                }
            }
        }
        Ok(())
    }

    fn place(&mut self, name: &str) -> Result<usize> {
        let key = same(name);
        let id = ID.is_match(name);
        let sort = match self.moving {
            Moving::Data if id && key.starts_with('p') => Sort::Process,
            Moving::Data if id && key.starts_with('d') => Sort::Store,
            Moving::Data => Sort::Outside,
            Moving::People if id => Sort::Screen,
            Moving::People if key == "bắt đầu" => Sort::Start,
            Moving::People => {
                return Err(format!(
                    "\"{name}\" không phải mã màn hình. Hai đầu mũi tên chỉ ghi mã, ví dụ MH01 -> MH02."
                ));
            }
        };
        let own = |place: &Place| {
            if place.id.is_empty() {
                same(&place.text)
            } else {
                same(&place.id)
            }
        };
        if let Some(index) = self.places.iter().position(|place| own(place) == key) {
            return Ok(index);
        }
        let named = matches!(sort, Sort::Outside | Sort::Start);
        self.places.push(Place {
            id: if named { String::new() } else { name.into() },
            text: if named { name.into() } else { String::new() },
            sort,
        });
        Ok(self.places.len() - 1)
    }

    fn name(&self, index: usize) -> String {
        let place = &self.places[index];
        if place.id.is_empty() {
            place.text.clone()
        } else {
            place.id.clone()
        }
    }

    pub fn moving(&self) -> Moving {
        self.moving
    }

    /// Who is outside of the system.
    pub fn outside(&self) -> impl Iterator<Item = &str> {
        let outside = self
            .places
            .iter()
            .filter(|place| place.sort == Sort::Outside);
        outside.map(|place| &place.text[..])
    }

    /// Ids and names of the screens.
    pub fn screens(&self) -> impl Iterator<Item = (&str, &str)> {
        let screens = self
            .places
            .iter()
            .filter(|place| place.sort == Sort::Screen);
        screens.map(|place| (&place.id[..], &place.text[..]))
    }

    /// The ids at both ends of every arrow between screens, and what stands on it. The start has no id.
    pub fn moves(&self) -> impl Iterator<Item = (Option<&str>, &str, &str)> {
        self.moves.iter().map(|one| {
            let from = Some(&self.places[one.from].id[..]).filter(|id| !id.is_empty());
            (from, &self.places[one.to].id[..], &one.label[..])
        })
    }
}

impl Drawn for Flows {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (index, place) in self.places.iter().enumerate() {
            let full = if place.id.is_empty() {
                format!("\"{}\"", place.text)
            } else {
                format!("{} \"{}\"", place.id, place.text)
            };
            let into = self.moves.iter().any(|one| one.to == index);
            let from = self.moves.iter().any(|one| one.from == index);
            match place.sort {
                Sort::Process if !into => {
                    problems.push(format!("Tiến trình {full} không có dữ liệu vào"))
                }
                Sort::Process if !from => {
                    problems.push(format!("Tiến trình {full} không có dữ liệu ra"))
                }
                Sort::Store if !into => {
                    problems.push(format!("Kho {full} chưa có tiến trình nào ghi vào"))
                }
                Sort::Store if !from => {
                    problems.push(format!("Kho {full} chưa có tiến trình nào đọc ra"))
                }
                Sort::Screen if !into && index > 0 => {
                    let start = self.places.iter().any(|place| place.sort == Sort::Start);
                    let first = self
                        .places
                        .iter()
                        .position(|place| place.sort == Sort::Screen);
                    if start || first != Some(index) {
                        problems.push(format!("Không có cách nào đi tới màn hình {full}"));
                    }
                }
                _ => {}
            }
        }
        for one in &self.moves {
            let arrow = format!("\"{} -> {}\"", self.name(one.from), self.name(one.to));
            if one.label.is_empty() && self.places[one.from].sort != Sort::Start {
                let what = if self.moving == Moving::Data {
                    "dữ liệu gì"
                } else {
                    "thao tác nào"
                };
                problems.push(format!("{arrow} chưa ghi {what}"));
            }
            let process = |index: usize| self.places[index].sort == Sort::Process;
            if self.moving == Moving::Data && !process(one.from) && !process(one.to) {
                problems.push(format!(
                    "{arrow} không đi qua tiến trình nào. Dữ liệu chỉ di chuyển qua một tiến trình"
                ));
            }
        }
        problems
    }

    fn describe(&self) -> String {
        let mut text = String::from(crate::title(if self.moving == Moving::Data {
            "dataflow"
        } else {
            "screens"
        }));
        for place in self.places.iter().filter(|place| !place.id.is_empty()) {
            text.push_str(&format!(". {}: {}", place.id, place.text));
        }
        for one in &self.moves {
            text.push_str(&format!(
                ". {} → {}",
                self.name(one.from),
                self.name(one.to)
            ));
            if !one.label.is_empty() {
                text.push_str(&format!(" ({})", one.label));
            }
        }
        text
    }

    fn draw(&self) -> Picture {
        let texts: Vec<Label> = self
            .places
            .iter()
            .map(|place| {
                Label::new(
                    if place.sort == Sort::Outside {
                        NAME
                    } else {
                        TEXT
                    },
                    &place.text,
                    130.0,
                )
            })
            .collect();
        let sizes: Vec<(f32, f32)> = self
            .places
            .iter()
            .zip(&texts)
            .map(|(place, text)| {
                let (width, height) = text.size;
                match place.sort {
                    Sort::Start => (CORNERS, DOT),
                    Sort::Outside => ((width + 28.0).max(100.0), height + 24.0),
                    Sort::Store => ((width + 58.0).max(120.0), height + 14.0),
                    _ => ((width + 28.0).max(120.0), height + 18.0 + BAR),
                }
            })
            .collect();
        let labels: Vec<Label> = self
            .moves
            .iter()
            .map(|one| Label::on_line(&one.label))
            .collect();
        let edges = self.moves.iter().zip(&labels).map(|(one, label)| Edge {
            from: one.from,
            to: one.to,
            label: label.size,
            tags: (0.0, 0.0),
            down: self.moving == Moving::People,
        });
        let mut places = place(&sizes, &edges.collect::<Vec<_>>());
        places.shift(MARGIN);
        let mut canvas = Canvas::default();
        for route in &places.routes {
            canvas.route(&route.points, false);
            if let [.., before, last] = &route.points[..] {
                canvas.end(*last, *before, End::Arrow);
            }
        }
        for ((place, text), (middle, size)) in self.places.iter().zip(&texts).zip(&places.boxes) {
            let (x, y) = *middle;
            match place.sort {
                Sort::Start => canvas.dot(*middle, DOT, false),
                Sort::Outside => {
                    canvas.area(*middle, *size, 0.0, "#ffffff", false);
                    text.draw(&mut canvas, NAME, *middle);
                }
                Sort::Store => {
                    canvas.store(*middle, *size, 32.0);
                    canvas.text(SMALL, &place.id, (x - size.0 / 2.0 + 16.0, y), LINE);
                    text.draw(&mut canvas, TEXT, (x + 16.0, y));
                }
                Sort::Process | Sort::Screen => {
                    let round = if place.sort == Sort::Process {
                        10.0
                    } else {
                        0.0
                    };
                    canvas.area(*middle, *size, round, "#eef2f8", false);
                    let line = y - size.1 / 2.0 + BAR;
                    let half = size.0 / 2.0;
                    if place.sort == Sort::Screen {
                        canvas.area((x, line - BAR / 2.0), (size.0, BAR), 0.0, "#d5dce8", false);
                    } else {
                        canvas.line(&[(x - half, line), (x + half, line)], false);
                    }
                    let id = place.id.trim_start_matches(['p', 'P']);
                    let id = if place.sort == Sort::Process {
                        id
                    } else {
                        &place.id
                    };
                    canvas.text(SMALL, id, (x, line - BAR / 2.0), INK);
                    text.draw(&mut canvas, TEXT, (x, y + BAR / 2.0));
                }
            }
        }
        for (label, route) in labels.iter().zip(&places.routes) {
            label.draw_on_line(&mut canvas, route.label);
        }
        canvas.finish(places.size.0 + MARGIN * 2.0, places.size.1 + MARGIN * 2.0)
    }
}

/// Lines leave a box this far from its sides, so a dot is a little wider than it looks.
const CORNERS: f32 = 28.0;

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: &str = "Bạn đọc -> P1: Thẻ và sách\nP1: Cho mượn\nP1 -> D1: Phiếu mượn\nD1: Phiếu mượn\nD1 -> P2: Phiếu quá hạn\nP2: Nhắc hạn\nP2 -> Bạn đọc: Email nhắc";

    #[test]
    fn data_moves_through_processes() {
        let flows = Flows::parse(Moving::Data, LIBRARY).unwrap();
        assert_eq!(flows.places.len(), 4);
        assert_eq!(flows.problems(), [""; 0]);
        assert!(flows.describe().contains("D1 → P2 (Phiếu quá hạn)"));
        assert_eq!(flows.draw(), flows.draw());
        let text = "P1: A\nD1: B\nKhách -> D1: x\nP1 -> D1";
        let problems = Flows::parse(Moving::Data, text).unwrap().problems();
        for expected in [
            "P1 \"A\" không có dữ liệu vào",
            "chưa có tiến trình nào đọc",
            "không đi qua tiến trình",
            "chưa ghi dữ liệu gì",
        ] {
            assert!(
                problems.iter().any(|problem| problem.contains(expected)),
                "{problems:?}"
            );
        }
        assert_eq!(problems.len(), 4, "{problems:?}");
    }

    #[test]
    fn people_move_between_screens() {
        let text = "Bắt đầu -> MH01\nMH01: Đăng nhập\nMH02: Trang chủ\nMH03: Lạc\nMH01 -> MH02: Đúng mật khẩu\nMH02 -> MH01: Đăng xuất";
        let flows = Flows::parse(Moving::People, text).unwrap();
        assert_eq!(
            flows.screens().map(|screen| screen.1).collect::<Vec<_>>(),
            ["Đăng nhập", "Trang chủ", "Lạc"]
        );
        let problems = flows.problems();
        assert!(
            problems.len() == 1 && problems[0].contains("MH03"),
            "{problems:?}"
        );
    }

    #[test]
    fn mistakes_are_explained() {
        for (moving, text, expected) in [
            (Moving::Data, "", "chưa có mũi tên nào"),
            (Moving::Data, "A -> P1: x", "Chưa có tên của P1"),
            (Moving::Data, "Nhận đơn", "Dòng 1: không hiểu được"),
            (Moving::Data, "P1: A\nP1: B", "đã có tên khác"),
            (Moving::Data, "P1: A\nP1 -> P1: x", "phải khác nhau"),
            (
                Moving::People,
                "MH01: A\nMH01 -> Trang chủ: x",
                "không phải mã màn hình",
            ),
            (
                Moving::People,
                "MH01: A\nMH01 -> Bắt đầu",
                "không có gì đi trước",
            ),
        ] {
            let problem = Flows::parse(moving, text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
    }
}
