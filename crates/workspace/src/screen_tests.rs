//! Tests of a screen, control by control. The usual checks are computed, because a model that lists them for thirty
//! controls forgets some and writes the others in thirty ways.

use std::fmt::Write as _;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Result,
    test_data::{Field, Kind, Table, cases, row},
};

const MOST_CONTROLS: usize = 60;
pub(crate) const HEAD: [&str; 9] = [
    "Mã",
    "Yêu cầu",
    "Tiêu đề",
    "Tiền điều kiện",
    "Các bước",
    "Dữ liệu",
    "Kết quả mong đợi",
    "Ưu tiên",
    "Loại",
];

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Screen {
    /// Name of the screen as in the requirements
    pub screen: String,
    /// Start of the test IDs, for example TC_DANGNHAP. Fuku adds numbers that continue those in the file
    pub code: String,
    /// ID of the requirement that this screen belongs to, for example UC01. Empty if there is none
    #[serde(default)]
    pub requirement: String,
    /// Precondition of all tests, for example Đã đăng nhập bằng quyền quản trị
    #[serde(default)]
    pub before: String,
    /// Name of the main button that sends or saves the data, for example Đăng nhập
    pub submit: String,
    /// All elements of the screen, in the order of the Tab key
    pub controls: Vec<Control>,
    /// Whether to add security tests for text fields (script injection, SQL injection)
    #[serde(default)]
    pub security: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    /// A text field; min and max are numbers of characters
    Text,
    /// A password field; min and max are numbers of characters
    Password,
    Email,
    /// Only digits, such as a phone number, an ID card number or an OTP; min and max are numbers of digits
    Digits,
    Number,
    /// min and max as dd/mm/yyyy
    Date,
    /// A dropdown; options are its entries
    Select,
    Radio,
    Checkbox,
    Button,
    Link,
    /// A file upload; options are the accepted extensions, max is the size in MB
    Upload,
    /// Text, a logo or a picture that is only shown
    Label,
    /// A table of data; options are the names of its columns
    Table,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Control {
    /// Name as on the screen
    pub name: String,
    pub kind: Sort,
    #[serde(default)]
    pub required: bool,
    /// Default value. Empty if the requirements do not say it
    #[serde(default)]
    pub default: String,
    /// Lower limit. Empty if the requirements do not say it
    #[serde(default)]
    pub min: String,
    /// Upper limit. Empty if the requirements do not say it
    #[serde(default)]
    pub max: String,
    #[serde(default)]
    pub options: Vec<String>,
    /// The value must not exist in the data yet
    #[serde(default)]
    pub unique: bool,
    /// What happens on a click or choice, in the language of the document. Empty if the requirements do not say it
    #[serde(default)]
    pub effect: String,
    /// The exact message for a wrong value. Empty if the requirements do not say it
    #[serde(default)]
    pub message: String,
}

impl Control {
    fn title(&self) -> String {
        let sort = match self.kind {
            Sort::Text | Sort::Password | Sort::Email | Sort::Digits | Sort::Number => "Textbox",
            Sort::Date => "Ô ngày",
            Sort::Select => "Combobox",
            Sort::Radio => "Radio button",
            Sort::Checkbox => "Checkbox",
            Sort::Button => "Button",
            Sort::Link => "Link",
            Sort::Upload => "Tải file",
            Sort::Label => "Nhãn",
            Sort::Table => "Bảng",
        };
        format!("{sort} {}", self.name.trim())
    }

    fn typed(&self) -> bool {
        self.limits().is_some()
    }

    fn free_text(&self) -> bool {
        matches!(self.kind, Sort::Text | Sort::Password)
    }

    /// What its limits are for, when something can be typed into it.
    fn limits(&self) -> Option<Field> {
        let kind = match self.kind {
            Sort::Text | Sort::Password | Sort::Email => Kind::Text,
            Sort::Digits => Kind::Digits,
            Sort::Number => Kind::Number,
            Sort::Date => Kind::Date,
            _ => return None,
        };
        // Any text of the right length would not be an address.
        let limit = |text: &String| match self.kind {
            Sort::Email => String::new(),
            _ => text.clone(),
        };
        Some(Field {
            name: self.name.clone(),
            kind,
            min: limit(&self.min),
            max: limit(&self.max),
            step: String::new(),
            required: self.required,
        })
    }

    fn refused(&self) -> String {
        match self.message.trim() {
            "" => format!("Báo lỗi ở {}, dữ liệu không được gửi đi", self.name.trim()),
            text => format!("Hiện thông báo “{text}”, dữ liệu không được gửi đi"),
        }
    }
}

struct Writer<'a> {
    screen: &'a Screen,
    table: String,
    next: usize,
    group: String,
    /// How many tests each group of the innermost kind has.
    counts: Vec<(String, usize)>,
}

impl Writer<'_> {
    fn group(&mut self, depth: usize, name: &str) {
        let _ = writeln!(
            self.table,
            "| {} {} |",
            "#".repeat(depth),
            name.replace('|', "/")
        );
        self.group = name.into();
    }

    /// Without the columns that would say nothing in any row.
    fn row(&mut self, cells: [&str; HEAD.len()]) {
        let Screen {
            requirement,
            before,
            ..
        } = self.screen;
        let empty = |name: &str| match name {
            "Yêu cầu" => requirement.trim().is_empty(),
            "Tiền điều kiện" => before.trim().is_empty(),
            _ => false,
        };
        let cells = cells.into_iter().zip(HEAD);
        let cells = cells.filter(|(_, name)| !empty(name));
        let cells: Vec<&str> = cells.map(|(cell, _)| cell).collect();
        row(&mut self.table, &cells);
    }

    fn test(&mut self, title: &str, steps: &[&str], data: &str, expected: &str, how: (&str, &str)) {
        let open = format!("Mở màn hình {}", self.screen.screen.trim());
        let steps = std::iter::once(&open[..])
            .chain(steps.iter().copied())
            .zip(1..);
        let steps: Vec<String> = steps.map(|(step, at)| format!("{at}. {step}")).collect();
        let id = format!("{}_{:03}", self.screen.code.trim(), self.next);
        self.next += 1;
        let cells = [
            &id,
            self.screen.requirement.trim(),
            title,
            self.screen.before.trim(),
            &steps.join("<br>"),
            data,
            expected,
            how.0,
            how.1,
        ];
        let cells = cells.map(|cell| if cell.is_empty() { "Không có" } else { cell });
        self.row(cells);
        match self.counts.last_mut() {
            Some((group, count)) if *group == self.group => *count += 1,
            _ => self.counts.push((self.group.clone(), 1)),
        }
    }
}

const LOOKS: (&str, &str) = ("Thấp", "Giao diện");
pub(crate) const CHECKS: (&str, &str) = ("Trung bình", "Validate");
pub(crate) const NEEDED: (&str, &str) = ("Cao", "Validate");
pub(crate) const SAFETY: (&str, &str) = ("Cao", "Bảo mật");

/// The tests of a screen. `known` is the text of the document that they are written to.
pub fn tests(screen: &Screen, known: &str) -> Result<Table> {
    let code = screen.code.trim();
    if code.is_empty() || code.contains(|char: char| char.is_whitespace() || char == '|') {
        return Err("Give the start of the test IDs, without spaces.".into());
    }
    if screen.screen.trim().is_empty() || screen.submit.trim().is_empty() {
        return Err("Give the name of the screen and of its main button.".into());
    }
    if screen.controls.is_empty() || screen.controls.len() > MOST_CONTROLS {
        return Err(format!("Give 1 to {MOST_CONTROLS} elements for a screen."));
    }
    if screen.controls.iter().any(|one| one.name.trim().is_empty()) {
        return Err("One of the elements has no name.".into());
    }
    let mut out = Writer {
        screen,
        table: String::new(),
        next: following(known, code),
        group: String::new(),
        counts: Vec::new(),
    };
    out.row(HEAD);
    out.row(["---"; HEAD.len()]);
    out.group(1, "Giao diện");
    out.group(2, "Giao diện chung");
    general(&mut out);
    out.group(2, "Từng thành phần");
    for control in &screen.controls {
        out.group(3, &control.title());
        tests_of(&mut out, control).map_err(|problem| format!("{}: {problem}", control.title()))?;
    }
    let texts: Vec<&Control> = screen
        .controls
        .iter()
        .filter(|one| one.free_text())
        .collect();
    if screen.security && !texts.is_empty() {
        out.group(1, "An toàn thông tin");
        for control in texts {
            safety(&mut out, control);
        }
    }
    let total: usize = out.counts.iter().map(|(_, count)| count).sum();
    let mut written = format!("Đã lập {total} test:\n");
    for (group, count) in &out.counts {
        let _ = writeln!(written, "- {group}: {count}");
    }
    Ok(Table {
        table: out.table,
        notes: notes(screen),
        written,
    })
}

/// The number after the last one that is in use.
pub(crate) fn following(known: &str, code: &str) -> usize {
    let start = format!("{code}_");
    let used = known.match_indices(&start).filter_map(|(at, _)| {
        let rest = &known[at + start.len()..];
        let end = rest.find(|char: char| !char.is_ascii_digit());
        rest[..end.unwrap_or(rest.len())].parse::<usize>().ok()
    });
    used.max().map_or(1, |last| last.saturating_add(1))
}

fn general(out: &mut Writer) {
    let controls = &out.screen.controls;
    let submit = out.screen.submit.trim();
    let names = |fits: &dyn Fn(&Control) -> bool| {
        let fitting = controls.iter().filter(|control| fits(control));
        let names: Vec<&str> = fitting.map(|control| control.name.trim()).collect();
        names.join(", ")
    };
    let mut expected = format!("Tên màn hình là “{}”", out.screen.screen.trim());
    if let Some(first) = controls.iter().find(|control| control.typed()) {
        let _ = write!(expected, "<br>Con trỏ nằm ở {}", first.name.trim());
    }
    for control in controls.iter().filter(|one| !one.default.trim().is_empty()) {
        let (name, value) = (control.name.trim(), control.default.trim());
        let _ = write!(expected, "<br>{name}: {value}");
    }
    let look = "Nhìn toàn bộ màn hình";
    let (all, needed) = (names(&|_| true), names(&|control| control.required));
    out.test("Trạng thái khi vừa mở", &[look], "", &expected, LOOKS);
    let mut expected = format!(
        "Đủ các thành phần: {all}<br>Thẳng hàng, cùng phông và cỡ chữ, không sai chính tả, không bị cắt chữ"
    );
    if !needed.is_empty() {
        let _ = write!(expected, "<br>Có dấu bắt buộc ở: {needed}");
    }
    out.test(
        "Bố cục, phông chữ và chính tả",
        &[look],
        "",
        &expected,
        LOOKS,
    );
    out.test(
        "Phóng to, thu nhỏ",
        &["Nhấn Ctrl và + rồi Ctrl và -"],
        "50%, 100%, 200%",
        "Không vỡ bố cục, không thành phần nào chồng lên nhau hoặc mất đi",
        LOOKS,
    );
    let order = names(&|control| !matches!(control.kind, Sort::Label | Sort::Table));
    let forward = format!("Con trỏ đi lần lượt: {order}");
    out.test(
        "Thứ tự khi nhấn Tab",
        &["Nhấn Tab liên tục"],
        "",
        &forward,
        LOOKS,
    );
    out.test(
        "Thứ tự khi nhấn Shift + Tab",
        &["Đặt con trỏ ở thành phần cuối", "Nhấn Shift + Tab liên tục"],
        "",
        "Con trỏ đi ngược lại thứ tự của Tab",
        LOOKS,
    );
    out.test(
        "Nhấn Enter khi đã nhập đủ",
        &["Nhập đủ dữ liệu hợp lệ", "Nhấn Enter"],
        "",
        &format!("Như khi bấm {submit}"),
        LOOKS,
    );
}

fn tests_of(out: &mut Writer, control: &Control) -> Result<()> {
    let name = control.name.trim();
    let submit = format!("Bấm {}", out.screen.submit.trim());
    let others = "Các trường khác nhập dữ liệu hợp lệ";
    let refused = control.refused();
    let look = format!("Nhìn {name}");
    if !matches!(
        control.kind,
        Sort::Button | Sort::Link | Sort::Label | Sort::Table
    ) {
        let value = match control.default.trim() {
            "" if control.kind == Sort::Checkbox => "Chưa được chọn",
            "" => "Để trống",
            value => value,
        };
        out.test("Giá trị mặc định", &[&look], "", value, LOOKS);
    }
    if let Some(field) = control.limits() {
        let enter = format!("Nhập {name}");
        let steps = [&enter[..], others, &submit];
        let taken = format!("{name} được chấp nhận, không báo lỗi");
        for case in cases(&field)? {
            let empty = case.value == "(để trống)";
            let how = if empty && !case.valid { NEEDED } else { CHECKS };
            let expected = if case.valid { &taken } else { &refused };
            let value = match (control.kind, case.what.split_once(": ")) {
                (Sort::Password, Some((_, length))) => format!("{length} đúng quy tắc mật khẩu"),
                _ => case.value,
            };
            out.test(&case.what, &steps, &value, expected, how);
        }
        let mut try_out = |title: &str, value: &str, expected: &str| {
            out.test(title, &steps, value, expected, CHECKS);
        };
        match control.kind {
            Sort::Text | Sort::Password => {
                let spaces = "(1 dấu cách) + giá trị hợp lệ + (1 dấu cách)";
                let trimmed = "Dấu cách ở hai đầu bị bỏ đi, phần còn lại được chấp nhận";
                try_out("Dấu cách ở hai đầu", spaces, trimmed);
                try_out(
                    "Ký tự đặc biệt",
                    "`!@#$%^&*()_+-=`",
                    "Được chấp nhận và hiện lại đúng như đã nhập, hoặc báo lỗi rõ ràng. Không lỗi hệ thống",
                );
                try_out(
                    "Thẻ HTML",
                    "`<b>abc</b>`",
                    "Hiện nguyên văn như chữ thường, không in đậm và không lỗi hệ thống",
                );
            }
            Sort::Email => {
                try_out("Đúng dạng email", "lan.nguyen@example.com", &taken);
                for value in [
                    "lan.nguyen",
                    "lan.nguyen@",
                    "@example.com",
                    "lan nguyen@example.com",
                ] {
                    try_out("Sai dạng email", value, &refused);
                }
                if let most @ 1.. = control.max.trim().parse().unwrap_or(0_u32) {
                    let long = |length| format!("Email dài {length} ký tự, đúng dạng");
                    try_out("Dài nhất", &long(most), &taken);
                    try_out("Quá dài", &long(most.saturating_add(1)), &refused);
                }
            }
            _ => {}
        }
        if control.kind == Sort::Text {
            try_out(
                "Tiếng Việt có dấu",
                "Nguyễn Thị Ánh Tuyết",
                "Hiện lại đúng dấu sau khi lưu",
            );
        }
        if control.unique {
            try_out(
                "Trùng với dữ liệu đã có",
                "Giá trị của một bản ghi đã có",
                &refused,
            );
        }
        if control.kind == Sort::Date {
            let pick = [&format!("Mở lịch của {name}")[..], "Chọn một ngày hợp lệ"];
            let shown = "Lịch mở ở ngày đang chọn hoặc hôm nay. Ngày vừa chọn hiện trong ô theo dạng dd/mm/yyyy";
            out.test("Chọn từ lịch", &pick, "", shown, CHECKS);
        } else {
            let paste = [
                &format!("Dán giá trị hợp lệ vào {name}")[..],
                others,
                &submit,
            ];
            out.test("Dán từ nơi khác", &paste, "", &taken, CHECKS);
        }
    }
    let options = control.options.iter().map(|option| option.trim());
    let options: Vec<&str> = options.filter(|option| !option.is_empty()).collect();
    let effect = match control.effect.trim() {
        "" => None,
        effect => Some(effect),
    };
    let chosen = |usual: &str| effect.unwrap_or(usual).to_string();
    let click = format!("Bấm {name}");
    match control.kind {
        Sort::Password => {
            let hidden = "Các ký tự bị che";
            out.test("Che ký tự", &[&format!("Nhập {name}")], "", hidden, NEEDED);
        }
        Sort::Select | Sort::Radio => {
            if !options.is_empty() {
                let expected = format!("Đủ và đúng thứ tự: {}", options.join(", "));
                let open = if control.kind == Sort::Select {
                    &click
                } else {
                    &look
                };
                out.test("Danh sách lựa chọn", &[open], "", &expected, CHECKS);
            }
            let pick = format!("Lần lượt chọn từng giá trị của {name}");
            let one = chosen("Chỉ giá trị vừa chọn được chọn và hiện ra");
            out.test("Chọn giá trị", &[&pick], &options.join(", "), &one, CHECKS);
            if control.required {
                let skip = format!("Không chọn {name}");
                let steps = [&skip[..], others, &submit];
                out.test("Không chọn", &steps, "", &refused, NEEDED);
            }
        }
        Sort::Checkbox => {
            let twice = [&click[..], "Nhấn phím Space"];
            let expected = chosen("Được chọn khi bấm, bỏ chọn khi nhấn Space");
            out.test("Chọn và bỏ chọn", &twice, "", &expected, CHECKS);
            if control.required {
                let steps = [&format!("Không chọn {name}")[..], others, &submit];
                out.test("Không chọn", &steps, "", &refused, NEEDED);
            }
        }
        Sort::Button => {
            let shown = format!("Chữ trên nút là “{name}”, đổi hình khi đưa chuột vào");
            out.test("Hình thức", &[&look], "", &shown, LOOKS);
            if let Some(effect) = effect {
                out.test("Bấm nút", &[&click], "", effect, ("Cao", "Chức năng"));
            }
            let twice = format!("Bấm {name} hai lần thật nhanh");
            let once = "Chỉ thực hiện một lần";
            out.test(
                "Bấm hai lần liên tiếp",
                &[&twice],
                "",
                once,
                ("Trung bình", "Chức năng"),
            );
        }
        Sort::Link => {
            let shown = "Con trỏ chuột đổi thành bàn tay khi đưa vào";
            out.test("Hình thức", &[&look], "", shown, LOOKS);
            if let Some(effect) = effect {
                out.test(
                    "Mở link",
                    &[&click],
                    "",
                    effect,
                    ("Trung bình", "Chức năng"),
                );
            }
        }
        Sort::Upload => upload(out, control, &options, &submit, &refused),
        Sort::Label => {
            let shown = match control.default.trim() {
                "" => "Hiện đúng như thiết kế, không bị cắt hay vỡ hình",
                text => text,
            };
            out.test("Nội dung hiển thị", &[&look], "", shown, LOOKS);
        }
        Sort::Table => {
            if !options.is_empty() {
                let columns = format!("Đủ và đúng thứ tự các cột: {}", options.join(", "));
                out.test("Các cột", &[&look], "", &columns, LOOKS);
            }
            let same = "Khớp với dữ liệu đã lưu, chữ dài không làm vỡ dòng";
            out.test(
                "Dữ liệu trong bảng",
                &[&look],
                "Có ít nhất một bản ghi",
                same,
                CHECKS,
            );
            let none = "Có dòng chữ cho biết chưa có dữ liệu";
            out.test(
                "Không có dữ liệu",
                &[&look],
                "Không có bản ghi nào",
                none,
                CHECKS,
            );
        }
        _ => {}
    }
    Ok(())
}

fn upload(out: &mut Writer, control: &Control, options: &[&str], submit: &str, refused: &str) {
    let name = control.name.trim();
    let steps = [&format!("Chọn file ở {name}")[..], submit];
    let taken = "File được nhận và hiện tên";
    for option in options {
        let file = format!("mau.{}", option.trim_start_matches('.'));
        out.test("File đúng loại", &steps, &file, taken, CHECKS);
    }
    if !options.is_empty() {
        out.test("File sai loại", &steps, "mau.exe", refused, NEEDED);
    }
    if let max @ 1.. = control.max.trim().parse().unwrap_or(0_u32) {
        out.test(
            "Dung lượng lớn nhất",
            &steps,
            &format!("File {max} MB"),
            taken,
            CHECKS,
        );
        let above = format!("File lớn hơn {max} MB một chút");
        out.test("Quá dung lượng", &steps, &above, refused, CHECKS);
    }
    out.test("File rỗng", &steps, "File 0 byte", refused, CHECKS);
    let give_up = [&format!("Mở hộp chọn file ở {name}")[..], "Bấm Hủy"];
    out.test("Bỏ chọn file", &give_up, "", "Không có gì thay đổi", CHECKS);
    if control.required {
        let skip = [&format!("Không chọn file ở {name}")[..], submit];
        out.test("Không chọn file", &skip, "", refused, NEEDED);
    }
}

fn safety(out: &mut Writer, control: &Control) {
    let name = control.name.trim();
    let submit = format!("Bấm {}", out.screen.submit.trim());
    let steps = [
        &format!("Nhập {name}")[..],
        &submit,
        "Mở lại nơi hiện dữ liệu vừa nhập",
    ];
    let quiet = "Không có hộp thoại nào bật lên. Dữ liệu hiện như chữ thường hoặc bị từ chối";
    for (title, value) in [
        ("Chèn script", "`<script>alert(1)</script>`"),
        (
            "Chèn script đã mã hóa URL",
            "`%3Cscript%3Ealert(1)%3C%2Fscript%3E`",
        ),
        ("Chèn script qua hình", "`<img src=x onerror=alert(1)>`"),
    ] {
        out.test(&format!("{name}: {title}"), &steps, value, quiet, SAFETY);
    }
    let same = "Xử lý như một giá trị bình thường: không bỏ qua kiểm tra, không lộ dữ liệu, không hiện lỗi của cơ sở dữ liệu";
    let title = format!("{name}: Chèn câu lệnh SQL");
    for value in ["`' OR '1'='1`", "`1; SELECT 1 --`"] {
        out.test(&title, &steps, value, same, SAFETY);
    }
}

/// What nobody told, so that the agent looks for it instead of leaving it out.
fn notes(screen: &Screen) -> Vec<String> {
    let list = |fits: &dyn Fn(&Control) -> bool| {
        let fitting = screen.controls.iter().filter(|control| fits(control));
        let names: Vec<&str> = fitting.map(|control| control.name.trim()).collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    let blank = |text: &str| text.trim().is_empty();
    let gaps = [
        (
            "upper limit",
            list(&|one| {
                (one.typed() || one.kind == Sort::Upload)
                    && one.kind != Sort::Date
                    && blank(&one.max)
            }),
        ),
        (
            "options, accepted files or columns",
            list(&|one| {
                matches!(
                    one.kind,
                    Sort::Select | Sort::Radio | Sort::Upload | Sort::Table
                ) && one.options.is_empty()
            }),
        ),
        (
            "effect of a click",
            list(&|one| matches!(one.kind, Sort::Button | Sort::Link) && blank(&one.effect)),
        ),
        (
            "message for a wrong value",
            list(&|one| {
                (one.required || one.unique || !blank(&one.max) || !blank(&one.min))
                    && blank(&one.message)
            }),
        ),
    ];
    let mut notes: Vec<String> = gaps
        .into_iter()
        .filter_map(|(what, names)| Some(format!("Not known, {what} of: {}. Look for it in the sources or ask the user, then correct the tests concerned.", names?)))
        .collect();
    notes.push("The requirements may differ from these conventions, so compare: Enter works like the main button, spaces at both ends are removed, the cursor is in the first field.".into());
    notes.push("These are only the tests of single elements. Go on with the group “# Chức năng” for business flows, permissions and data.".into());
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Files, cases,
        checks::{Line, from_markdown},
        markdown::{Block, Parsed},
    };

    fn control(value: serde_json::Value) -> Control {
        serde_json::from_value(value).unwrap()
    }

    fn login() -> Screen {
        Screen {
            screen: "Đăng nhập".into(),
            code: "TC_DN".into(),
            requirement: "UC01".into(),
            before: "Có tài khoản đang hoạt động".into(),
            submit: "Đăng nhập".into(),
            controls: vec![
                control(serde_json::json!({
                    "name": "Tên tài khoản", "kind": "text", "required": true, "max": "20",
                    "message": "Hãy nhập tên tài khoản"
                })),
                control(serde_json::json!({ "name": "Mật khẩu", "kind": "password", "min": "8" })),
                control(
                    serde_json::json!({ "name": "Ngôn ngữ", "kind": "select", "default": "Tiếng Việt", "options": ["Tiếng Việt", "English"] }),
                ),
                control(serde_json::json!({ "name": "Đăng nhập", "kind": "button" })),
            ],
            security: true,
        }
    }

    #[test]
    fn a_screen_has_tests_for_each_control() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::open(folder.path()).unwrap();
        let made = tests(&login(), "Đã có TC_DN_007 và TC_DN_KHAC").unwrap();
        let Parsed { blocks, .. } = crate::markdown::parse(&made.table, &files);
        assert!(matches!(blocks[..], [Block::Table(_)]));
        let found = cases::tests(&blocks);
        assert_eq!(found[0].id, "TC_DN_008");
        let ids: std::collections::HashSet<_> = found.iter().map(|case| &case.id).collect();
        assert_eq!(ids.len(), found.len());
        let case = |title: &str| found.iter().find(|case| case.title == title).unwrap();
        let empty = case("Để trống");
        assert_eq!(
            empty.path,
            ["Giao diện", "Từng thành phần", "Textbox Tên tài khoản"]
        );
        assert_eq!((&empty.about[..], &empty.priority[..]), ("UC01", "Cao"));
        assert_eq!(empty.steps.len(), 4);
        let last = &empty.steps[3];
        assert!(
            last.expected.contains("“Hãy nhập tên tài khoản”"),
            "{last:?}"
        );
        case("Ngay trên mức lớn nhất: 21 ký tự");
        case("Ngay dưới mức nhỏ nhất: 7 ký tự");
        assert!(made.table.contains("7 ký tự đúng quy tắc mật khẩu"));
        assert!(made.table.contains("`<script>alert(1)</script>`"));
        assert!(made.written.contains("- Textbox Tên tài khoản: "));
        assert!(
            made.written.contains("- An toàn thông tin: 10"),
            "{}",
            made.written
        );
        // What is not known is told instead of being made up.
        let notes = made.notes.join("\n");
        let bare = Screen {
            requirement: String::new(),
            ..login()
        };
        let table = tests(&bare, "").unwrap().table;
        assert!(
            table.starts_with("| Mã | Tiêu đề | Tiền điều kiện |"),
            "{table}"
        );
        assert!(notes.contains("upper limit of: Mật khẩu."), "{notes}");
        assert!(notes.contains("effect of a click of: Đăng nhập."));
        let lines = from_markdown(&made.table, &files);
        assert!(!lines.iter().any(Line::lacks_something));
    }

    #[test]
    fn screens_that_cannot_be_tested_are_refused() {
        let with = |change: fn(&mut Screen)| {
            let mut screen = login();
            change(&mut screen);
            tests(&screen, "").unwrap_err()
        };
        assert!(with(|screen| screen.code = "TC 1".into()).contains("spaces"));
        assert!(with(|screen| screen.controls.clear()).contains("elements"));
        let problem = with(|screen| screen.controls[0].max = "hai mươi".into());
        assert!(problem.starts_with("Textbox Tên tài khoản: "), "{problem}");
    }
}
