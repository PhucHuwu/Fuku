//! What a system does, from the whole down to its parts.

use unicode_normalization::UnicodeNormalization as _;

use crate::{
    Drawn, Picture, Result,
    canvas::Canvas,
    lines::{Label, NAME, SMALL, TEXT, each, same},
};

const MOST: usize = 70;
const DEEPEST: usize = 3;
const MARGIN: f32 = 14.0;
const WIDE: f32 = 142.0;
const GAP: f32 = 14.0;
const INDENT: f32 = 14.0;
/// Groups next to each other.
const ACROSS: usize = 4;

const FORMS: &str = "Dòng đầu là tên hệ thống, bên dưới mỗi chức năng một dòng có số thứ tự, ví dụ \"1. Quản lý bạn đọc\", \"1.1 Đăng ký thẻ\", \"1.2 Gia hạn thẻ\", \"2. Mượn trả\"";

#[derive(Clone, Debug, PartialEq)]
pub struct Functions {
    system: String,
    /// How deep each one is, from 1, and its text.
    parts: Vec<(usize, String)>,
}

impl Functions {
    pub fn parse(text: &str) -> Result<Self> {
        let text: String = text.nfc().collect();
        // How far lines are moved in tells their depth when they have no numbers.
        let indents = text.lines().filter(|line| !line.trim().is_empty());
        let indents: Vec<usize> = indents
            .map(|line| {
                let space = line.chars().take_while(|char| char.is_whitespace());
                space.map(|char| if char == '\t' { 4 } else { 1 }).sum()
            })
            .collect();
        let mut system = String::new();
        let mut parts: Vec<(usize, String)> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        let mut at = 0;
        each(&text, |line| {
            let indent = indents.get(at).copied().unwrap_or_default();
            at += 1;
            if system.is_empty() {
                system = line.trim_end_matches(':').into();
                return Ok(());
            }
            while open.last().is_some_and(|last| *last >= indent) {
                open.pop();
            }
            open.push(indent);
            let number: String = line
                .chars()
                .take_while(|char| char.is_ascii_digit() || *char == '.')
                .collect();
            let numbers = number.split('.').filter(|part| !part.is_empty()).count();
            let depth = if numbers > 0 { numbers } else { open.len() };
            let before = parts.last().map_or(0, |last| last.0);
            if depth > before + 1 {
                return Err(format!(
                    "\"{line}\" thiếu chức năng cấp trên của nó. {FORMS}."
                ));
            }
            if depth > DEEPEST {
                return Err(format!(
                    "\"{line}\" sâu quá {DEEPEST} cấp. Chi tiết hơn thì để trong use case."
                ));
            }
            parts.push((depth, line.into()));
            Ok(())
        })?;
        if parts.is_empty() {
            return Err(format!("Sơ đồ chưa có chức năng nào. {FORMS}."));
        }
        if parts.len() > MOST {
            return Err(format!(
                "Sơ đồ có {} chức năng, quá nhiều để đọc được trên một trang. Hãy tách mỗi nhóm lớn một sơ đồ.",
                parts.len()
            ));
        }
        Ok(Self { system, parts })
    }

    /// The groups, each with its parts.
    fn groups(&self) -> Vec<&[(usize, String)]> {
        let mut groups = Vec::new();
        let mut start = 0;
        for index in 1..=self.parts.len() {
            if index == self.parts.len() || self.parts[index].0 == 1 {
                groups.push(&self.parts[start..index]);
                start = index;
            }
        }
        groups
    }
}

impl Drawn for Functions {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (index, (depth, text)) in self.parts.iter().enumerate() {
            let inside = self.parts[index + 1..]
                .iter()
                .take_while(|part| part.0 > *depth);
            if inside.filter(|part| part.0 == depth + 1).count() == 1 {
                problems.push(format!("\"{text}\" chỉ có một chức năng con. Gộp lại, hoặc bổ sung các chức năng còn thiếu"));
            }
            if self.parts[..index]
                .iter()
                .any(|(_, known)| same(known) == same(text))
            {
                problems.push(format!("Chức năng \"{text}\" bị lặp lại"));
            }
        }
        problems
    }

    fn describe(&self) -> String {
        let groups = self.groups().into_iter().map(|group| {
            let inside: Vec<_> = group[1..].iter().map(|(_, text)| &text[..]).collect();
            if inside.is_empty() {
                group[0].1.clone()
            } else {
                format!("{}: {}", group[0].1, inside.join(", "))
            }
        });
        let groups: Vec<_> = groups.collect();
        format!(
            "Functional decomposition diagram của {}. {}",
            self.system,
            groups.join(". ")
        )
    }

    fn draw(&self) -> Picture {
        let groups = self.groups();
        let count = groups.len();
        // As many next to each other as fit, spread evenly over the rows.
        let rows = count.div_ceil(ACROSS);
        let across = count.div_ceil(rows);
        let width = across as f32 * (WIDE + GAP) - GAP;
        let left = MARGIN + if rows > 1 { GAP } else { 0.0 };
        let mut canvas = Canvas::default();
        let root = Label::new(NAME, &self.system, 260.0);
        let high = root.size.1 + 20.0;
        let middle = left + width / 2.0;
        let mut y = MARGIN + high + 14.0;
        let trunk = left - GAP / 2.0 - 4.0;
        canvas.line(&[(middle, MARGIN + high), (middle, y)], false);
        for (row, groups) in groups.chunks(across).enumerate() {
            let columns = groups.len() as f32 * (WIDE + GAP) - GAP;
            let start = left + (width - columns) / 2.0 + WIDE / 2.0;
            let last = start + (groups.len() - 1) as f32 * (WIDE + GAP);
            let from = if rows > 1 { trunk } else { start.min(middle) };
            canvas.line(
                &[
                    (from, y),
                    (last.max(if row == 0 { middle } else { 0.0 }), y),
                ],
                false,
            );
            let heads: Vec<Label> = groups
                .iter()
                .map(|group| Label::new(NAME, &group[0].1, WIDE - 14.0))
                .collect();
            let head = heads
                .iter()
                .map(|head| head.size.1 + 16.0)
                .fold(0.0, f32::max);
            let mut bottom = y;
            for (column, group) in groups.iter().enumerate() {
                let x = start + column as f32 * (WIDE + GAP);
                let top = y + 14.0;
                canvas.line(&[(x, y), (x, top)], false);
                canvas.area((x, top + head / 2.0), (WIDE, head), 4.0, "#d5dce8", false);
                heads[column].draw(&mut canvas, NAME, (x, top + head / 2.0));
                let mut at = top + head;
                // Where the line down from each level starts.
                let mut spines = [at; DEEPEST + 1];
                for (depth, text) in &group[1..] {
                    let edge = x - WIDE / 2.0 + INDENT * (*depth as f32 - 1.0);
                    let wide = x + WIDE / 2.0 - edge;
                    let font = if *depth == 2 { TEXT } else { SMALL };
                    let label = Label::new(font, text, wide - 12.0);
                    let tall = label.size.1 + 9.0;
                    at += 7.0;
                    let line = at + tall / 2.0;
                    let spine = edge - INDENT / 2.0;
                    canvas.line(
                        &[(spine, spines[*depth - 1]), (spine, line), (edge, line)],
                        false,
                    );
                    spines[*depth - 1] = line;
                    let fill = if *depth == 2 { "#eef2f8" } else { "#ffffff" };
                    canvas.area((edge + wide / 2.0, line), (wide, tall), 3.0, fill, false);
                    label.draw(&mut canvas, font, (edge + wide / 2.0, line));
                    at += tall;
                    spines[*depth] = at;
                }
                bottom = bottom.max(at);
            }
            if row + 1 < rows {
                canvas.line(&[(trunk, y), (trunk, bottom + 18.0)], false);
                y = bottom + 18.0;
            } else {
                y = bottom;
            }
        }
        let size = (root.size.0 + 36.0, high);
        canvas.area((middle, MARGIN + high / 2.0), size, 4.0, "#c3cddd", false);
        root.draw(&mut canvas, NAME, (middle, MARGIN + high / 2.0));
        canvas.finish(left + width + MARGIN, y + MARGIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_comes_from_numbers_or_indents() {
        let numbered = Functions::parse("Thư viện\n1. Bạn đọc\n1.1 Đăng ký\n1.2 Gia hạn\n1.2.1 Tại quầy\n1.2.2 Qua mạng\n2. Mượn trả").unwrap();
        let depths: Vec<_> = numbered.parts.iter().map(|part| part.0).collect();
        assert_eq!(depths, [1, 2, 2, 3, 3, 1]);
        let indented =
            Functions::parse("Thư viện\n- Bạn đọc\n  - Đăng ký\n  - Gia hạn\n- Mượn trả").unwrap();
        let depths: Vec<_> = indented.parts.iter().map(|part| part.0).collect();
        assert_eq!(depths, [1, 2, 2, 1]);
        assert_eq!(indented.problems(), [""; 0]);
        assert!(
            indented
                .describe()
                .contains("Bạn đọc: Đăng ký, Gia hạn. Mượn trả")
        );
        assert_eq!(numbered.draw(), numbered.draw());
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có chức năng nào"),
            ("Thư viện", "chưa có chức năng nào"),
            (
                "Thư viện\n1.1 A",
                "Dòng 2: \"1.1 A\" thiếu chức năng cấp trên",
            ),
            ("X\n1. A\n1.1 B\n1.1.1 C\n1.1.1.1 D", "sâu quá 3 cấp"),
        ] {
            let problem = Functions::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let problems = Functions::parse("X\n1. A\n1.1 B\n2. C\n2. C")
            .unwrap()
            .problems();
        assert!(
            problems.len() == 2 && problems[0].contains("chỉ có một"),
            "{problems:?}"
        );
    }
}
