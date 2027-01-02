//! What a screen looks like, in plain boxes with numbers for the table that explains them.

use std::sync::LazyLock;

use regex::Regex;

use crate::{
    Drawn, Picture, Result,
    canvas::{Canvas, INK, LINE},
    lines::{Label, NAME, SMALL, STEP, TEXT, each, same},
    text::Font,
};

const MOST: usize = 40;
const MARGIN: f32 = 14.0;
const WIDE: f32 = 560.0;
const PHONE: f32 = 270.0;
const PAD: f32 = 34.0;
const GAP: f32 = 14.0;
const FIELD: f32 = 26.0;
const FAINT: &str = "#667085";

const FORMS: &str = "Dòng đầu ghi \"Màn hình: Đặt lịch khám\". Mỗi thành phần một dòng \"số loại: nội dung\", ví dụ \"1 Ô nhập: Họ tên *\", \"2 Nút: Hủy | Đặt lịch\". Loại là một trong: Menu, Tab, Chữ, Tiêu đề, Ô nhập, Ô dài, Ô chọn, Ô ngày, Ô tích, Ô tròn, Tìm kiếm, Bảng, Danh sách, Ảnh, Nút, Liên kết, Thông báo. Đặt cạnh nhau bằng ||";

#[derive(Clone, Debug, PartialEq)]
pub struct Wireframe {
    title: String,
    phone: bool,
    /// Rows of things that stand next to each other.
    rows: Vec<Vec<Part>>,
}

/// Something on a screen, such as a field or a row of buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub number: String,
    pub sort: Sort,
    pub texts: Vec<String>,
    /// What stands in a field.
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Menu,
    Tabs,
    Text,
    Heading,
    Field,
    Area,
    Choice,
    Date,
    Check,
    Radio,
    Search,
    Table,
    List,
    Picture,
    Button,
    Link,
    Notice,
}

static PART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\(?(\d{1,2})[.)]?\s+)?([^:]+?)\s*(?::\s*(.*))?$").unwrap());

fn sort(name: &str) -> Option<Sort> {
    Some(match &same(name)[..] {
        "menu" | "thanh menu" => Sort::Menu,
        "tab" | "thẻ" => Sort::Tabs,
        "chữ" | "nội dung" | "văn bản" => Sort::Text,
        "tiêu đề" => Sort::Heading,
        "ô nhập" | "ô mật khẩu" | "ô số" => Sort::Field,
        "ô dài" | "ô nhập dài" | "ô ghi chú" => Sort::Area,
        "ô chọn" | "danh sách chọn" => Sort::Choice,
        "ô ngày" | "ô giờ" | "ô ngày giờ" => Sort::Date,
        "ô tích" | "ô đánh dấu" => Sort::Check,
        "ô tròn" | "lựa chọn" => Sort::Radio,
        "tìm kiếm" | "ô tìm kiếm" => Sort::Search,
        "bảng" => Sort::Table,
        "danh sách" => Sort::List,
        "ảnh" | "hình" | "biểu đồ" => Sort::Picture,
        "nút" => Sort::Button,
        "liên kết" => Sort::Link,
        "thông báo" => Sort::Notice,
        _ => return None,
    })
}

impl Wireframe {
    pub fn parse(text: &str) -> Result<Self> {
        let mut found = Self {
            title: String::new(),
            phone: false,
            rows: Vec::new(),
        };
        each(text, |line| {
            if let Some((what, rest)) = line.split_once(':') {
                match &same(what)[..] {
                    "màn hình" => {
                        found.title = rest.trim().into();
                        return Ok(());
                    }
                    "thiết bị" => {
                        found.phone = same(rest).contains("điện thoại");
                        return Ok(());
                    }
                    _ => {}
                }
            }
            let mut row = Vec::new();
            for text in line.split("||").map(str::trim) {
                let parts = PART.captures(text);
                let known = parts.as_ref().and_then(|parts| sort(&parts[2]));
                let (Some(parts), Some(sort)) = (parts, known) else {
                    return Err(format!("không hiểu được \"{text}\". {FORMS}."));
                };
                let rest = parts.get(3).map_or("", |rest| rest.as_str());
                let split = !matches!(
                    sort,
                    Sort::Menu
                        | Sort::Tabs
                        | Sort::Table
                        | Sort::Button
                        | Sort::Text
                        | Sort::Notice
                );
                let (rest, value) = match rest.split_once('=').filter(|_| split) {
                    Some((rest, value)) => (rest, value.trim()),
                    None => (rest, ""),
                };
                let texts = rest
                    .split('|')
                    .map(str::trim)
                    .filter(|text| !text.is_empty());
                row.push(Part {
                    number: parts.get(1).map_or("", |number| number.as_str()).into(),
                    sort,
                    texts: texts.map(Into::into).collect(),
                    value: value.into(),
                });
            }
            found.rows.push(row);
            Ok(())
        })?;
        if found.title.is_empty() || found.rows.is_empty() {
            return Err(format!(
                "Wireframe chưa có tên hoặc chưa có thành phần nào. {FORMS}."
            ));
        }
        if found.rows.iter().flatten().count() > MOST {
            return Err(format!(
                "Màn hình có quá {MOST} thành phần. Hãy tách mỗi phần của màn hình một hình."
            ));
        }
        Ok(found)
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Whether it is the screen of a telephone.
    pub fn phone(&self) -> bool {
        self.phone
    }

    pub fn rows(&self) -> &[Vec<Part>] {
        &self.rows
    }
}

impl Part {
    /// The space it needs, with its label.
    fn height(&self, width: f32) -> f32 {
        let text = |font: Font, text: &str| Label::new(font, text, width).size.1;
        let label = if self.texts.is_empty() {
            0.0
        } else {
            STEP + 4.0
        };
        match self.sort {
            Sort::Menu | Sort::Tabs => 28.0,
            Sort::Text => self
                .texts
                .iter()
                .map(|one| text(TEXT, one))
                .sum::<f32>()
                .max(STEP),
            Sort::Heading => text(NAME, &self.texts.join(" ")).max(STEP),
            Sort::Field | Sort::Choice | Sort::Date => label + FIELD,
            Sort::Area => label + 52.0,
            Sort::Check | Sort::Radio => 20.0 * self.across(width).len() as f32,
            Sort::Search => FIELD,
            Sort::Table => 24.0 + 3.0 * 20.0,
            Sort::List => 3.0 * 26.0,
            Sort::Picture => 90.0,
            Sort::Button => 28.0,
            Sort::Link => STEP + 2.0,
            Sort::Notice => text(TEXT, &self.texts.join(" ")) + 14.0,
        }
    }

    /// The texts of small choices, as many in a line as fit.
    fn across(&self, width: f32) -> Vec<Vec<&str>> {
        let mut lines: Vec<Vec<&str>> = Vec::new();
        let mut used = f32::MAX;
        for text in &self.texts {
            let own = TEXT.width(text) + 38.0;
            if used + own > width || lines.is_empty() {
                lines.push(Vec::new());
                used = 0.0;
            }
            used += own;
            if let Some(line) = lines.last_mut() {
                line.push(text);
            }
        }
        lines
    }

    fn draw(&self, canvas: &mut Canvas, (left, top): (f32, f32), width: f32) {
        let middle = left + width / 2.0;
        let label = self.texts.join(" ");
        let field = |canvas: &mut Canvas, high: f32| {
            let mut y = top;
            if !label.is_empty() {
                canvas.write(TEXT, &cut(TEXT, &label, width), (left, y + STEP / 2.0), INK);
                y += STEP + 4.0;
            }
            canvas.area(
                (middle, y + high / 2.0),
                (width, high),
                3.0,
                "#ffffff",
                false,
            );
            y
        };
        match self.sort {
            Sort::Menu | Sort::Tabs => {
                canvas.area((middle, top + 14.0), (width, 28.0), 0.0, "#eef2f8", false);
                let mut x = left + 12.0;
                for (index, text) in self.texts.iter().enumerate() {
                    let font = if index == 0 { NAME } else { TEXT };
                    let wide = font.width(text);
                    if x + wide > left + width {
                        break;
                    }
                    canvas.write(font, text, (x, top + 14.0), INK);
                    if index == 0 && self.sort == Sort::Tabs {
                        canvas.line(
                            &[(x - 4.0, top + 26.0), (x + wide + 4.0, top + 26.0)],
                            false,
                        );
                    }
                    x += wide + 26.0;
                }
            }
            Sort::Text => {
                let mut y = top;
                for text in &self.texts {
                    for line in TEXT.wrap(text, width) {
                        canvas.write(TEXT, &line, (left, y + STEP / 2.0), INK);
                        y += STEP;
                    }
                }
            }
            Sort::Heading => {
                for (index, line) in NAME.wrap(&label, width).iter().enumerate() {
                    canvas.write(NAME, line, (left, top + STEP * (index as f32 + 0.5)), INK);
                }
            }
            Sort::Field | Sort::Area | Sort::Choice | Sort::Date => {
                let high = if self.sort == Sort::Area { 52.0 } else { FIELD };
                let y = field(canvas, high);
                let line = y + FIELD / 2.0;
                let value = match self.sort {
                    Sort::Date if self.value.is_empty() => "dd/mm/yyyy",
                    Sort::Choice if self.value.is_empty() => "Chọn…",
                    _ => &self.value,
                };
                canvas.write(
                    SMALL,
                    &cut(SMALL, value, width - 34.0),
                    (left + 8.0, line),
                    FAINT,
                );
                let right = left + width - 14.0;
                if self.sort == Sort::Choice {
                    canvas.line(
                        &[
                            (right - 5.0, line - 2.5),
                            (right, line + 2.5),
                            (right + 5.0, line - 2.5),
                        ],
                        false,
                    );
                }
                if self.sort == Sort::Date {
                    canvas.area((right, line + 1.0), (12.0, 11.0), 1.0, "none", false);
                    canvas.line(
                        &[(right - 6.0, line - 1.5), (right + 6.0, line - 1.5)],
                        false,
                    );
                }
            }
            Sort::Check | Sort::Radio => {
                for (row, texts) in self.across(width).iter().enumerate() {
                    let y = top + 20.0 * row as f32 + 9.0;
                    let mut x = left;
                    for text in texts {
                        let round = if self.sort == Sort::Radio { 6.0 } else { 1.5 };
                        canvas.area((x + 6.0, y), (12.0, 12.0), round, "#ffffff", false);
                        canvas.write(TEXT, text, (x + 18.0, y), INK);
                        x += TEXT.width(text) + 38.0;
                    }
                }
            }
            Sort::Search => {
                canvas.area(
                    (middle, top + FIELD / 2.0),
                    (width, FIELD),
                    13.0,
                    "#ffffff",
                    false,
                );
                let text = if label.is_empty() {
                    "Tìm kiếm"
                } else {
                    &label
                };
                canvas.write(
                    SMALL,
                    &cut(SMALL, text, width - 44.0),
                    (left + 30.0, top + FIELD / 2.0),
                    FAINT,
                );
                canvas.area((left + 15.0, top + 12.0), (9.0, 9.0), 4.5, "none", false);
                canvas.line(
                    &[(left + 18.5, top + 15.5), (left + 22.0, top + 19.0)],
                    false,
                );
            }
            Sort::Table => {
                let high = 84.0;
                canvas.area(
                    (middle, top + high / 2.0),
                    (width, high),
                    0.0,
                    "#ffffff",
                    false,
                );
                canvas.area((middle, top + 12.0), (width, 24.0), 0.0, "#e4e9f1", false);
                let count = self.texts.len().max(1);
                let wide = width / count as f32;
                for row in 1..3 {
                    let y = top + 24.0 + 20.0 * row as f32;
                    canvas.line(&[(left, y), (left + width, y)], false);
                }
                for (index, text) in self.texts.iter().enumerate() {
                    let x = left + wide * index as f32;
                    if index > 0 {
                        canvas.line(&[(x, top), (x, top + high)], false);
                    }
                    let font = Font::new(12.0, true);
                    canvas.write(
                        font,
                        &cut(font, text, wide - 10.0),
                        (x + 6.0, top + 12.0),
                        INK,
                    );
                    for row in 0..3 {
                        let y = top + 34.0 + 20.0 * row as f32;
                        let long = (wide - 22.0) * [0.8, 0.55, 0.7][(row + index) % 3];
                        canvas.area(
                            (x + 8.0 + long / 2.0, y),
                            (long.max(4.0), 0.1),
                            0.0,
                            "none",
                            true,
                        );
                    }
                }
            }
            Sort::List => {
                for row in 0..3 {
                    let y = top + 26.0 * row as f32 + 11.0;
                    canvas.area((middle, y), (width, 22.0), 3.0, "#ffffff", false);
                    let text = self.texts.get(row).or(self.texts.first());
                    if let Some(text) = text {
                        canvas.write(
                            SMALL,
                            &cut(SMALL, text, width - 20.0),
                            (left + 10.0, y),
                            FAINT,
                        );
                    }
                }
            }
            Sort::Picture => {
                canvas.area((middle, top + 45.0), (width, 90.0), 0.0, "#f7f8fa", false);
                canvas.line(&[(left, top), (left + width, top + 90.0)], false);
                canvas.line(&[(left, top + 90.0), (left + width, top)], false);
                let label = Label::new(TEXT, &label, width - 30.0);
                canvas.blank(
                    (middle, top + 45.0),
                    label.size.0 + 10.0,
                    label.size.1 + 4.0,
                );
                label.draw(canvas, TEXT, (middle, top + 45.0));
            }
            Sort::Button => {
                // The last one is what the screen is for.
                let mut x = left;
                for (index, text) in self.texts.iter().enumerate() {
                    let main = index + 1 == self.texts.len();
                    let wide = NAME.width(text) + 28.0;
                    let fill = if main { "#c3cddd" } else { "#ffffff" };
                    canvas.area((x + wide / 2.0, top + 14.0), (wide, 28.0), 5.0, fill, false);
                    canvas.text(
                        if main { NAME } else { TEXT },
                        text,
                        (x + wide / 2.0, top + 14.0),
                        INK,
                    );
                    x += wide + 10.0;
                }
            }
            Sort::Link => {
                let mut x = left;
                for text in &self.texts {
                    let wide = TEXT.width(text);
                    canvas.write(TEXT, text, (x, top + STEP / 2.0), LINE);
                    canvas.line(&[(x, top + STEP), (x + wide, top + STEP)], false);
                    x += wide + 20.0;
                }
            }
            Sort::Notice => {
                let label = Label::new(TEXT, &label, width - 20.0);
                let high = label.size.1 + 14.0;
                canvas.area(
                    (middle, top + high / 2.0),
                    (width, high),
                    4.0,
                    "#fff7e6",
                    true,
                );
                label.draw(canvas, TEXT, (middle, top + high / 2.0));
            }
        }
    }
}

/// As much of a text as fits.
fn cut(font: Font, text: &str, width: f32) -> String {
    if font.width(text) <= width {
        return text.into();
    }
    let mut kept: String = text.into();
    while !kept.is_empty() && font.width(&kept) + font.width("…") > width {
        kept.pop();
    }
    format!("{}…", kept.trim_end())
}

impl Drawn for Wireframe {
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut seen = Vec::new();
        for part in self.rows.iter().flatten() {
            if part.number.is_empty() {
                continue;
            }
            if seen.contains(&&part.number) {
                problems.push(format!(
                    "Số {} dùng cho nhiều thành phần của màn hình \"{}\"",
                    part.number, self.title
                ));
            }
            seen.push(&part.number);
        }
        if seen.is_empty() {
            problems.push(format!(
                "Màn hình \"{}\" chưa đánh số thành phần nào để đối chiếu với bảng mô tả",
                self.title
            ));
        }
        problems
    }

    fn describe(&self) -> String {
        let mut text = format!("Wireframe {}", self.title);
        for part in self.rows.iter().flatten() {
            let number = if part.number.is_empty() {
                String::new()
            } else {
                format!("{} ", part.number)
            };
            text.push_str(&format!(". {number}{}", part.texts.join(", ")));
        }
        text
    }

    fn draw(&self) -> Picture {
        let width = if self.phone { PHONE } else { WIDE };
        let mut canvas = Canvas::default();
        let mut inside = Canvas::default();
        let inner = width - PAD - 18.0;
        let mut y = MARGIN + 28.0 + GAP;
        for row in &self.rows {
            // On a telephone there is no room next to each other.
            let across = if self.phone { 1 } else { row.len() };
            for parts in row.chunks(across) {
                let wide = (inner - PAD * (across as f32 - 1.0)) / across as f32;
                let mut high = 0.0_f32;
                for (index, part) in parts.iter().enumerate() {
                    let x = MARGIN + PAD + index as f32 * (wide + PAD);
                    part.draw(&mut inside, (x, y), wide);
                    if !part.number.is_empty() {
                        inside.badge((x - 17.0, y + 9.0), 9.0, INK);
                        inside.text(
                            Font::new(11.0, true),
                            &part.number,
                            (x - 17.0, y + 9.0),
                            "#ffffff",
                        );
                    }
                    high = high.max(part.height(wide));
                }
                y += high + GAP;
            }
        }
        let size = (width, y - MARGIN);
        let middle = (MARGIN + width / 2.0, MARGIN + size.1 / 2.0);
        canvas.area(middle, size, 6.0, "#ffffff", false);
        canvas.area(
            (middle.0, MARGIN + 14.0),
            (width, 28.0),
            6.0,
            "#d5dce8",
            false,
        );
        canvas.text(
            NAME,
            &cut(NAME, &self.title, width - 30.0),
            (middle.0, MARGIN + 14.0),
            INK,
        );
        canvas.append(inside);
        canvas.finish(width + MARGIN * 2.0, y + MARGIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_drawn() {
        let text = "Màn hình: Đặt lịch\nMenu: Trang chủ | Lịch của tôi\n1 Ô nhập: Họ tên * = Nguyễn An || 2. Ô chọn: Bác sĩ\n3) Ô ngày: Ngày khám\nÔ tích: Đồng ý | Nhận email\n4 Ô tròn: Sáng | Chiều\n5 Bảng: Giờ | Phòng\nTab: Mới | Cũ\nChữ: Xin chào\nTiêu đề: Hồ sơ\nÔ dài: Ghi chú\nTìm kiếm\nDanh sách: Bác sĩ\nẢnh: Bản đồ\nLiên kết: Quên mật khẩu\nThông báo: Hết giờ\n6 Nút: Hủy | Đặt lịch";
        let found = Wireframe::parse(text).unwrap();
        assert_eq!((found.title(), found.rows.len()), ("Đặt lịch", 16));
        let field = &found.rows[1][0];
        assert_eq!(
            (&field.number[..], &field.texts[0][..], &field.value[..]),
            ("1", "Họ tên *", "Nguyễn An")
        );
        assert_eq!(found.problems(), [""; 0]);
        assert_eq!(found.draw(), found.draw());
        let phone = Wireframe::parse(&format!("{text}\nThiết bị: điện thoại"))
            .unwrap()
            .draw();
        assert!(phone.width < 300.0 && phone.height > found.draw().height);
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("Nút: A", "chưa có tên"),
            ("Màn hình: A", "chưa có thành phần"),
            ("Màn hình: A\nCái gì đó: B", "Dòng 2: không hiểu được"),
        ] {
            let problem = Wireframe::parse(text).unwrap_err();
            assert!(problem.contains(expected), "{text}: {problem}");
        }
        let problems = Wireframe::parse("Màn hình: A\n1 Nút: B\n1 Nút: C")
            .unwrap()
            .problems();
        assert!(problems[0].contains("Số 1"), "{problems:?}");
    }
}
