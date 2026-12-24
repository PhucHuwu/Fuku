//! Boxes with lines of text in them, and how they are related: entities, classes and machines.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, End, INK, LINE},
    flowchart::ARROW,
    graph::{Edge, place},
    lines::{Label, NAME, SMALL, STEP, TEXT, each, same},
};

const MOST: usize = 24;
const MANY: usize = 12;
const MOST_ROWS: usize = 30;
const MARGIN: f32 = 14.0;
const HEAD: f32 = 26.0;
const ROW: f32 = 18.0;
const DEEP: f32 = 10.0;
const WIDEST: f32 = 250.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Entities,
    Classes,
    Deployment,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
    sort: Sort,
    tables: Vec<Table>,
    relations: Vec<Relation>,
}

#[derive(Clone, Debug, PartialEq)]
struct Table {
    name: String,
    rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    /// PK, FK or UK.
    mark: String,
    text: String,
    /// What follows the colon.
    kind: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Relation {
    from: usize,
    to: usize,
    label: String,
    /// How many, at both ends.
    counts: [String; 2],
    ends: [End; 2],
    dashed: bool,
    /// How it was written.
    verb: String,
}

static NAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[([^\[\]]+)\]$").unwrap());
static COUNTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(.+?)\s+(?:(chứa|gộp)\s+)?(\d+|[nm*]|\d+\.\.(?:\d+|[nm*]))\s*[-–]\s*(\d+|[nm*]|\d+\.\.(?:\d+|[nm*]))\s+(.+)$",
    )
    .unwrap()
});
static VERB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(.+?)\s+(kế thừa|chứa|gộp|dùng)\s+(.+)$").unwrap());
static MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:PK|FK|UK)(?:\s*[,/]\s*(?:PK|FK|UK))*)\s+(.+)$").unwrap());
static MARK_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.+?)\s*[,(\[]\s*((?:PK|FK|UK)(?:\s*[,/]\s*(?:PK|FK|UK))*)\s*[)\]]?$").unwrap()
});

impl Relation {
    fn inherits(&self) -> bool {
        self.verb == "kế thừa"
    }
}

impl Sort {
    /// What one box is called.
    pub fn thing(self) -> &'static str {
        match self {
            Self::Entities => "thực thể",
            Self::Classes => "lớp",
            Self::Deployment => "nút",
        }
    }

    fn forms(self) -> &'static str {
        match self {
            Self::Entities => {
                "Mỗi thực thể mở đầu bằng một dòng \"[Khách hàng]\", bên dưới mỗi thuộc tính một dòng \"PK mã_khách: chuỗi\", \"FK mã_loại: số\", \"họ tên: chuỗi\". Quan hệ viết \"Khách hàng 1 - n Đơn hàng: đặt\""
            }
            Self::Classes => {
                "Mỗi lớp mở đầu bằng một dòng \"[Đơn hàng]\", bên dưới là thuộc tính \"mã: chuỗi\" và hành động \"tính tổng(): số\". Quan hệ viết \"Khách hàng 1 - n Đơn hàng: đặt\", \"Đơn hàng chứa 1 - n Dòng hàng\", \"Nhóm gộp 1 - n Người dùng\", \"Thủ thư kế thừa Nhân viên\", \"Đơn hàng dùng Bảng giá\""
            }
            Self::Deployment => {
                "Mỗi máy hoặc môi trường mở đầu bằng một dòng \"[Máy chủ ứng dụng]\", bên dưới mỗi thành phần chạy trên đó một dòng. Kết nối viết \"Trình duyệt -> Máy chủ ứng dụng: HTTPS\""
            }
        }
    }
}

fn end(count: &str) -> End {
    let most = count.ends_with(['n', 'N', 'm', 'M', '*'])
        || count
            .rsplit("..")
            .next()
            .is_some_and(|last| last.parse::<u32>().is_ok_and(|last| last > 1));
    let least = match count.split_once("..") {
        Some(("0", _)) => Some(false),
        Some(_) => Some(true),
        None if most => None,
        None => Some(true),
    };
    End::Count { least, most }
}

impl Tables {
    pub fn parse(sort: Sort, text: &str) -> Result<Self> {
        let mut found = Self {
            sort,
            tables: Vec::new(),
            relations: Vec::new(),
        };
        // Relations may stand before what they are about.
        each(text, |line| {
            if let Some(name) = NAMED.captures(line) {
                let name = name[1].trim();
                if found.find(name).is_some() {
                    return Err(format!("đã có {} \"{name}\" ở trên.", sort.thing()));
                }
                found.tables.push(Table {
                    name: name.into(),
                    rows: Vec::new(),
                });
            }
            Ok(())
        })?;
        let mut current = None;
        each(text, |line| {
            if let Some(name) = NAMED.captures(line) {
                current = found.find(&name[1]);
                return Ok(());
            }
            if let Some(relation) = found.relation(line)? {
                found.relations.push(relation);
                return Ok(());
            }
            let Some(current) = current else {
                return Err(format!("không hiểu được \"{line}\". {}.", sort.forms()));
            };
            let line = line.trim_start_matches(['+', '#']).trim();
            let (mark, line) = if sort != Sort::Entities {
                ("", line)
            } else if let Some(parts) = MARK.captures(line) {
                let [mark, rest] = parts.extract().1;
                (mark, rest)
            } else if let Some(parts) = MARK_AFTER.captures(line) {
                let [rest, mark] = parts.extract().1;
                (mark, rest)
            } else {
                ("", line)
            };
            // The colon of an action stands behind its brackets.
            let actions = sort == Sort::Classes;
            let colon = line.rfind(')').filter(|_| actions).unwrap_or(0);
            let colon = line[colon..].find(':').map(|at| at + colon);
            let (text, kind) = match colon.filter(|_| sort != Sort::Deployment) {
                Some(at) => (&line[..at], &line[at + 1..]),
                None => (line, ""),
            };
            found.tables[current].rows.push(Row {
                mark: mark
                    .split_whitespace()
                    .collect::<String>()
                    .replace('/', ","),
                text: text.trim().into(),
                kind: kind.trim().into(),
            });
            Ok(())
        })?;
        if found.tables.is_empty() {
            return Err(format!(
                "Sơ đồ chưa có {} nào. {}.",
                sort.thing(),
                sort.forms()
            ));
        }
        if found.tables.len() > MOST {
            return Err(format!(
                "Sơ đồ có {} {}, quá nhiều để đọc được trên một trang. Hãy tách theo nhóm, tối đa {MANY} mỗi sơ đồ.",
                found.tables.len(),
                sort.thing()
            ));
        }
        if let Some(table) = found
            .tables
            .iter()
            .find(|table| table.rows.len() > MOST_ROWS)
        {
            return Err(format!(
                "\"{}\" có {} dòng, quá dài. Chỉ giữ những dòng quan trọng, phần còn lại để trong bảng dữ liệu.",
                table.name,
                table.rows.len()
            ));
        }
        Ok(found)
    }

    fn find(&self, name: &str) -> Option<usize> {
        let name = same(name.trim().trim_start_matches('[').trim_end_matches(']'));
        self.tables
            .iter()
            .position(|table| same(&table.name) == name)
    }

    fn relation(&self, line: &str) -> Result<Option<Relation>> {
        let (path, label) = line.split_once(':').unwrap_or((line, ""));
        let path = path.trim();
        let plain = [End::Plain; 2];
        let none = [String::new(), String::new()];
        let whole = |verb: &str| match verb {
            "chứa" => End::Diamond(true),
            _ => End::Diamond(false),
        };
        let counted = COUNTED
            .captures(path)
            .filter(|_| self.sort != Sort::Deployment);
        let (from, to, counts, ends, verb) = if let Some(parts) = counted {
            let verb = parts
                .get(2)
                .map_or(String::new(), |verb| same(verb.as_str()));
            let counts = [parts[3].to_string(), parts[4].to_string()];
            let ends = match self.sort {
                Sort::Entities => [end(&counts[0]), end(&counts[1])],
                _ if !verb.is_empty() => [whole(&verb), End::Plain],
                _ => plain,
            };
            (
                parts[1].to_string(),
                parts[5].to_string(),
                counts,
                ends,
                verb,
            )
        } else if self.sort == Sort::Classes
            && let Some(parts) = VERB.captures(path)
        {
            let verb = same(&parts[2]);
            let ends = match &verb[..] {
                "kế thừa" => [End::Plain, End::Triangle],
                "dùng" => [End::Plain, End::Open],
                verb => [whole(verb), End::Plain],
            };
            (parts[1].to_string(), parts[3].to_string(), none, ends, verb)
        } else if self.sort != Sort::Entities && ARROW.is_match(path) {
            let both = path.contains('<') || path.contains('↔');
            let stops: Vec<_> = ARROW.split(path).collect();
            let &[from, to] = &stops[..] else {
                return Err("mỗi dòng chỉ ghi một kết nối, ví dụ \"A -> B: HTTPS\".".into());
            };
            let from = from.trim().trim_end_matches('<');
            let start = if both { End::Arrow } else { End::Plain };
            let tip = if self.sort == Sort::Classes {
                End::Open
            } else {
                End::Arrow
            };
            (from.into(), to.into(), none, [start, tip], String::new())
        } else {
            return Ok(None);
        };
        let find = |name: &str| {
            self.find(name).ok_or_else(|| {
                let known: Vec<_> = self.tables.iter().map(|table| &table.name[..]).collect();
                format!(
                    "chưa có {} \"{}\". Thêm dòng \"[{}]\", hoặc dùng một trong: {}.",
                    self.sort.thing(),
                    name.trim(),
                    name.trim(),
                    known.join(", ")
                )
            })
        };
        let (from, to) = (find(&from)?, find(&to)?);
        Ok(Some(Relation {
            from,
            to,
            label: label.trim().into(),
            counts,
            ends,
            dashed: verb == "dùng",
            verb,
        }))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.tables.iter().map(|table| &table.name[..])
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    /// The name and the fields of every box.
    pub fn fields(&self) -> impl Iterator<Item = (&str, Vec<&str>)> {
        self.tables.iter().map(|table| {
            let rows = table.rows.iter().map(|row| &row.text[..]);
            (&table.name[..], rows.collect())
        })
    }
}

impl Drawn for Tables {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let thing = self.sort.thing();
        for (index, table) in self.tables.iter().enumerate() {
            let name = &table.name;
            let used = |relation: &Relation| relation.from == index || relation.to == index;
            if self.tables.len() > 1 && !self.relations.iter().any(used) {
                problems.push(format!("\"{name}\" không nối với {thing} nào"));
            }
            if self.sort == Sort::Deployment {
                continue;
            }
            if table.rows.is_empty() {
                problems.push(format!("\"{name}\" chưa có thuộc tính nào"));
            } else if self.sort == Sort::Entities {
                if !table.rows.iter().any(|row| row.mark.contains("PK")) {
                    problems.push(format!("Thực thể \"{name}\" chưa có khóa chính (PK)"));
                }
                let foreign = table.rows.iter().any(|row| row.mark.contains("FK"));
                if foreign && !self.relations.iter().any(used) {
                    problems.push(format!(
                        "\"{name}\" có khóa ngoại (FK) nhưng chưa có quan hệ nào"
                    ));
                }
            }
        }
        for relation in &self.relations {
            let [from, to] = [relation.from, relation.to].map(|index| &self.tables[index].name);
            if self.sort == Sort::Deployment && relation.label.is_empty() {
                problems.push(format!(
                    "Kết nối \"{from} -> {to}\" chưa ghi giao thức hoặc nội dung trao đổi"
                ));
            }
            if self.sort == Sort::Entities && relation.label.is_empty() {
                problems.push(format!("Quan hệ giữa \"{from}\" và \"{to}\" chưa có tên"));
            }
        }
        if self.tables.len() > MANY {
            problems.push(format!(
                "Sơ đồ có {} {thing}, khó đọc. Nên tách theo nhóm, tối đa {MANY} mỗi sơ đồ",
                self.tables.len()
            ));
        }
        problems
    }

    fn describe(&self) -> String {
        let mut text = String::from(crate::title(match self.sort {
            Sort::Entities => "entities",
            Sort::Classes => "classes",
            Sort::Deployment => "deployment",
        }));
        for table in &self.tables {
            text.push_str(&format!(". {}", table.name));
            if !table.rows.is_empty() {
                let rows = table.rows.iter().map(|row| {
                    let mark = if row.mark.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", row.mark)
                    };
                    format!("{}{mark}", row.text)
                });
                text.push_str(&format!(": {}", rows.collect::<Vec<_>>().join(", ")));
            }
        }
        for relation in &self.relations {
            let [from, to] = [relation.from, relation.to].map(|index| &self.tables[index].name);
            let [least, most] = &relation.counts;
            let between = match (&relation.verb[..], &least[..]) {
                ("", "") => "→".into(),
                (verb, "") => verb.to_string(),
                ("", _) => format!("{least} - {most}"),
                (verb, _) => format!("{verb} {least} - {most}"),
            };
            text.push_str(&format!(". {from} {between} {to}"));
            if !relation.label.is_empty() {
                text.push_str(&format!(" ({})", relation.label));
            }
        }
        text
    }

    fn draw(&self) -> Picture {
        let looks: Vec<Look> = self.tables.iter().map(|table| self.look(table)).collect();
        let sizes: Vec<_> = looks.iter().map(|look| look.size).collect();
        let labels: Vec<Label> = self
            .relations
            .iter()
            .map(|relation| Label::on_line(&relation.label))
            .collect();
        let tag = |count: &str| {
            if self.sort == Sort::Classes && !count.is_empty() {
                SMALL.width(count)
            } else {
                0.0
            }
        };
        let edges: Vec<Edge> = self
            .relations
            .iter()
            .zip(&labels)
            .map(|(relation, label)| Edge {
                // What is inherited from stands above.
                from: if relation.inherits() {
                    relation.to
                } else {
                    relation.from
                },
                to: if relation.inherits() {
                    relation.from
                } else {
                    relation.to
                },
                down: relation.inherits() || self.sort == Sort::Deployment,
                label: label.size,
                tags: (tag(&relation.counts[0]), tag(&relation.counts[1])),
            })
            .collect();
        let mut places = place(&sizes, &edges);
        places.shift(MARGIN);
        for (relation, route) in self.relations.iter().zip(&mut places.routes) {
            if relation.inherits() {
                route.points.reverse();
            }
        }
        let mut canvas = Canvas::default();
        for (relation, route) in self.relations.iter().zip(&places.routes) {
            canvas.route(&route.points, relation.dashed);
            let [first, second, .., before, last] = &route.points[..] else {
                if let [first, last] = &route.points[..] {
                    canvas.end(*first, *last, relation.ends[0]);
                    canvas.end(*last, *first, relation.ends[1]);
                    self.tags(&mut canvas, relation, [(*first, *last), (*last, *first)]);
                }
                continue;
            };
            canvas.end(*first, *second, relation.ends[0]);
            canvas.end(*last, *before, relation.ends[1]);
            self.tags(&mut canvas, relation, [(*first, *second), (*last, *before)]);
        }
        for ((table, look), (middle, size)) in self.tables.iter().zip(&looks).zip(&places.boxes) {
            self.table(&mut canvas, table, look, *middle, *size);
        }
        for (label, route) in labels.iter().zip(&places.routes) {
            label.draw_on_line(&mut canvas, route.label);
        }
        canvas.finish(places.size.0 + MARGIN * 2.0, places.size.1 + MARGIN * 2.0)
    }
}

/// How a box is filled.
struct Look {
    name: Label,
    size: (f32, f32),
    /// Where the texts and the kinds of its rows start.
    columns: [f32; 2],
    rows: Vec<Label>,
}

impl Tables {
    fn look(&self, table: &Table) -> Look {
        let name = Label::new(NAME, &table.name, 180.0);
        let head = HEAD + (name.lines.len() as f32 - 1.0) * STEP;
        if self.sort == Sort::Deployment {
            let rows: Vec<Label> = table
                .rows
                .iter()
                .map(|row| Label::new(SMALL, &row.text, 170.0))
                .collect();
            let wide = rows.iter().map(|row| row.size.0 + 40.0);
            let width = wide.fold(name.size.0 + 28.0, f32::max).max(120.0);
            let high: f32 = rows.iter().map(|row| row.size.1 + 14.0).sum();
            let size = (width + DEEP, head + high + 10.0 + DEEP);
            return Look {
                name,
                size,
                columns: [0.0; 2],
                rows,
            };
        }
        let marks = table.rows.iter().map(|row| SMALL.width(&row.mark));
        let marks = marks.fold(0.0, f32::max);
        let first = if marks > 0.0 { marks + 18.0 } else { 10.0 };
        let kinds = table.rows.iter().map(|row| SMALL.width(&row.kind));
        let kinds = kinds.fold(0.0, f32::max).min(110.0);
        let most = WIDEST - first - kinds;
        let rows: Vec<Label> = table
            .rows
            .iter()
            .map(|row| Label::new(TEXT, &row.text, most))
            .collect();
        let texts = rows.iter().map(|row| row.size.0).fold(0.0, f32::max);
        let second = first + texts + 14.0;
        let width = if kinds > 0.0 {
            second + kinds
        } else {
            second - 14.0
        } + 10.0;
        let width = width.max(name.size.0 + 24.0).max(100.0);
        let high: f32 = rows.iter().map(|row| row.size.1 + ROW - STEP).sum();
        let gap = if self.split(table).is_some() {
            7.0
        } else {
            0.0
        };
        Look {
            name,
            size: (width, head + high + gap + 7.0),
            columns: [first, second],
            rows,
        }
    }

    /// The first action of a class that has something before it.
    fn split(&self, table: &Table) -> Option<usize> {
        if self.sort != Sort::Classes {
            return None;
        }
        let action = table.rows.iter().position(|row| row.text.contains('('));
        action.filter(|index| *index > 0)
    }

    fn tags(&self, canvas: &mut Canvas, relation: &Relation, ends: [((f32, f32), (f32, f32)); 2]) {
        if self.sort != Sort::Classes {
            return;
        }
        for (count, (tip, from)) in relation.counts.iter().zip(ends) {
            if count.is_empty() {
                continue;
            }
            let down = if from.1 > tip.1 { 10.0 } else { -10.0 };
            let (x, y) = if (from.0 - tip.0).abs() > 0.1 {
                (tip.0 + 3.0, tip.1 - 8.0)
            } else {
                (tip.0 + 9.0, tip.1 + down)
            };
            canvas.write(SMALL, count, (x, y), INK);
        }
    }

    fn table(
        &self,
        canvas: &mut Canvas,
        table: &Table,
        look: &Look,
        middle: (f32, f32),
        size: (f32, f32),
    ) {
        let head = HEAD + (look.name.lines.len() as f32 - 1.0) * STEP;
        if self.sort == Sort::Deployment {
            let front = (size.0 - DEEP, look.size.1 - DEEP);
            let (x, y) = (middle.0 - DEEP / 2.0, middle.1 + DEEP / 2.0);
            canvas.depth((x, y), front, DEEP);
            canvas.area((x, y), front, 0.0, "#eef2f8", false);
            let top = y - front.1 / 2.0;
            look.name.draw(canvas, NAME, (x, top + head / 2.0));
            let mut at = top + head;
            for row in &look.rows {
                let high = row.size.1 + 8.0;
                canvas.area(
                    (x, at + high / 2.0),
                    (front.0 - 20.0, high),
                    3.0,
                    "#ffffff",
                    false,
                );
                row.draw(canvas, SMALL, (x, at + high / 2.0));
                at += high + 6.0;
            }
            return;
        }
        let (x, y) = middle;
        let size = (size.0, look.size.1);
        let (left, top) = (x - size.0 / 2.0, y - size.1 / 2.0);
        canvas.area(middle, size, 0.0, "#ffffff", false);
        canvas.area((x, top + head / 2.0), (size.0, head), 0.0, "#e4e9f1", false);
        look.name.draw(canvas, NAME, (x, top + head / 2.0));
        let split = self.split(table);
        let mut at = top + head + 4.0;
        for (index, (row, text)) in table.rows.iter().zip(&look.rows).enumerate() {
            if split == Some(index) {
                canvas.line(&[(left, at + 2.0), (left + size.0, at + 2.0)], false);
                at += 7.0;
            }
            let line = at + ROW / 2.0;
            canvas.write(SMALL, &row.mark, (left + 8.0, line), LINE);
            for (index, text) in text.lines.iter().enumerate() {
                let y = line + index as f32 * STEP;
                canvas.write(TEXT, text, (left + look.columns[0], y), INK);
            }
            canvas.write(SMALL, &row.kind, (left + look.columns[1], line), LINE);
            at += text.size.1 + ROW - STEP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: &str = "[Khách hàng]\nPK mã_khách: chuỗi(10)\nhọ tên: chuỗi\nUK email: chuỗi\n[Đơn hàng]\n- mã_đơn: chuỗi (PK)\n- mã_khách: chuỗi, FK\nKhách hàng 1 - n Đơn hàng: đặt\n[Dòng hàng]\nPK, FK mã_đơn: chuỗi\nđơn hàng 1 – 1..n Dòng hàng: gồm";

    #[test]
    fn entities_have_keys_and_relations() {
        let found = Tables::parse(Sort::Entities, SHOP).unwrap();
        assert_eq!(
            found.names().collect::<Vec<_>>(),
            ["Khách hàng", "Đơn hàng", "Dòng hàng"]
        );
        let marks = found.tables.iter().flat_map(|table| &table.rows);
        let marks: Vec<_> = marks.map(|row| &row.mark[..]).collect();
        assert_eq!(marks, ["PK", "", "UK", "PK", "FK", "PK,FK"]);
        assert_eq!(found.problems(), [""; 0]);
        let ends = [
            End::Count {
                least: Some(true),
                most: false,
            },
            End::Count {
                least: Some(true),
                most: true,
            },
        ];
        assert_eq!(found.relations[1].ends, ends);
        assert!(found.describe().contains("Khách hàng 1 - n Đơn hàng (đặt)"));
        assert_eq!(found.draw(), found.draw());
    }

    #[test]
    fn classes_and_machines_are_understood() {
        let text = "[Nhân viên]\n+ họ tên: chuỗi\n+ đổi mật khẩu(cũ, mới): đúng/sai\n[Thủ thư]\nca: chuỗi\nThủ thư kế thừa Nhân viên\n[Phiếu mượn]\nmã: chuỗi\nThủ thư 1 - 0..n Phiếu mượn: lập\n[Dòng mượn]\nsố lượng: số\nPhiếu mượn chứa 1 - 1..n Dòng mượn\nPhiếu mượn dùng Thủ thư";
        let found = Tables::parse(Sort::Classes, text).unwrap();
        let action = &found.tables[0].rows[1];
        assert_eq!(
            (&action.text[..], &action.kind[..]),
            ("đổi mật khẩu(cũ, mới)", "đúng/sai")
        );
        let ends: Vec<_> = found
            .relations
            .iter()
            .map(|relation| relation.ends)
            .collect();
        assert_eq!(ends[0], [End::Plain, End::Triangle]);
        assert_eq!(ends[2], [End::Diamond(true), End::Plain]);
        assert!(found.relations[3].dashed);
        let text = "[Trình duyệt]\n[Máy chủ]\nWeb API\nBộ gửi email: 5 phút một lần\nTrình duyệt <-> Máy chủ: HTTPS";
        let found = Tables::parse(Sort::Deployment, text).unwrap();
        assert_eq!(found.tables[1].rows.len(), 2);
        assert_eq!(found.relations[0].ends, [End::Arrow; 2]);
        assert_eq!(found.problems(), [""; 0]);
    }

    #[test]
    fn mistakes_are_explained() {
        for (sort, text, expected) in [
            (Sort::Entities, "", "chưa có thực thể nào"),
            (Sort::Entities, "mã: số", "Dòng 1: không hiểu được"),
            (
                Sort::Entities,
                "[A]\nid: số\nA 1 - n B: có",
                "Dòng 3: chưa có thực thể \"B\"",
            ),
            (Sort::Entities, "[A]\n[a]", "Dòng 2: đã có"),
            (Sort::Classes, "[A]\nid: số [[a.txt:1]]", "không ghi nguồn"),
            (Sort::Deployment, "[A]\nA -> B", "chưa có nút \"B\""),
        ] {
            let problem = Tables::parse(sort, text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let text = "[A]\nid: số\n[B]\n[C]\nPK id: số\nA 1 - n C";
        let problems = Tables::parse(Sort::Entities, text).unwrap().problems();
        for expected in [
            "\"A\" chưa có khóa chính",
            "\"B\" không nối",
            "\"B\" chưa có thuộc tính",
            "chưa có tên",
        ] {
            assert!(
                problems.iter().any(|problem| problem.contains(expected)),
                "{problems:?}"
            );
        }
        assert_eq!(problems.len(), 4, "{problems:?}");
    }
}
