//! Things sorted into fields: by how likely and how bad, how useful and how hard, or simply by group.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, INK, LINE, Point},
    lines::{Label, SMALL, STEP, each, same},
    text::Font,
};

const MOST: usize = 60;
const MOST_LEVELS: usize = 5;
const MOST_GROUPS: usize = 6;
/// More in one field are hard to take in at once.
const MANY: usize = 8;

const WIDE: f32 = 600.0;
const MARGIN: f32 = 14.0;
/// Between fields.
const GAP: f32 = 3.0;
const PAD: f32 = 9.0;
const BOLD: Font = Font::new(12.0, true);
const TITLE: Font = Font::new(13.0, true);

const PLAIN: &str = "#f2f4f7";
const BRIGHT: &str = "#dfecfc";
/// From a small risk to one that cannot be taken.
const RISKS: [(&str, &str); 4] = [
    ("Thấp", "#dff2e3"),
    ("Trung bình", "#fdf0c4"),
    ("Cao", "#fbd9bd"),
    ("Rất cao", "#f5bfb9"),
];
/// Words for the four fields of a SWOT analysis, and their colours.
const SWOT: [(&[&str], &str); 4] = [
    (&["điểm mạnh", "strengths", "strength"], "#dff2e3"),
    (&["điểm yếu", "weaknesses", "weakness"], "#fbe1de"),
    (&["cơ hội", "opportunities", "opportunity"], BRIGHT),
    (
        &["thách thức", "nguy cơ", "đe dọa", "threats", "threat"],
        "#fdf0c4",
    ),
];

const KINDS: &str = "rủi ro, ưu tiên, stakeholder, SWOT";
const FORMS: &str = "Khai \"Kiểu: rủi ro\" (hoặc ưu tiên, stakeholder, SWOT), rồi mỗi dòng \"Tên: mức dọc | mức ngang\", ví dụ \"R-01 Thủ thư chưa quen máy: Cao | Thấp\"";

static ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-Z]{1,6}(?:[-_.]?[A-Z0-9]+)*?[-_.]?\d+(?:\.\d+)*)\b[\s:.–-]*(.*)$").unwrap()
});

#[derive(Clone, Debug, PartialEq)]
struct Axis {
    name: String,
    /// From low to high.
    levels: Vec<String>,
}

impl Axis {
    fn new(name: &str, levels: &[&str]) -> Self {
        Self {
            name: name.into(),
            levels: levels.iter().map(|level| level.to_string()).collect(),
        }
    }

    /// Which level a text names, with or without the name of the axis before it.
    fn level(&self, text: &str) -> Result<usize> {
        let asked = same(text);
        let own = same(&self.name);
        let asked = asked.strip_prefix(&own[..]).unwrap_or(&asked).trim();
        let found = self.levels.iter().position(|level| same(level) == asked);
        let number = asked.parse::<usize>().ok();
        let number = number.filter(|number| (1..=self.levels.len()).contains(number));
        found.or(number.map(|number| number - 1)).ok_or_else(|| {
            format!(
                "\"{}\" không phải là mức của \"{}\". Dùng một trong: {}.",
                text.trim(),
                self.name,
                self.levels.join(", ")
            )
        })
    }
}

/// The levels upwards and across.
type Field = (usize, usize);

#[derive(Clone, Debug, PartialEq)]
enum Body {
    /// Sorted by two things.
    Levels {
        risk: bool,
        up: Axis,
        across: Axis,
        names: Vec<(Field, String)>,
        items: Vec<(String, Field)>,
    },
    /// Sorted by group.
    Groups(Vec<(String, Vec<String>)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    title: String,
    body: Body,
}

/// A grid that people know: its title, both axes and the names of its fields.
type Known = (&'static str, Axis, Axis, Vec<(Field, &'static str)>);

fn known(kind: &str) -> Option<Known> {
    let two = ["Thấp", "Cao"];
    Some(match kind {
        "rủi ro" | "risk" => {
            let three = ["Thấp", "Trung bình", "Cao"];
            let up = Axis::new("Khả năng xảy ra", &three);
            (
                "Ma trận rủi ro",
                up,
                Axis::new("Ảnh hưởng", &three),
                Vec::new(),
            )
        }
        "ưu tiên" | "priority" => (
            "Ma trận ưu tiên",
            Axis::new("Giá trị", &two),
            Axis::new("Công sức", &two),
            vec![
                ((1, 0), "Làm ngay"),
                ((1, 1), "Lên kế hoạch"),
                ((0, 0), "Làm khi rảnh"),
                ((0, 1), "Để sau"),
            ],
        ),
        "stakeholder" | "các bên liên quan" => (
            "Ma trận stakeholder",
            Axis::new("Quyền lực", &two),
            Axis::new("Mức quan tâm", &two),
            vec![
                ((1, 1), "Quản lý sát sao"),
                ((1, 0), "Giữ hài lòng"),
                ((0, 1), "Cập nhật thường xuyên"),
                ((0, 0), "Theo dõi"),
            ],
        ),
        _ => return None,
    })
}

impl Grid {
    pub fn parse(text: &str) -> Result<Self> {
        // The marks of a list tell what belongs to a group.
        let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        let marked: Vec<bool> = lines
            .map(|line| line.starts_with(['-', '*', '•']) && line.contains(' '))
            .collect();
        let mut kind = None;
        let mut axes: Vec<(bool, Axis)> = Vec::new();
        let mut names: Vec<(String, String)> = Vec::new();
        let mut rows: Vec<(bool, String)> = Vec::new();
        let mut at = 0;
        each(text, |line| {
            let marked = marked.get(at).copied().unwrap_or_default();
            at += 1;
            let line = line.replace("**", "");
            let (key, value) = line.split_once(':').unwrap_or((&line, ""));
            let (key, value) = (same(key), value.trim());
            match &key[..] {
                "kiểu" => {
                    let asked = same(value);
                    if asked != "swot" && known(&asked).is_none() {
                        return Err(format!(
                            "Không có kiểu \"{value}\". Dùng một trong: {KINDS}, hoặc khai \"Dọc:\" và \"Ngang:\"."
                        ));
                    }
                    kind = Some(asked);
                }
                "dọc" | "ngang" => {
                    let (name, levels) = value.split_once('=').unwrap_or((value, "Thấp | Cao"));
                    let levels: Vec<String> = levels
                        .split('|')
                        .map(|level| level.trim().to_string())
                        .filter(|level| !level.is_empty())
                        .collect();
                    if name.trim().is_empty() || !(2..=MOST_LEVELS).contains(&levels.len()) {
                        return Err(format!(
                            "Viết trục theo dạng \"Dọc: Khả năng = Thấp | Trung bình | Cao\", từ thấp đến cao, 2 đến {MOST_LEVELS} mức."
                        ));
                    }
                    axes.push((
                        key == "dọc",
                        Axis {
                            name: name.trim().into(),
                            levels,
                        },
                    ));
                }
                _ => match key.strip_prefix("ô ") {
                    Some(field) if !value.is_empty() => names.push((field.into(), value.into())),
                    _ => rows.push((marked, line.trim().into())),
                },
            }
            Ok(())
        })?;
        if rows.len() > MOST {
            return Err(format!(
                "Ma trận có {} dòng, quá nhiều để đọc được trên một trang. Chỉ đưa những mục đáng nói.",
                rows.len()
            ));
        }
        let sorted = kind.as_deref().is_some_and(|kind| kind != "swot") || !axes.is_empty();
        if sorted {
            Self::by_levels(kind.as_deref(), axes, &names, &rows)
        } else {
            Self::by_group(kind.is_some(), rows)
        }
    }

    /// The names of both axes, the one upwards first, and their levels.
    pub fn axes(&self) -> Option<[(&str, &[String]); 2]> {
        match &self.body {
            Body::Levels { up, across, .. } => {
                Some([up, across].map(|axis| (&axis.name[..], &axis.levels[..])))
            }
            Body::Groups(_) => None,
        }
    }

    /// Each thing and its levels in the order of the axes.
    pub fn items(&self) -> Vec<(&str, [usize; 2])> {
        match &self.body {
            Body::Levels { items, .. } => {
                let items = items.iter();
                items.map(|(name, at)| (&name[..], [at.0, at.1])).collect()
            }
            Body::Groups(_) => Vec::new(),
        }
    }

    fn by_levels(
        kind: Option<&str>,
        axes: Vec<(bool, Axis)>,
        names: &[(String, String)],
        rows: &[(bool, String)],
    ) -> Result<Self> {
        let base = kind.and_then(known);
        let own = |up: bool| axes.iter().rev().find(|axis| axis.0 == up);
        let own = |up: bool| own(up).map(|axis| axis.1.clone());
        let (title, up, across, mut fields) = match base {
            Some((title, up, across, fields)) => (
                title,
                own(true).unwrap_or(up),
                own(false).unwrap_or(across),
                fields,
            ),
            None => {
                let missing = "Ma trận cần đủ hai trục: \"Dọc: tên = Thấp | Cao\" và \"Ngang: tên = Thấp | Cao\".";
                (
                    "Ma trận",
                    own(true).ok_or(missing)?,
                    own(false).ok_or(missing)?,
                    Vec::new(),
                )
            }
        };
        // The usual names only fit the usual levels.
        if up.levels.len() != 2 || across.levels.len() != 2 {
            fields.clear();
        }
        let field = |text: &str| -> Result<Field> {
            let (one, other) = text.split_once('|').ok_or_else(|| {
                format!(
                    "\"{}\" thiếu mức. Viết \"{} | {}\", ví dụ \"{} | {}\".",
                    text.trim(),
                    up.name,
                    across.name,
                    up.levels[up.levels.len() - 1],
                    across.levels[0]
                )
            })?;
            Ok((up.level(one)?, across.level(other)?))
        };
        let mut fields: Vec<(Field, String)> = fields
            .into_iter()
            .map(|(at, name)| (at, name.into()))
            .collect();
        for (at, name) in names {
            let at = field(at)?;
            fields.retain(|known| known.0 != at);
            fields.push((at, name.clone()));
        }
        let mut items = Vec::new();
        for (_, row) in rows {
            let missing = || format!("\"{row}\" chưa ghi mức. {FORMS}.");
            let (name, levels) = row.rsplit_once(':').ok_or_else(missing)?;
            items.push((name.trim().to_string(), field(levels)?));
        }
        if items.is_empty() {
            return Err(format!("Ma trận chưa có mục nào. {FORMS}."));
        }
        Ok(Self {
            title: title.into(),
            body: Body::Levels {
                risk: title == "Ma trận rủi ro",
                up,
                across,
                names: fields,
                items,
            },
        })
    }

    fn by_group(swot: bool, rows: Vec<(bool, String)>) -> Result<Self> {
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for (marked, row) in rows {
            if marked && let Some(group) = groups.last_mut() {
                group.1.push(row);
                continue;
            }
            let (name, items) = row.split_once(':').unwrap_or((&row, ""));
            let items = items.split('|').map(|item| item.trim().to_string());
            let items = items.filter(|item| !item.is_empty()).collect();
            groups.push((name.trim().into(), items));
        }
        if groups.iter().all(|group| group.1.is_empty()) {
            return Err(if swot {
                "SWOT chưa có ý nào. Viết tên nhóm (Điểm mạnh, Điểm yếu, Cơ hội, Thách thức) trên một dòng, các ý bên dưới bắt đầu bằng \"- \".".into()
            } else {
                format!("Ma trận chưa có mục nào. {FORMS}.")
            });
        }
        if groups.len() > MOST_GROUPS {
            return Err(format!(
                "Ma trận có {} nhóm, nhiều nhất là {MOST_GROUPS}. Các ý trong nhóm phải bắt đầu bằng \"- \".",
                groups.len()
            ));
        }
        let title = if swot {
            "Phân tích SWOT"
        } else {
            "Ma trận"
        };
        Ok(Self {
            title: title.into(),
            body: Body::Groups(groups),
        })
    }
}

/// How bad a field is, from 0 to 3.
fn risk((up, across): Field, (rows, columns): Field) -> usize {
    let share = (up + across) as f32 / (rows + columns - 2) as f32;
    match share {
        share if share < 0.3 => 0,
        share if share < 0.55 => 1,
        share if share < 0.8 => 2,
        _ => 3,
    }
}

/// What stands in a field: its name and its items, each with a dot.
struct Content {
    title: Label,
    items: Vec<Label>,
    /// The part of each item that is its id.
    ids: Vec<Option<String>>,
}

impl Content {
    fn new(title: &str, items: &[String], width: f32) -> Self {
        let ids = items
            .iter()
            .map(|item| ID.captures(item).map(|found| found[1].to_string()));
        Self {
            title: Label::new(TITLE, title, width - 2.0 * PAD),
            items: items
                .iter()
                .map(|item| Label::new(SMALL, item, width - 2.0 * PAD - 11.0))
                .collect(),
            ids: ids.collect(),
        }
    }

    fn height(&self) -> f32 {
        let title = if self.title.lines.is_empty() {
            0.0
        } else {
            self.title.size.1 + 4.0
        };
        let items: f32 = self.items.iter().map(|item| item.size.1 + 3.0).sum();
        title + items + 2.0 * PAD
    }

    fn draw(&self, canvas: &mut Canvas, (x, y): Point) {
        let mut line = y + PAD + STEP / 2.0;
        for text in &self.title.lines {
            canvas.write(TITLE, text, (x + PAD, line), INK);
            line += STEP;
        }
        if !self.title.lines.is_empty() {
            line += 4.0;
        }
        for (item, id) in self.items.iter().zip(&self.ids) {
            canvas.badge((x + PAD + 2.5, line), 1.8, LINE);
            for (index, text) in item.lines.iter().enumerate() {
                let mut start = x + PAD + 11.0;
                let mut rest = &text[..];
                if index == 0
                    && let Some(id) = id
                    && let Some(after) = text.strip_prefix(&id[..])
                {
                    canvas.write(BOLD, id, (start, line), INK);
                    start += BOLD.width(id);
                    rest = after;
                }
                canvas.write(SMALL, rest, (start, line), INK);
                line += STEP;
            }
            line += 3.0;
        }
    }
}

impl Drawn for Grid {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let full = |name: &str, count: usize| {
            format!("Ô \"{name}\" của ma trận có {count} mục, khó đọc. Chỉ giữ những mục đáng nói")
        };
        let mut all: Vec<&String> = Vec::new();
        match &self.body {
            Body::Levels {
                up, across, items, ..
            } => {
                for row in 0..up.levels.len() {
                    for column in 0..across.levels.len() {
                        let count = items.iter().filter(|item| item.1 == (row, column)).count();
                        if count > MANY {
                            let name = format!("{} | {}", up.levels[row], across.levels[column]);
                            problems.push(full(&name, count));
                        }
                    }
                }
                if items.len() > 2 && items.iter().all(|item| item.1 == items[0].1) {
                    problems.push(
                        "Mọi mục của ma trận nằm chung một ô nên không cho thấy gì. Đánh giá lại từng mục"
                            .into(),
                    );
                }
                all.extend(items.iter().map(|item| &item.0));
            }
            Body::Groups(groups) => {
                for (name, items) in groups {
                    if items.is_empty() {
                        problems.push(format!("Nhóm \"{name}\" của ma trận còn trống"));
                    }
                    if items.len() > MANY {
                        problems.push(full(name, items.len()));
                    }
                    all.extend(items);
                }
            }
        }
        for (index, name) in all.iter().enumerate() {
            if all[..index].iter().any(|known| same(known) == same(name)) {
                problems.push(format!("Ma trận có hai mục \"{name}\""));
            }
        }
        problems
    }

    fn describe(&self) -> String {
        let told: Vec<String> = match &self.body {
            Body::Levels {
                up, across, items, ..
            } => {
                let one = |(name, at): &(String, Field)| {
                    let (first, second) = (&up.levels[at.0], &across.levels[at.1]);
                    format!(
                        "{name}: {} {}, {} {}",
                        up.name.to_lowercase(),
                        first.to_lowercase(),
                        across.name.to_lowercase(),
                        second.to_lowercase()
                    )
                };
                items.iter().map(one).collect()
            }
            Body::Groups(groups) => {
                let one =
                    |(name, items): &(String, Vec<String>)| format!("{name}: {}", items.join(", "));
                groups.iter().map(one).collect()
            }
        };
        format!("{}. {}", self.title, told.join(". "))
    }

    fn draw(&self) -> Picture {
        match &self.body {
            Body::Levels {
                risk,
                up,
                across,
                names,
                items,
            } => levels(*risk, up, across, names, items),
            Body::Groups(groups) => by_groups(groups),
        }
    }
}

fn levels(
    risky: bool,
    up: &Axis,
    across: &Axis,
    names: &[(Field, String)],
    items: &[(String, Field)],
) -> Picture {
    let (rows, columns) = (up.levels.len(), across.levels.len());
    let sides: Vec<Label> = up
        .levels
        .iter()
        .map(|level| Label::new(SMALL, level, 78.0))
        .collect();
    let side = sides.iter().map(|side| side.size.0).fold(0.0, f32::max) + 8.0;
    // The name of the axis stands upright beside its levels.
    let left = MARGIN + STEP + 6.0 + side;
    let width = (MARGIN + WIDE - left - GAP * (columns as f32 - 1.0)) / columns as f32;
    // Narrow fields only have room for ids. The names follow below.
    let ids = items.iter().map(|item| ID.captures(&item.0));
    let ids: Option<Vec<_>> = ids.collect();
    let short = columns > 3 && ids.is_some();
    let content = |row: usize, column: usize| {
        let name = names.iter().find(|name| name.0 == (row, column));
        let name = name.map_or("", |name| &name.1[..]);
        let inside = items.iter().filter(|item| item.1 == (row, column));
        let inside: Vec<String> = inside
            .map(|item| match ID.captures(&item.0) {
                Some(found) if short => found[1].to_string(),
                _ => item.0.clone(),
            })
            .collect();
        Content::new(name, &inside, width)
    };
    let fields: Vec<Vec<Content>> = (0..rows)
        .map(|row| (0..columns).map(|column| content(row, column)).collect())
        .collect();
    let least = match rows {
        2 => 96.0,
        3 => 62.0,
        _ => 46.0,
    };
    let height = |row: usize| {
        let inside = fields[row].iter().map(Content::height);
        inside.fold(least, f32::max)
    };
    let mut canvas = Canvas::default();
    let mut y = MARGIN;
    // The highest level stands on top.
    for row in (0..rows).rev() {
        let high = height(row);
        let middle = y + high / 2.0;
        let above = middle - (sides[row].lines.len() as f32 - 1.0) * STEP / 2.0;
        for (index, line) in sides[row].lines.iter().enumerate() {
            let place = (left - 8.0, above + index as f32 * STEP);
            canvas.write_to(SMALL, line, place, INK);
        }
        for (column, content) in fields[row].iter().enumerate() {
            let x = left + column as f32 * (width + GAP);
            let best = names.first().is_some_and(|name| name.0 == (row, column));
            let color = match risky {
                true => RISKS[risk((row, column), (rows, columns))].1,
                false if best => BRIGHT,
                false => PLAIN,
            };
            canvas.bar((x, y), (width, high), [4.0; 4], color);
            content.draw(&mut canvas, (x, y));
        }
        y += high + GAP;
    }
    let bottom = y - GAP;
    canvas.upright(
        SMALL,
        &up.name,
        (MARGIN + STEP / 2.0, (MARGIN + bottom) / 2.0),
        LINE,
    );
    let below: Vec<Label> = across
        .levels
        .iter()
        .map(|level| Label::new(SMALL, level, width - 6.0))
        .collect();
    let deep = below.iter().map(|name| name.size.1).fold(0.0, f32::max);
    for (column, name) in below.iter().enumerate() {
        let x = left + column as f32 * (width + GAP) + width / 2.0;
        name.draw(&mut canvas, SMALL, (x, bottom + 6.0 + deep / 2.0));
    }
    let mut end = bottom + 6.0 + deep + 4.0;
    let middle = (left + MARGIN + WIDE) / 2.0;
    canvas.text(SMALL, &across.name, (middle, end + STEP / 2.0), LINE);
    end += STEP;
    if risky {
        end += 10.0;
        let mut x = left;
        for (name, color) in RISKS {
            canvas.bar((x, end), (12.0, 12.0), [2.0; 4], color);
            let text = format!("Rủi ro {}", name.to_lowercase());
            canvas.write(SMALL, &text, (x + 18.0, end + 6.0), INK);
            x += 38.0 + SMALL.width(&text);
        }
        end += 12.0;
    }
    if short {
        end += 10.0;
        let half = (WIDE - 20.0) / 2.0;
        let list: Vec<Label> = items
            .iter()
            .map(|item| Label::new(SMALL, &item.0, half))
            .collect();
        // In two columns, read downwards.
        let rows = list.len().div_ceil(2);
        let mut deepest = end;
        for (column, part) in list.chunks(rows).enumerate() {
            let x = MARGIN + column as f32 * (half + 20.0);
            let mut line = end + STEP / 2.0;
            for name in part {
                for text in &name.lines {
                    canvas.write(SMALL, text, (x, line), INK);
                    line += STEP;
                }
                line += 3.0;
            }
            deepest = deepest.max(line - STEP / 2.0 - 3.0);
        }
        end = deepest;
    }
    canvas.finish(WIDE + 2.0 * MARGIN, end + MARGIN)
}

/// Groups beside and below each other, two in a row.
fn by_groups(groups: &[(String, Vec<String>)]) -> Picture {
    let across = if groups.len() == 3 {
        3
    } else {
        groups.len().min(2)
    };
    let width = (WIDE - GAP * (across as f32 - 1.0)) / across as f32;
    let mut canvas = Canvas::default();
    let mut y = MARGIN;
    for row in groups.chunks(across) {
        let fields: Vec<Content> = row
            .iter()
            .map(|(name, items)| Content::new(name, items, width))
            .collect();
        let high = fields.iter().map(Content::height).fold(70.0, f32::max);
        for (column, (field, (name, _))) in fields.iter().zip(row).enumerate() {
            let x = MARGIN + column as f32 * (width + GAP);
            let name = same(name);
            let own = SWOT.iter().find(|(words, _)| {
                name.split(['(', ')', '/'])
                    .any(|part| words.contains(&part.trim()))
            });
            let color = own.map_or(PLAIN, |own| own.1);
            canvas.bar((x, y), (width, high), [4.0; 4], color);
            field.draw(&mut canvas, (x, y));
        }
        y += high + GAP;
    }
    canvas.finish(WIDE + 2.0 * MARGIN, y - GAP + MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_sorted_by_two_levels() {
        let grid = Grid::parse(
            "Kiểu: rủi ro\n- R-01 Thủ thư chưa quen máy: Cao | Trung bình\n- R-02 Mất điện: 1 | Ảnh hưởng cao",
        )
        .unwrap();
        assert_eq!(grid.problems(), [""; 0]);
        assert_eq!(
            grid.describe(),
            "Ma trận rủi ro. R-01 Thủ thư chưa quen máy: khả năng xảy ra cao, ảnh hưởng trung bình. R-02 Mất điện: khả năng xảy ra thấp, ảnh hưởng cao"
        );
        let own = Grid::parse("Dọc: Lợi ích = Ít | Nhiều\nNgang: Chi phí = Rẻ | Vừa | Đắt\nÔ Nhiều | Rẻ: Chọn ngay\nQuét mã: Nhiều | Rẻ").unwrap();
        let Body::Levels { names, items, .. } = &own.body else {
            panic!("sorted by levels");
        };
        assert_eq!(names, &[((1, 0), "Chọn ngay".to_string())]);
        assert_eq!(items, &[("Quét mã".to_string(), (1, 0))]);
        assert_eq!(own.draw(), own.draw());
    }

    #[test]
    fn risks_grow_with_both_levels() {
        assert_eq!(
            [(0, 0), (0, 1), (1, 1), (1, 2), (2, 2)].map(|at| risk(at, (3, 3))),
            [0, 0, 1, 2, 3]
        );
        assert_eq!(
            [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4)].map(|at| risk(at, (5, 5))),
            [0, 0, 1, 2, 3]
        );
    }

    #[test]
    fn groups_may_be_written_as_lists_or_in_one_line() {
        let list =
            "Kiểu: SWOT\nĐiểm mạnh\n- Kho sách lớn\n- Thủ thư nhiệt tình\nĐiểm yếu:\n- Ghi sổ tay";
        let line = "Kiểu: SWOT\nĐiểm mạnh: Kho sách lớn | Thủ thư nhiệt tình\nĐiểm yếu: Ghi sổ tay";
        let list = Grid::parse(list).unwrap();
        assert_eq!(list, Grid::parse(line).unwrap());
        assert_eq!(
            list.describe(),
            "Phân tích SWOT. Điểm mạnh: Kho sách lớn, Thủ thư nhiệt tình. Điểm yếu: Ghi sổ tay"
        );
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("", "chưa có mục nào"),
            ("Kiểu: rủi ro", "chưa có mục nào"),
            ("Kiểu: SWOT\nĐiểm mạnh", "SWOT chưa có ý nào"),
            ("Kiểu: vòng\nA: Cao | Cao", "Không có kiểu \"vòng\""),
            ("Kiểu: rủi ro\nA", "chưa ghi mức"),
            ("Kiểu: rủi ro\nA: Cao", "thiếu mức"),
            (
                "Kiểu: rủi ro\nA: Vừa | Cao",
                "không phải là mức của \"Khả năng xảy ra\"",
            ),
            ("Dọc: Giá trị\nA: Cao | Cao", "cần đủ hai trục"),
            ("Dọc: Giá trị = Cao\nNgang: X\nA: Cao | Cao", "2 đến 5 mức"),
        ] {
            let problem = Grid::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let problems = Grid::parse("Kiểu: rủi ro\nA: Cao | Cao\nB: Cao | Cao\na: Cao | Cao")
            .unwrap()
            .problems();
        assert!(
            problems.len() == 2
                && problems[0].contains("chung một ô")
                && problems[1].contains("hai mục"),
            "{problems:?}"
        );
        let empty = Grid::parse("Kiểu: SWOT\nCơ hội\n- A\nThách thức")
            .unwrap()
            .problems();
        assert!(empty[0].contains("\"Thách thức\" của ma trận còn trống"));
    }
}
