//! Thoughts around a subject, from the middle outwards.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, INK},
    lines::{Label, SMALL, TEXT, outline, same},
    palette::SERIES,
    text::Font,
};

const MOST: usize = 80;
const DEEPEST: usize = 4;
/// More are hard to take in at once.
const MANY_BRANCHES: usize = 8;
const MARGIN: f32 = 14.0;
/// Between a thought and those that follow from it.
const ACROSS: f32 = 30.0;
/// The room of a page, for choosing a shape that fits there.
const PAGE: (f32, f32) = (604.0, 800.0);

const ROOT: Font = Font::new(14.0, true);
const BRANCH: Font = Font::new(13.0, true);

const FORMS: &str =
    "Dòng đầu là chủ đề ở giữa, bên dưới mỗi ý một dòng, ý con lùi vào hai dấu cách";

#[derive(Clone, Debug, PartialEq)]
pub struct Mindmap {
    subject: String,
    /// How deep each thought is, from 1, and its text.
    parts: Vec<(usize, String)>,
}

/// A thought with its place among the others.
struct Node {
    label: Label,
    depth: usize,
    inside: Vec<Node>,
    /// The height of all that follows from it.
    room: f32,
}

impl Node {
    fn size(&self) -> (f32, f32) {
        let (width, height) = self.label.size;
        match self.depth {
            1 => (width + 20.0, height + 10.0),
            _ => (width, height),
        }
    }

    /// From its inner edge to the outermost end of what follows from it.
    fn reach(&self) -> f32 {
        let inside = self.inside.iter().map(Self::reach).fold(0.0, f32::max);
        self.size().0 + if inside > 0.0 { ACROSS + inside } else { 0.0 }
    }
}

fn gap(depth: usize) -> f32 {
    match depth {
        1 => 16.0,
        2 => 7.0,
        _ => 4.0,
    }
}

/// The height of thoughts below each other.
fn tall(nodes: &[Node]) -> f32 {
    let rooms: f32 = nodes.iter().map(|node| node.room).sum();
    let gaps = nodes.len().saturating_sub(1) as f32;
    rooms + gaps * nodes.first().map_or(0.0, |node| gap(node.depth))
}

/// Takes the thoughts of one depth, with all that follows from each.
fn grow(parts: &mut std::slice::Iter<(usize, String)>, depth: usize) -> Vec<Node> {
    let mut nodes = Vec::new();
    while parts.as_slice().first().is_some_and(|part| part.0 == depth) {
        let (_, text) = parts.next().expect("looked at just now");
        let (font, widest) = match depth {
            1 => (BRANCH, 130.0),
            2 => (TEXT, 150.0),
            _ => (SMALL, 150.0),
        };
        let inside = grow(parts, depth + 1);
        let mut node = Node {
            label: Label::new(font, text, widest),
            depth,
            inside,
            room: 0.0,
        };
        node.room = node.size().1.max(tall(&node.inside));
        nodes.push(node);
    }
    nodes
}

/// A light shade of a colour.
fn tint(color: &str) -> String {
    let part = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).unwrap_or(255);
    let light = |part: u8| 255 - (255 - part) / 7;
    let [r, g, b] = [1, 3, 5].map(part).map(light);
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Mindmap {
    pub fn parse(text: &str) -> Result<Self> {
        // A number alone may belong to the text: "3 ngày".
        static NUMBERS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(?:\d+(?:\.\d+)+\.?|\d+\.)\s").unwrap());
        let (subject, parts) = outline(text, &NUMBERS, |line, depth, before| {
            if depth > before + 1 {
                return Err(format!("\"{line}\" thiếu ý cấp trên của nó. {FORMS}."));
            }
            if depth > DEEPEST {
                return Err(format!(
                    "\"{line}\" sâu quá {DEEPEST} cấp. Tách nhánh đó thành một mind map riêng."
                ));
            }
            Ok(())
        })?;
        if parts.is_empty() {
            return Err(format!("Mind map chưa có ý nào. {FORMS}."));
        }
        if parts.len() > MOST {
            return Err(format!(
                "Mind map có {} ý, quá nhiều để đọc được trên một trang. Mỗi nhánh lớn một mind map.",
                parts.len()
            ));
        }
        Ok(Self { subject, parts })
    }

    fn branches(&self) -> Vec<Node> {
        grow(&mut self.parts.iter(), 1)
    }

    /// Draws the first branches to the right of the subject and the others to its left.
    fn around(&self, right: usize) -> Picture {
        let mut branches = self.branches();
        let mut others = branches.split_off(right);
        // Around the clock: the last one stands above, beside the first.
        others.reverse();
        let subject = Label::new(ROOT, &self.subject, 150.0);
        let root = (subject.size.0 + 28.0, subject.size.1 + 18.0);
        let reach = |nodes: &[Node]| {
            let reach = nodes.iter().map(Node::reach).fold(0.0, f32::max);
            if reach > 0.0 { reach + ACROSS } else { 0.0 }
        };
        let (before, after) = (reach(&others), reach(&branches));
        let height = tall(&branches).max(tall(&others)).max(root.1);
        let width = before + root.0 + after;
        let middle = (MARGIN + before + root.0 / 2.0, MARGIN + height / 2.0);
        let mut canvas = Canvas::default();
        let mut at = 0;
        for (nodes, side) in [(&branches, 1.0), (&others, -1.0)] {
            let edge = (middle.0 + side * root.0 / 2.0, middle.1);
            let count = nodes.len();
            let colours: Vec<&str> = (0..count)
                .map(|index| {
                    // The order of the text, also where the branches go upwards.
                    let own = if side > 0.0 { index } else { count - 1 - index };
                    SERIES[(at + own) % SERIES.len()]
                })
                .collect();
            at += count;
            branch(&mut canvas, nodes, edge, side, &colours);
        }
        canvas.bar(
            (middle.0 - root.0 / 2.0, middle.1 - root.1 / 2.0),
            root,
            [8.0; 4],
            INK,
        );
        let top = middle.1 - (subject.lines.len() as f32 - 1.0) * 15.5 / 2.0;
        for (index, line) in subject.lines.iter().enumerate() {
            let place = (middle.0, top + index as f32 * 15.5);
            canvas.text(ROOT, line, place, "#ffffff");
        }
        canvas.finish(width + 2.0 * MARGIN, height + 2.0 * MARGIN)
    }
}

/// Draws thoughts around the height of the one they follow from.
fn branch(canvas: &mut Canvas, nodes: &[Node], from: (f32, f32), side: f32, colours: &[&str]) {
    let mut y = from.1 - tall(nodes) / 2.0;
    for (node, color) in nodes.iter().zip(colours) {
        let line = y + node.room / 2.0;
        y += node.room + gap(node.depth);
        let start = from.0 + side * ACROSS;
        let (width, height) = node.size();
        // Text without a frame keeps a little away from its line.
        let end = if node.depth == 1 {
            start
        } else {
            start - side * 4.0
        };
        let bend = (end - from.0) * 0.55;
        let thick = [2.4, 1.6, 1.2][node.depth.min(3) - 1];
        canvas.pull(
            &format!(
                "M{:.1} {:.1}C{:.1} {:.1} {:.1} {line:.1} {end:.1} {line:.1}",
                from.0,
                from.1,
                from.0 + bend,
                from.1,
                end - bend,
            ),
            color,
            thick,
        );
        let middle = start + side * width / 2.0;
        let font = match node.depth {
            1 => BRANCH,
            2 => TEXT,
            _ => SMALL,
        };
        if node.depth == 1 {
            let corner = (middle - width / 2.0, line - height / 2.0);
            canvas.bar(corner, (width, height), [6.0; 4], &tint(color));
            node.label.draw(canvas, font, (middle, line));
        } else {
            let top = line - (node.label.lines.len() as f32 - 1.0) * 15.5 / 2.0;
            for (index, text) in node.label.lines.iter().enumerate() {
                let place = (start, top + index as f32 * 15.5);
                if side > 0.0 {
                    canvas.write(font, text, place, INK);
                } else {
                    canvas.write_to(font, text, place, INK);
                }
            }
        }
        let edge = start + side * (width + if node.depth == 1 { 0.0 } else { 4.0 });
        let same = vec![*color; node.inside.len()];
        branch(canvas, &node.inside, (edge, line), side, &same);
    }
}

impl Drawn for Mindmap {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let branches = self.parts.iter().filter(|part| part.0 == 1).count();
        if branches > MANY_BRANCHES {
            problems.push(format!(
                "Mind map có {branches} nhánh chính, khó theo dõi. Gom lại còn tối đa {MANY_BRANCHES}"
            ));
        }
        for (index, (_, text)) in self.parts.iter().enumerate() {
            let long = text.split_whitespace().count();
            if long > 14 {
                problems.push(format!(
                    "Ý \"{text}\" của mind map dài {long} chữ. Mỗi ý chỉ vài chữ, giải thích để trong đoạn văn"
                ));
            }
            let known = &self.parts[..index];
            if known.last().is_some_and(|last| same(&last.1) == same(text)) {
                problems.push(format!("Ý \"{text}\" của mind map bị lặp lại"));
            }
        }
        problems
    }

    fn describe(&self) -> String {
        fn told(nodes: &[(usize, String)], depth: usize) -> String {
            let mut parts = Vec::new();
            let mut rest = nodes;
            while let Some((first, after)) = rest.split_first() {
                let count = after.iter().take_while(|part| part.0 > depth).count();
                let (inside, next) = after.split_at(count);
                parts.push(match inside {
                    [] => first.1.clone(),
                    _ if depth == 1 => format!("{}: {}", first.1, told(inside, depth + 1)),
                    _ => format!("{} ({})", first.1, told(inside, depth + 1)),
                });
                rest = next;
            }
            parts.join(if depth == 1 { ". " } else { ", " })
        }
        format!("Mind map về {}. {}", self.subject, told(&self.parts, 1))
    }

    /// In the shape in which the letters are the largest on a page.
    fn draw(&self) -> Picture {
        let branches = self.branches();
        let count = branches.len();
        let half = tall(&branches) / 2.0;
        let mut sum = 0.0;
        // As many on the right as make up half of the height.
        let right = branches
            .iter()
            .position(|node| {
                let middle = sum + node.room / 2.0;
                sum += node.room + gap(1);
                middle > half
            })
            .unwrap_or(count)
            .max(1);
        let size = |picture: &Picture| {
            let fits = (PAGE.0 / picture.width).min(PAGE.1 / picture.height);
            fits.min(1.0)
        };
        let both = self.around(right);
        if count < 3 || size(&both) < 0.98 {
            let one = self.around(count);
            if size(&one) > size(&both) + 0.02 || count < 3 {
                return one;
            }
        }
        both
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Phần mềm mượn sách\n- Bạn đọc\n  - Tìm sách\n  - Đặt trước\n    - Tối đa 3 ngày\n- Thủ thư\n  - Cho mượn\n- 3 ngày làm việc";

    #[test]
    fn thoughts_follow_from_each_other() {
        let map = Mindmap::parse(TEXT).unwrap();
        let depths: Vec<_> = map.parts.iter().map(|part| part.0).collect();
        assert_eq!(depths, [1, 2, 2, 3, 1, 2, 1]);
        assert_eq!(map.problems(), [""; 0]);
        assert_eq!(
            map.describe(),
            "Mind map về Phần mềm mượn sách. Bạn đọc: Tìm sách, Đặt trước (Tối đa 3 ngày). Thủ thư: Cho mượn. 3 ngày làm việc"
        );
        let numbered = Mindmap::parse("X\n1. A\n1.1 B\n1.2 C\n2. D").unwrap();
        let depths: Vec<_> = numbered.parts.iter().map(|part| part.0).collect();
        assert_eq!(depths, [1, 2, 2, 1]);
    }

    #[test]
    fn small_and_large_maps_fit_on_a_page() {
        let small = Mindmap::parse("X\n- A\n- B").unwrap().draw();
        assert!(small.width < 250.0 && small.height < 120.0);
        let mut text = String::from("Một chủ đề có tên khá dài");
        for branch in 0..7 {
            text += &format!("\n- Nhánh chính số {branch}");
            for part in 0..5 {
                text += &format!("\n  - Ý thứ {part} nói về một việc cần làm\n    - Chi tiết");
            }
        }
        let large = Mindmap::parse(&text).unwrap();
        let picture = large.draw();
        assert!(!picture.svg.contains("NaN"));
        assert!(
            picture.width < 950.0 && picture.height < 1350.0,
            "{} {}",
            picture.width,
            picture.height
        );
        assert_eq!(picture, large.draw());
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có ý nào"),
            ("X", "chưa có ý nào"),
            ("X\n1.1 A", "thiếu ý cấp trên"),
            (
                "X\n- A\n  - B\n    - C\n      - D\n        - E",
                "sâu quá 4 cấp",
            ),
        ] {
            let problem = Mindmap::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let long = "Một ý dài đến mức không còn là một ý nữa mà đã thành cả một đoạn văn";
        let problems = Mindmap::parse(&format!("X\n- {long}\n- {long}"))
            .unwrap()
            .problems();
        assert_eq!(problems.len(), 3, "{problems:?}");
    }
}
