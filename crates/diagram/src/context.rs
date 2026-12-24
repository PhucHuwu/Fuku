//! The system as one box, and what it exchanges with everybody around it.

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, End, INK},
    flowchart::ARROW,
    lines::{Label, NAME, SMALL, each, same},
};

const MOST: usize = 14;
const LONG: usize = 60;
const MARGIN: f32 = 14.0;
const SIDE: f32 = 104.0;
const MIDDLE: f32 = 112.0;
/// Between the system and its neighbours.
const BETWEEN: f32 = 134.0;
const GAP: f32 = 26.0;

const FORMS: &str = "Dòng đầu ghi \"Hệ thống: Phần mềm thư viện\". Mỗi luồng một dòng, một đầu là Hệ thống, ví dụ \"Bạn đọc -> Hệ thống: Yêu cầu mượn sách\", \"Hệ thống -> Bạn đọc: Email nhắc hạn\"";

#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    system: String,
    around: Vec<Neighbour>,
}

#[derive(Clone, Debug, PartialEq)]
struct Neighbour {
    name: String,
    /// What it gives to the system and what it gets.
    flows: [Vec<String>; 2],
}

impl Context {
    pub fn parse(text: &str) -> Result<Self> {
        let mut found = Self {
            system: String::new(),
            around: Vec::new(),
        };
        each(text, |line| found.read(line))?;
        if found.system.is_empty() {
            return Err(format!("Chưa có tên hệ thống. {FORMS}."));
        }
        if found.around.is_empty() {
            return Err(format!("Sơ đồ chưa có đối tượng nào bên ngoài. {FORMS}."));
        }
        if found.around.len() > MOST {
            return Err(format!(
                "Sơ đồ có {} đối tượng bên ngoài, quá nhiều. Hãy gộp những đối tượng trao đổi cùng dữ liệu, tối đa {MOST}.",
                found.around.len()
            ));
        }
        Ok(found)
    }

    fn read(&mut self, line: &str) -> Result<()> {
        let (path, label) = line.split_once(':').unwrap_or((line, ""));
        let label = label.trim();
        if !ARROW.is_match(path) {
            if same(path) != "hệ thống" || label.is_empty() {
                return Err(format!("không hiểu được \"{line}\". {FORMS}."));
            }
            self.system = label.into();
            return Ok(());
        }
        let stops: Vec<_> = ARROW.split(path).map(str::trim).collect();
        let &[from, to] = &stops[..] else {
            return Err("mỗi dòng chỉ ghi một mũi tên.".into());
        };
        let system = |name: &str| {
            same(name) == "hệ thống"
                || (!self.system.is_empty() && same(name) == same(&self.system))
        };
        let (name, side) = match (system(from), system(to)) {
            (false, true) => (from, 0),
            (true, false) => (to, 1),
            _ => {
                return Err("mỗi mũi tên phải có đúng một đầu là \"Hệ thống\". Trao đổi giữa các đối tượng bên ngoài với nhau không thuộc sơ đồ này.".into());
            }
        };
        if name.is_empty() {
            return Err("thiếu một đầu của mũi tên.".into());
        }
        let known = self
            .around
            .iter()
            .position(|one| same(&one.name) == same(name));
        let index = known.unwrap_or_else(|| {
            self.around.push(Neighbour {
                name: name.into(),
                flows: Default::default(),
            });
            self.around.len() - 1
        });
        self.around[index].flows[side].push(label.into());
        Ok(())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.around.iter().map(|one| &one.name[..])
    }
}

impl Drawn for Context {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for one in &self.around {
            for text in one.flows.iter().flatten() {
                if text.is_empty() {
                    problems.push(format!(
                        "Có mũi tên với \"{}\" chưa ghi trao đổi dữ liệu gì",
                        one.name
                    ));
                }
                if text.chars().count() > LONG {
                    problems.push(format!(
                        "Chữ trên mũi tên với \"{}\" dài quá {LONG} chữ cái",
                        one.name
                    ));
                }
            }
        }
        problems
    }

    fn describe(&self) -> String {
        let mut text = format!("Context diagram của {}", self.system);
        for one in &self.around {
            for (flows, way) in one.flows.iter().zip(["gửi", "nhận"]) {
                if !flows.is_empty() {
                    text.push_str(&format!(". {} {way}: {}", one.name, flows.join(", ")));
                }
            }
        }
        text
    }

    fn draw(&self) -> Picture {
        struct Look {
            name: Label,
            flows: [Option<Label>; 2],
            height: f32,
        }
        let looks: Vec<Look> = self
            .around
            .iter()
            .map(|one| {
                let name = Label::new(NAME, &one.name, SIDE - 12.0);
                let flows = one.flows.each_ref().map(|texts| {
                    let texts: Vec<_> = texts
                        .iter()
                        .filter(|text| !text.is_empty())
                        .cloned()
                        .collect();
                    Label::new(SMALL, &texts.join(", "), BETWEEN - 20.0)
                });
                let mut index = 0;
                let flows = flows.map(|label| {
                    index += 1;
                    (!one.flows[index - 1].is_empty()).then_some(label)
                });
                let arrows: f32 = flows
                    .iter()
                    .flatten()
                    .map(|label| label.size.1 + 12.0)
                    .sum();
                Look {
                    height: (name.size.1 + 24.0).max(arrows + 12.0),
                    name,
                    flows,
                }
            })
            .collect();
        // The next one goes to the side with more room.
        let mut sides: [(f32, Vec<usize>); 2] = Default::default();
        for (index, look) in looks.iter().enumerate() {
            let side = usize::from(sides[1].0 + 0.5 < sides[0].0);
            sides[side].0 += look.height + GAP;
            sides[side].1.push(index);
        }
        let system = Label::new(NAME, &self.system, MIDDLE - 14.0);
        let tallest = f32::max(sides[0].0, sides[1].0) - GAP;
        let tall = tallest.max(system.size.1 + 60.0);
        let right = !sides[1].1.is_empty();
        let middle = MARGIN + SIDE + BETWEEN + MIDDLE / 2.0;
        let mut canvas = Canvas::default();
        for (side, (length, own)) in sides.iter().enumerate() {
            let away = if side == 0 { -1.0 } else { 1.0 };
            let mut y = MARGIN + (tall - (length - GAP)) / 2.0;
            for index in own {
                let look = &looks[*index];
                let x = middle + away * (MIDDLE / 2.0 + BETWEEN + SIDE / 2.0);
                let line = y + look.height / 2.0;
                canvas.area((x, line), (SIDE, look.height), 0.0, "#ffffff", false);
                look.name.draw(&mut canvas, NAME, (x, line));
                let arrows: f32 = look
                    .flows
                    .iter()
                    .flatten()
                    .map(|label| label.size.1 + 12.0)
                    .sum();
                let mut at = line - arrows / 2.0 - 3.0;
                for (way, label) in look.flows.iter().enumerate() {
                    let Some(label) = label else { continue };
                    let half = middle + away * (MIDDLE + BETWEEN) / 2.0;
                    label.draw(&mut canvas, SMALL, (half, at + label.size.1 / 2.0 + 3.0));
                    at += label.size.1 + 12.0;
                    let ends = [
                        (middle + away * (MIDDLE / 2.0 + BETWEEN), at - 5.0),
                        (middle + away * MIDDLE / 2.0, at - 5.0),
                    ];
                    let [from, to] = if way == 0 { ends } else { [ends[1], ends[0]] };
                    canvas.route(&[from, to], false);
                    canvas.end(to, from, End::Arrow);
                }
                y += look.height + GAP;
            }
        }
        let center = (middle, MARGIN + tall / 2.0);
        canvas.area(center, (MIDDLE, tall), 10.0, "#d5dce8", false);
        canvas.text(
            SMALL,
            "Hệ thống",
            (middle, center.1 - system.size.1 / 2.0 - 12.0),
            INK,
        );
        system.draw(&mut canvas, NAME, center);
        let width = middle + MIDDLE / 2.0 + MARGIN + if right { BETWEEN + SIDE } else { 0.0 };
        canvas.finish(width, tall + MARGIN * 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_gathered() {
        let text = "Hệ thống: Phần mềm thư viện\nBạn đọc -> Hệ thống: Yêu cầu mượn\nbạn đọc → Phần mềm thư viện: Đánh giá\nHệ thống -> Bạn đọc: Kết quả\nHệ thống -> Dịch vụ email: Thư nhắc hạn";
        let found = Context::parse(text).unwrap();
        assert_eq!(
            found.names().collect::<Vec<_>>(),
            ["Bạn đọc", "Dịch vụ email"]
        );
        assert!(
            found
                .describe()
                .contains("Bạn đọc gửi: Yêu cầu mượn, Đánh giá. Bạn đọc nhận: Kết quả")
        );
        assert_eq!(found.problems(), [""; 0]);
        assert_eq!(found.draw(), found.draw());
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("A -> Hệ thống: x", "Chưa có tên hệ thống"),
            ("Hệ thống: X", "chưa có đối tượng nào"),
            (
                "Hệ thống: X\nA -> B: y",
                "Dòng 2: mỗi mũi tên phải có đúng một đầu",
            ),
            ("Khách hàng", "không hiểu được"),
        ] {
            let problem = Context::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
    }
}
