//! Who calls whom, in the order of time.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, End, INK},
    lines::{Label, NAME, SMALL, STEP, each, same},
};

const MOST_PARTS: usize = 9;
const MOST_MESSAGES: usize = 60;
const MANY_MESSAGES: usize = 30;
const MARGIN: f32 = 16.0;
const NARROW: f32 = 92.0;
const BAR: f32 = 9.0;
const LOOP: f32 = 26.0;

const FORMS: &str = "Mỗi dòng một thông điệp: \"Khách -> Trang web: Chọn phòng\", trả lời dùng mũi tên hai gạch \"Trang web --> Khách: Danh sách giờ trống\". Người thì khai báo \"Actor: Khách\". Rẽ nhánh viết \"Nếu còn phòng\", \"Ngược lại\", \"Hết\"; lặp viết \"Lặp mỗi 5 phút\" rồi \"Hết\"; bước có thể có viết \"Tùy chọn có mã giảm giá\" rồi \"Hết\"";

#[derive(Clone, Debug, PartialEq)]
pub struct Sequence {
    parts: Vec<Part>,
    events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq)]
struct Part {
    name: String,
    person: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Message {
        from: usize,
        to: usize,
        text: String,
        reply: bool,
    },
    /// Its name and its condition.
    Open(&'static str, String),
    Else(String),
    Close,
}

static MESSAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)\s*(--+>|⇢|->|→|⟶)\s*([^:]+?)\s*(?::\s*(.*))?$").unwrap());
static FRAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(nếu không|ngược lại|khác|nếu|lặp|tùy chọn|tuỳ chọn|hết|kết thúc)(?:\s*:\s*|\s+|$)(.*)$").unwrap()
});

impl Sequence {
    pub fn parse(text: &str) -> Result<Self> {
        let mut found = Self {
            parts: Vec::new(),
            events: Vec::new(),
        };
        let mut open: Vec<bool> = Vec::new();
        each(text, |line| found.read(line, &mut open))?;
        if !open.is_empty() {
            return Err(
                "Còn khung \"Nếu\", \"Lặp\" hoặc \"Tùy chọn\" chưa đóng. Thêm dòng \"Hết\".".into(),
            );
        }
        let messages = found.messages().count();
        if messages == 0 {
            return Err(format!("Sơ đồ chưa có thông điệp nào. {FORMS}."));
        }
        if found.parts.len() > MOST_PARTS || messages > MOST_MESSAGES {
            return Err(format!(
                "Sơ đồ có {} đối tượng và {messages} thông điệp, quá nhiều để đọc được trên một trang. Hãy tách theo use case, tối đa {MOST_PARTS} đối tượng.",
                found.parts.len()
            ));
        }
        Ok(found)
    }

    fn read(&mut self, line: &str, open: &mut Vec<bool>) -> Result<()> {
        if let Some((what, names)) = line.split_once(':')
            && ["actor", "tác nhân", "đối tượng"].contains(&&same(what)[..])
        {
            for name in names
                .split([',', ';'])
                .map(str::trim)
                .filter(|name| !name.is_empty())
            {
                let index = self.part(name);
                self.parts[index].person |= same(what) != "đối tượng";
            }
            return Ok(());
        }
        if let Some(parts) = MESSAGE.captures(line) {
            let text = parts.get(4).map_or("", |text| text.as_str().trim());
            let (from, to) = (self.part(&parts[1]), self.part(&parts[3]));
            self.events.push(Event::Message {
                from,
                to,
                text: text.into(),
                reply: parts[2].starts_with("--") || &parts[2] == "⇢",
            });
            return Ok(());
        }
        let Some(parts) = FRAME.captures(line) else {
            return Err(format!("không hiểu được \"{line}\". {FORMS}."));
        };
        let rest = parts[2].trim().to_string();
        let event = match &same(&parts[1])[..] {
            "nếu" => {
                open.push(true);
                Event::Open("Nếu", rest)
            }
            "lặp" => {
                open.push(false);
                Event::Open("Lặp", rest)
            }
            "tùy chọn" | "tuỳ chọn" => {
                open.push(false);
                Event::Open("Tùy chọn", rest)
            }
            "hết" | "kết thúc" => {
                if open.pop().is_none() {
                    return Err("\"Hết\" không đóng khung nào.".into());
                }
                Event::Close
            }
            _ => {
                if open.last() != Some(&true) {
                    return Err("\"Ngược lại\" phải nằm trong một khung \"Nếu\".".into());
                }
                Event::Else(if rest.is_empty() {
                    "Ngược lại".into()
                } else {
                    rest
                })
            }
        };
        self.events.push(event);
        Ok(())
    }

    fn part(&mut self, name: &str) -> usize {
        let known = self
            .parts
            .iter()
            .position(|part| same(&part.name) == same(name));
        known.unwrap_or_else(|| {
            self.parts.push(Part {
                name: name.trim().into(),
                person: false,
            });
            self.parts.len() - 1
        })
    }

    fn messages(&self) -> impl Iterator<Item = (usize, usize, &str, bool)> {
        self.events.iter().filter_map(|event| match event {
            Event::Message {
                from,
                to,
                text,
                reply,
            } => Some((*from, *to, &text[..], *reply)),
            _ => None,
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|part| &part.name[..])
    }

    /// The middles of the parts, with room for every message between them.
    fn columns(&self, heads: &[Label]) -> Vec<f32> {
        let mut gaps: Vec<f32> = heads
            .windows(2)
            .map(|pair| (pair[0].size.0 + pair[1].size.0) / 2.0 + 44.0)
            .map(|gap| gap.max(NARROW))
            .collect();
        let mut wanted: Vec<(usize, usize, f32)> = self
            .messages()
            .map(|(from, to, text, _)| {
                let label = message(text, from.abs_diff(to));
                if from == to {
                    (from, from + 1, label.size.0 + LOOP + 16.0)
                } else {
                    (from.min(to), from.max(to), label.size.0 + 26.0)
                }
            })
            .filter(|(_, last, _)| *last < heads.len())
            .collect();
        wanted.sort_by_key(|(first, last, _)| last - first);
        for (first, last, width) in wanted {
            let now: f32 = gaps[first..last].iter().sum();
            let more = (width - now).max(0.0) / (last - first) as f32;
            for gap in &mut gaps[first..last] {
                *gap += more;
            }
        }
        let first = heads.first().map_or(0.0, |head| head.size.0 / 2.0 + 10.0);
        let mut columns = vec![first];
        for gap in gaps {
            columns.push(columns.last().copied().unwrap_or_default() + gap);
        }
        columns
    }

    /// The parts that take part in what follows, up to the end of the frame.
    fn range(&self, start: usize) -> (usize, usize) {
        let (mut first, mut last, mut depth) = (usize::MAX, 0, 0);
        for event in &self.events[start..] {
            match event {
                Event::Open(..) => depth += 1,
                Event::Close => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Event::Message { from, to, .. } => {
                    first = first.min(*from).min(*to);
                    last = last.max(*from).max(*to);
                }
                Event::Else(_) => {}
            }
        }
        (first.min(last), last)
    }
}

fn message(text: &str, span: usize) -> Label {
    Label::new(SMALL, text, 130.0 + 60.0 * span.saturating_sub(1) as f32)
}

impl Drawn for Sequence {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (from, to, text, _) in self.messages() {
            if text.is_empty() {
                problems.push(format!(
                    "Thông điệp \"{} -> {}\" chưa có nội dung",
                    self.parts[from].name, self.parts[to].name
                ));
            }
        }
        for (index, part) in self.parts.iter().enumerate() {
            if !self
                .messages()
                .any(|(from, to, ..)| from == index || to == index)
            {
                problems.push(format!(
                    "\"{}\" không gửi hay nhận thông điệp nào",
                    part.name
                ));
            }
        }
        for (index, event) in self.events.iter().enumerate() {
            if let Event::Open("Nếu", condition) = event {
                let mut depth = 0;
                let other = self.events[index..].iter().find_map(|event| {
                    match event {
                        Event::Open(..) => depth += 1,
                        Event::Close => depth -= 1,
                        Event::Else(_) if depth == 1 => return Some(true),
                        _ => {}
                    }
                    (depth == 0).then_some(false)
                });
                if other != Some(true) {
                    problems.push(format!("Nhánh \"Nếu {condition}\" chưa có \"Ngược lại\". Không có nhánh khác thì dùng \"Tùy chọn\""));
                }
            }
        }
        let count = self.messages().count();
        if count > MANY_MESSAGES {
            problems.push(format!(
                "Sơ đồ có {count} thông điệp, khó đọc. Nên tách luồng chính và luồng thay thế"
            ));
        }
        problems
    }

    fn describe(&self) -> String {
        let mut text = String::from("Sequence diagram");
        for event in &self.events {
            text.push_str(". ");
            match event {
                Event::Message {
                    from,
                    to,
                    text: said,
                    ..
                } => {
                    text.push_str(&format!(
                        "{} → {}: {said}",
                        self.parts[*from].name, self.parts[*to].name
                    ));
                }
                Event::Open(name, condition) => text.push_str(&format!("{name} {condition}")),
                Event::Else(condition) => text.push_str(condition),
                Event::Close => text.push_str("Hết"),
            }
        }
        text
    }

    fn draw(&self) -> Picture {
        let heads: Vec<Label> = self
            .parts
            .iter()
            .map(|part| Label::new(NAME, &part.name, 110.0))
            .collect();
        let mut columns = self.columns(&heads);
        let head = heads
            .iter()
            .map(|head| head.size.1 + 16.0)
            .fold(0.0, f32::max);
        let people = self.parts.iter().any(|part| part.person);
        let top = MARGIN + if people { head.max(62.0 + 14.0) } else { head };
        // Frames reach past the first and the last line.
        let deepest = self.events.iter().scan(0_usize, |depth, event| {
            match event {
                Event::Open(..) => *depth += 1,
                Event::Close => *depth -= 1,
                _ => {}
            }
            Some(*depth)
        });
        let deepest = deepest.max().unwrap_or_default() as f32;
        let side = |depth: f32| 30.0 + (deepest - depth) * 8.0;
        let left = (side(0.0) + 4.0 - columns[0]).max(0.0) + MARGIN;
        for column in &mut columns {
            *column += left;
        }
        // What stands to the right of the last line.
        let mut right = columns.last().copied().unwrap_or_default()
            + heads.last().map_or(0.0, |head| head.size.0 / 2.0 + 10.0);
        let mut frames = Canvas::default();
        let mut front = Canvas::default();
        // Open frames: place, sides and top.
        let mut open: Vec<(f32, f32, f32)> = Vec::new();
        // Since when each part is at work, and for whom.
        let mut busy: Vec<Vec<(f32, usize)>> = vec![Vec::new(); self.parts.len()];
        let mut bars: Vec<(usize, f32, f32)> = Vec::new();
        // They end at the bars, which are not known before the end.
        let mut loops: Vec<f32> = Vec::new();
        let mut arrows: Vec<(usize, usize, f32, bool)> = Vec::new();
        let mut y = top + 8.0;
        for (index, event) in self.events.iter().enumerate() {
            match event {
                Event::Message {
                    from,
                    to,
                    text,
                    reply,
                } => {
                    let label = message(text, from.abs_diff(*to));
                    let (start, end) = (columns[*from], columns[*to]);
                    if from == to {
                        let high = label.size.1.max(16.0);
                        y += 10.0;
                        let far = start + LOOP;
                        arrows.push((*from, *to, y, *reply));
                        loops.push(high);
                        label.draw(
                            &mut front,
                            SMALL,
                            (far + 6.0 + label.size.0 / 2.0, y + high / 2.0),
                        );
                        right = right.max(far + 10.0 + label.size.0);
                        y += high + 6.0;
                        continue;
                    }
                    y += label.size.1 + 10.0;
                    let middle = ((start + end) / 2.0, y - label.size.1 / 2.0 - 3.0);
                    front.blank(middle, label.size.0, label.size.1);
                    label.draw(&mut front, SMALL, middle);
                    arrows.push((*from, *to, y, *reply));
                    if *reply {
                        if let Some(at) = busy[*from].iter().rposition(|(_, caller)| caller == to) {
                            for (since, _) in busy[*from].split_off(at).into_iter().take(1) {
                                bars.push((*from, since, y));
                            }
                        }
                    } else {
                        busy[*to].push((y, *from));
                    }
                    y += 6.0;
                }
                Event::Open(name, condition) => {
                    let (first, last) = self.range(index);
                    let depth = open.len() as f32;
                    let last = last.min(columns.len() - 1);
                    // A loop at the last line has its text there.
                    let mut depth_now = 0;
                    let inside = self.events[index..].iter().take_while(|event| {
                        match event {
                            Event::Open(..) => depth_now += 1,
                            Event::Close => depth_now -= 1,
                            _ => {}
                        }
                        depth_now > 0
                    });
                    let own = inside.filter_map(|event| match event {
                        Event::Message { from, to, text, .. } if from == to && *from == last => {
                            Some(LOOP + 12.0 + message(text, 0).size.0)
                        }
                        _ => None,
                    });
                    let far = own.fold(0.0, f32::max);
                    let mut sides = (
                        columns[first] - side(depth),
                        columns[last] + side(depth).max(far + 4.0),
                    );
                    y += 8.0;
                    let text = condition_text(condition);
                    let title = SMALL.width(name) + 18.0;
                    // To the right of the first line, which may be at work.
                    let before = (title + 10.0).max(side(depth) + 12.0);
                    let room = before + text.size.0 + 10.0;
                    sides.1 = sides.1.max(sides.0 + room);
                    right = right.max(sides.1);
                    let high = text.size.1.max(STEP) + 6.0;
                    let corner = (sides.0, y);
                    front.area(
                        (corner.0 + title / 2.0, y + 10.0),
                        (title, 20.0),
                        0.0,
                        "#e4e9f1",
                        false,
                    );
                    front.text(SMALL, name, (corner.0 + title / 2.0, y + 10.0), INK);
                    let middle = (corner.0 + before + text.size.0 / 2.0, y + high / 2.0);
                    front.blank(middle, text.size.0 + 4.0, text.size.1);
                    text.draw(&mut front, SMALL, middle);
                    open.push((sides.0, sides.1, y));
                    y += high;
                }
                Event::Else(condition) => {
                    let Some((first, last, _)) = open.last() else {
                        continue;
                    };
                    y += 8.0;
                    front.line(&[(*first, y), (*last, y)], true);
                    let text = condition_text(condition);
                    let middle = (
                        first + side(open.len() as f32 - 1.0) + 12.0 + text.size.0 / 2.0,
                        y + 3.0 + text.size.1 / 2.0,
                    );
                    front.blank(middle, text.size.0 + 4.0, text.size.1);
                    text.draw(&mut front, SMALL, middle);
                    y += text.size.1 + 4.0;
                }
                Event::Close => {
                    let Some((first, last, start)) = open.pop() else {
                        continue;
                    };
                    y += 8.0;
                    let size = (last - first, y - start);
                    frames.area(
                        ((first + last) / 2.0, start + size.1 / 2.0),
                        size,
                        0.0,
                        "none",
                        false,
                    );
                    y += 4.0;
                }
            }
        }
        let edge = |part: usize, y: f32, right: bool| {
            let busy = bars
                .iter()
                .any(|bar| bar.0 == part && bar.1 - 0.1 <= y && y <= bar.2 + 0.1);
            let half = if busy { BAR / 2.0 } else { 0.0 };
            columns[part] + if right { half } else { -half }
        };
        let mut loops = loops.into_iter();
        for (from, to, y, reply) in arrows {
            if from == to {
                let high = y + loops.next().unwrap_or(16.0);
                let far = columns[from] + LOOP;
                let (start, end) = (edge(from, y, true), edge(from, high, true));
                front.route(&[(start, y), (far, y), (far, high), (end, high)], reply);
                front.end((end, high), (far, high), End::Arrow);
                continue;
            }
            let right = columns[from] < columns[to];
            let (start, end) = (edge(from, y, right), edge(to, y, !right));
            front.route(&[(start, y), (end, y)], reply);
            let tip = if reply { End::Open } else { End::Arrow };
            front.end((end, y), (start, y), tip);
        }
        let bottom = y + 14.0;
        let mut canvas = Canvas::default();
        for ((part, label), x) in self.parts.iter().zip(&heads).zip(&columns) {
            canvas.line(&[(*x, top), (*x, bottom)], true);
            if part.person {
                canvas.person((*x, top - 14.0 - label.size.1 - 16.0));
                label.draw(&mut canvas, NAME, (*x, top - label.size.1 / 2.0 - 5.0));
            } else {
                let size = (label.size.0 + 20.0, head);
                canvas.area((*x, top - head / 2.0), size, 0.0, "#eef2f8", false);
                label.draw(&mut canvas, NAME, (*x, top - head / 2.0));
            }
        }
        for (part, from, to) in bars {
            let middle = (columns[part], (from + to) / 2.0);
            canvas.area(middle, (BAR, to - from), 0.0, "#d5dce8", false);
        }
        canvas.append(frames);
        canvas.append(front);
        canvas.finish(right + MARGIN, bottom + MARGIN)
    }
}

fn condition_text(condition: &str) -> Label {
    if condition.is_empty() {
        return Label::default();
    }
    let condition = condition.trim_start_matches('[').trim_end_matches(']');
    Label::new(SMALL, &format!("[{condition}]"), 260.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOKING: &str = "Actor: Khách\nKhách -> Trang web: Chọn phòng và giờ\nTrang web -> Máy chủ: Tìm phòng trống\nMáy chủ -> Máy chủ: Kiểm tra trùng lịch\nNếu còn phòng\nMáy chủ --> Trang web: Mã đặt phòng\nTrang web --> Khách: Đặt thành công\nNgược lại\nMáy chủ --> Trang web: Hết phòng\nTùy chọn khách đồng ý\nKhách -> Trang web: Chọn giờ khác\nHết\nHết";

    #[test]
    fn messages_and_frames_are_understood() {
        let found = Sequence::parse(BOOKING).unwrap();
        assert_eq!(
            found.names().collect::<Vec<_>>(),
            ["Khách", "Trang web", "Máy chủ"]
        );
        assert!(found.parts[0].person && !found.parts[1].person);
        assert_eq!((found.messages().count(), found.events.len()), (7, 12));
        assert_eq!(found.problems(), [""; 0]);
        assert!(
            found
                .describe()
                .contains("Nếu còn phòng. Máy chủ → Trang web: Mã đặt phòng")
        );
        assert_eq!(found.draw(), found.draw());
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có thông điệp nào"),
            ("Khách bấm nút", "Dòng 1: không hiểu được"),
            ("A -> B: x\nHết", "không đóng khung nào"),
            ("Nếu x\nA -> B: y", "chưa đóng"),
            ("Lặp x\nNgược lại", "phải nằm trong"),
        ] {
            let problem = Sequence::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let text = "Đối tượng: C\nA -> B\nNếu x\nB --> A: y\nHết";
        let problems = Sequence::parse(text).unwrap().problems();
        assert_eq!(problems.len(), 3, "{problems:?}");
    }
}
