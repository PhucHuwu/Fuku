//! Turns the wireframes of a document into a page that people click through. What leads from one screen to another
//! comes from its screen flows. The page has no scripts, so that it can be sent to anybody.

use std::{collections::BTreeSet, fmt::Write as _, sync::LazyLock};

use fuku_diagram::{Diagram, Flows, Part, PartSort as Sort, Wireframe, same};
use regex::Regex;

use crate::{
    grid::{Cell, Grid, Row},
    markdown::{Block, plain},
    word::escape,
};

const STYLE: &str = include_str!("prototype.css");
/// How many rows a table or a list shows, as in the picture.
const ROWS: usize = 3;
/// A control with one or two letters says too little to be found in a sentence.
const SHORTEST: usize = 2;

static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Za-z]{1,8}[-_]?\d+\b").unwrap());
/// What takes people back to where they came from.
static BACK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(hủy|hủy bỏ|đóng|quay lại|trở lại|trở về|bỏ qua)$").unwrap());

/// How an arrow begins that tells what people press. Others tell what comes of it, such as `Sai mật khẩu`.
static PRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ (bấm|nhấn|nhấp|chạm|click|chọn|mở|vào|xem|quay|trở|về|đi) ").unwrap()
});
/// Or what happens without anybody.
static ALONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^ (hết|sau|quá|tự|hệ thống) ").unwrap());

/// What the table below a wireframe says about one number: the name of a column, and its cell.
type Note = (String, Vec<(String, String)>);

#[derive(Default)]
struct Screen {
    /// Such as MH01, when the screen flow has one.
    code: String,
    name: String,
    frame: Option<Wireframe>,
    notes: Vec<Note>,
    /// What people do there, and which screen comes then.
    moves: Vec<(String, usize)>,
}

pub(crate) struct Prototype {
    pub page: String,
    /// How many screens it has, and how many ways between them.
    pub screens: usize,
    pub moves: usize,
    pub remarks: Vec<String>,
}

/// Finds all diagrams, also those in lists and quotes, and the tables between them.
fn flat<'a>(blocks: &'a [Block], found: &mut Vec<&'a Block>) {
    for block in blocks {
        match block {
            Block::List { items, .. } | Block::Steps { items, .. } => {
                items.iter().for_each(|item| flat(item, found));
            }
            Block::Quote(blocks) => flat(blocks, found),
            _ => found.push(block),
        }
    }
}

/// How many wireframes there are.
pub(crate) fn count(blocks: &[Block]) -> usize {
    let mut found = Vec::new();
    flat(blocks, &mut found);
    let wireframe =
        |block: &&&Block| matches!(block, Block::Diagram((kind, _)) if *kind == "wireframe");
    found.iter().filter(wireframe).count()
}

/// The rows of a table that explains numbers.
fn notes(table: &[Vec<Cell>]) -> Option<Vec<Note>> {
    let grid = Grid::of(table);
    let head = grid.rows.iter().find_map(|row| match row {
        Row::Head(names) => Some(names.iter().map(|name| plain(name)).collect::<Vec<_>>()),
        _ => None,
    })?;
    if !matches!(&same(head.first()?)[..], "số" | "stt" | "#" | "no" | "no.") {
        return None;
    }
    let cells = grid.rows.iter().filter_map(|row| match row {
        Row::Cells(cells) => Some(cells),
        _ => None,
    });
    let notes = cells.filter_map(|cells| {
        let number = plain(cells.first()?).trim().to_string();
        let said = head.iter().zip(*cells).skip(1);
        let said = said.map(|(name, cell)| (name.clone(), plain(cell).trim().to_string()));
        Some((number, said.filter(|(_, text)| !text.is_empty()).collect()))
    });
    Some(notes.collect())
}

/// The words of a text, with a space on both sides, so that whole words can be found in it.
fn words(text: &str) -> String {
    let text = same(text);
    let words = text.split(|sign: char| !sign.is_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// A name without the code that some documents write before or behind it.
fn bare(name: &str, code: &str) -> String {
    let name = if code.is_empty() {
        name.to_string()
    } else {
        name.replace(code, "")
    };
    name.trim_matches(|sign: char| !sign.is_alphanumeric())
        .into()
}

/// All screens of a document, and the one where people start.
fn gather(blocks: &[Block]) -> (Vec<Screen>, usize) {
    let mut all = Vec::new();
    flat(blocks, &mut all);
    let mut screens: Vec<Screen> = Vec::new();
    let mut flows: Vec<Flows> = Vec::new();
    // The code of a screen is mostly in the heading above it.
    let mut heading = String::new();
    // Only the first table below a wireframe is about it.
    let mut open = false;
    for block in all {
        match block {
            Block::Heading(_, spans) => {
                heading = plain(spans);
                open = false;
            }
            Block::Table(table) if open => {
                if let Some(found) = notes(table)
                    && let Some(screen) = screens.last_mut()
                {
                    screen.notes = found;
                    open = false;
                }
            }
            Block::Diagram((kind, text)) => match Diagram::parse(kind, text) {
                Ok(Diagram::Wireframe(frame)) => {
                    let code = [frame.title(), &heading[..]];
                    let code = code.iter().find_map(|text| CODE.find(text));
                    let code = code.map_or("", |code| code.as_str()).to_string();
                    let name = bare(frame.title(), &code);
                    let name = if name.is_empty() { code.clone() } else { name };
                    screens.push(Screen {
                        code,
                        name,
                        frame: Some(frame),
                        ..Screen::default()
                    });
                    open = true;
                }
                Ok(Diagram::Flows(found)) if *kind == "screens" => flows.push(found),
                _ => {}
            },
            _ => {}
        }
    }
    // Codes in headings can also be those of use cases. Only a screen flow says what the code of a screen is.
    let known: BTreeSet<String> = flows
        .iter()
        .flat_map(|flow| flow.screens().map(|(code, _)| same(code)))
        .collect();
    for screen in &mut screens {
        if !known.contains(&same(&screen.code)) {
            screen.code.clear();
        }
    }
    let mut start = None;
    for flow in &flows {
        let mut at = Vec::new();
        for (code, name) in flow.screens() {
            let by_code = |screen: &Screen| same(&screen.code) == same(code);
            let by_name =
                |screen: &Screen| screen.code.is_empty() && words(&screen.name) == words(name);
            let found = screens.iter().position(by_code);
            let found = found.or_else(|| screens.iter().position(by_name));
            let index = found.unwrap_or_else(|| {
                screens.push(Screen::default());
                screens.len() - 1
            });
            screens[index].code = code.into();
            if screens[index].name.is_empty() {
                screens[index].name = name.into();
            }
            at.push((code, index));
        }
        let find = |code: &str| at.iter().find(|(own, _)| *own == code).map(|(_, at)| *at);
        for (from, to, label) in flow.moves() {
            match (from.and_then(find), find(to)) {
                (Some(from), Some(to)) => {
                    let known = screens[from].moves.iter();
                    if !known.clone().any(|one| one.0 == label && one.1 == to) {
                        screens[from].moves.push((label.into(), to));
                    }
                }
                (None, to) => start = start.or(to),
                _ => {}
            }
        }
        start = start.or(at.first().map(|(_, index)| *index));
    }
    (screens, start.unwrap_or(0))
}

/// Something on a screen that people press: its part and its text there. All rows of a table or a list are one.
type Control = (usize, usize);

/// Where each control leads to, and what people do in other ways.
#[derive(Default)]
struct Ways {
    by_control: Vec<(Control, Vec<(String, usize)>)>,
    rest: Vec<(String, usize)>,
}

impl Ways {
    fn add(&mut self, control: Control, way: (String, usize)) {
        match self.by_control.iter_mut().find(|(own, _)| *own == control) {
            Some((_, ways)) => ways.push(way),
            None => self.by_control.push((control, vec![way])),
        }
    }

    fn of(&self, control: Control) -> &[(String, usize)] {
        let found = self.by_control.iter().find(|(own, _)| *own == control);
        found.map_or(&[], |(_, ways)| ways)
    }
}

fn ways(screens: &[Screen], index: usize) -> Ways {
    let mut ways = Ways::default();
    let screen = &screens[index];
    let Some(frame) = &screen.frame else {
        ways.rest = screen.moves.clone();
        return ways;
    };
    let parts: Vec<&Part> = frame.rows().iter().flatten().collect();
    let pressed = |sort| matches!(sort, Sort::Button | Sort::Link | Sort::Menu | Sort::Tabs);
    let mut controls = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        if pressed(part.sort) {
            let texts = part.texts.iter().enumerate();
            controls.extend(texts.map(|(which, text)| ((at, which), words(text))));
        }
    }
    let many = parts
        .iter()
        .position(|part| matches!(part.sort, Sort::Table | Sort::List));
    // The last button is what the screen is for.
    let main = parts.iter().rposition(|part| part.sort == Sort::Button);
    let main = main.and_then(|at| Some((at, parts[at].texts.len().checked_sub(1)?)));
    for (label, to) in &screen.moves {
        let said = words(label);
        let target = words(&screens[*to].name);
        // Of two that fit as well, the later one is mostly a button, and not in the menu.
        let best = |fits: &dyn Fn(&str) -> bool| {
            let long = |text: &str| text.trim().chars().count();
            let fitting = controls
                .iter()
                .filter(|(_, text)| fits(text) && long(text) >= SHORTEST);
            let best = fitting.max_by_key(|(_, text)| long(text));
            best.map(|(control, _)| *control)
        };
        let row = many.filter(|_| said.starts_with(" chọn ") || said.contains(" dòng "));
        let control = if ALONE.is_match(&said) {
            None
        } else if let Some(named) = best(&|text| said.contains(text)) {
            Some(named)
        } else if let Some(at) = row {
            Some((at, 0))
        } else {
            let press = label.is_empty() || PRESS.is_match(&said);
            let alike = |text: &str| target.contains(text) || text.contains(&target);
            best(&|text| press && alike(text)).or(main)
        };
        let way = (label.clone(), *to);
        match control {
            Some(control) => ways.add(control, way),
            None => ways.rest.push(way),
        }
    }
    let before: BTreeSet<usize> = (0..screens.len())
        .filter(|at| screens[*at].moves.iter().any(|(_, to)| *to == index))
        .collect();
    for (control, text) in &controls {
        if !ways.of(*control).is_empty() {
            continue;
        }
        let named = screens.iter().position(|one| words(&one.name) == *text);
        let back = || {
            let only = before.first().filter(|_| before.len() == 1);
            only.copied().filter(|_| BACK.is_match(text.trim()))
        };
        if let Some(to) = named.filter(|to| *to != index).or_else(back) {
            ways.add(*control, (String::new(), to));
        }
    }
    ways
}

/// What a control looks like, with the screens that it leads to. When there are several, people choose what happens.
fn control(screens: &[Screen], text: &str, class: &str, ways: &[(String, usize)]) -> String {
    let text = escape(text);
    match ways {
        [] => format!(r#"<span class="{class} idle">{text}</span>"#),
        [(label, to)] => {
            let label = escape(label);
            format!(r##"<a class="{class}" href="#mh-{to}" title="{label}">{text}</a>"##)
        }
        ways => {
            let list: String = ways.iter().map(|way| choice(screens, way)).collect();
            format!(
                r#"<details class="choice" name="open"><summary class="{class}">{text}</summary><div>{list}</div></details>"#
            )
        }
    }
}

fn choice(screens: &[Screen], (label, to): &(String, usize)) -> String {
    let name = escape(&screens[*to].name);
    let label = if label.is_empty() {
        String::new()
    } else {
        format!("<b>{}</b>", escape(label))
    };
    format!(r##"<a href="#mh-{to}">{label}<span>{name}</span></a>"##)
}

fn field(part: &Part) -> String {
    let label = part.texts.join(" ");
    let value = escape(&part.value);
    let secret = same(&label).contains("mật khẩu");
    let kind = if secret { "password" } else { "text" };
    let inner = match part.sort {
        Sort::Area => format!(r#"<textarea rows="3">{value}</textarea>"#),
        Sort::Choice => {
            let shown = if value.is_empty() {
                "Chọn…"
            } else {
                &value
            };
            format!("<select><option>{shown}</option></select>")
        }
        Sort::Date => format!(r#"<input placeholder="dd/mm/yyyy" value="{value}">"#),
        _ => format!(r#"<input type="{kind}" value="{value}">"#),
    };
    let (label, needed) = match label.trim().strip_suffix('*') {
        Some(label) => (label.trim_end().to_string(), "<i>*</i>"),
        None => (label, ""),
    };
    format!(
        "<label><span>{}{needed}</span>{inner}</label>",
        escape(&label)
    )
}

fn part(screens: &[Screen], screen: &Screen, ways: &Ways, at: usize, part: &Part) -> String {
    let texts = || part.texts.iter().enumerate();
    let pressed = |class: &str| {
        // Without the name of this screen in it, a menu shows its first entry as the one that is open.
        let here = texts().position(|(_, text)| words(text) == words(&screen.name));
        let here = here.unwrap_or(0);
        let each = texts().map(|(which, text)| {
            let class = if class == "item" && which == here {
                "item here"
            } else {
                class
            };
            control(screens, text, class, ways.of((at, which)))
        });
        each.collect::<String>()
    };
    let all = escape(&part.texts.join(" "));
    let inner = match part.sort {
        Sort::Menu => format!(r#"<div class="menu">{}</div>"#, pressed("item")),
        Sort::Tabs => format!(r#"<div class="tabs">{}</div>"#, pressed("item")),
        Sort::Link => format!(r#"<div class="links">{}</div>"#, pressed("link")),
        Sort::Button => format!(r#"<div class="buttons">{}</div>"#, pressed("button")),
        Sort::Heading => format!("<h2>{all}</h2>"),
        Sort::Text => texts()
            .map(|(_, text)| format!("<p>{}</p>", escape(text)))
            .collect(),
        Sort::Notice => format!(r#"<p class="notice">{all}</p>"#),
        Sort::Picture => format!(r#"<div class="image">{all}</div>"#),
        Sort::Search => {
            let text = if all.is_empty() { "Tìm kiếm" } else { &all };
            format!(r#"<input class="search" placeholder="{text}" aria-label="{text}">"#)
        }
        Sort::Check | Sort::Radio => {
            let kind = if part.sort == Sort::Check {
                "checkbox"
            } else {
                "radio"
            };
            let group = format!("{}-{at}", escape(&screen.code));
            let each = texts().map(|(_, text)| {
                let text = escape(text);
                format!(r#"<label><input type="{kind}" name="{group}">{text}</label>"#)
            });
            format!(r#"<div class="options">{}</div>"#, each.collect::<String>())
        }
        Sort::Table => {
            let head = texts().map(|(_, text)| format!("<th>{}</th>", escape(text)));
            let ways = ways.of((at, 0));
            let rows = (0..ROWS).map(|_| {
                let cells = texts().map(|(which, _)| {
                    let link = match (which, ways) {
                        (0, [(label, to), ..]) => format!(
                            r##"<a href="#mh-{to}" title="{0}" aria-label="{0}"></a>"##,
                            escape(label)
                        ),
                        _ => String::new(),
                    };
                    format!("<td>{link}<s></s></td>")
                });
                format!("<tr>{}</tr>", cells.collect::<String>())
            });
            let (head, rows) = (head.collect::<String>(), rows.collect::<String>());
            format!(r#"<div class="table"><table><tr>{head}</tr>{rows}</table></div>"#)
        }
        Sort::List => {
            let rows = (0..ROWS).filter_map(|row| part.texts.get(row).or(part.texts.first()));
            let rows = rows.map(|text| control(screens, text, "row", ways.of((at, 0))));
            format!(r#"<div class="list">{}</div>"#, rows.collect::<String>())
        }
        Sort::Field | Sort::Area | Sort::Choice | Sort::Date => field(part),
    };
    format!(
        r#"<div class="part">{}{inner}</div>"#,
        badge(screen, &part.number)
    )
}

/// The number of a part. It opens what the document says about it.
fn badge(screen: &Screen, number: &str) -> String {
    if number.is_empty() {
        return String::new();
    }
    let note = screen.notes.iter().find(|(own, _)| own == number);
    let Some((_, said)) = note.filter(|(_, said)| !said.is_empty()) else {
        return format!(r#"<span class="number">{number}</span>"#);
    };
    let mut list = String::new();
    for (name, text) in said {
        let text = escape(text).replace('\n', "<br>");
        let _ = write!(list, "<dt>{}</dt><dd>{text}</dd>", escape(name));
    }
    format!(
        r#"<details class="note" name="open"><summary class="number" title="Mô tả">{number}</summary><dl>{list}</dl></details>"#
    )
}

fn named(screen: &Screen) -> String {
    let name = escape(&screen.name);
    if screen.code.is_empty() {
        name
    } else {
        format!("<small>{}</small> {name}", escape(&screen.code))
    }
}

/// A list of names that is not longer than a message should be.
fn some(names: &[String]) -> String {
    const MOST: usize = 5;
    let shown = names.iter().take(MOST).cloned().collect::<Vec<_>>();
    let more = names.len().saturating_sub(MOST);
    let more = if more > 0 {
        format!(", … (+{more})")
    } else {
        String::new()
    };
    shown.join(", ") + &more
}

/// `name` is used when the document has no title.
pub(crate) fn prototype(name: &str, blocks: &[Block]) -> Prototype {
    let title = blocks.iter().find_map(|block| match block {
        Block::Heading(1, spans) => Some(plain(spans)),
        _ => None,
    });
    let title = title.unwrap_or_else(|| name.into());
    let (screens, start) = gather(blocks);
    let (mut list, mut pages) = (String::new(), String::new());
    let mut moves = 0;
    for (index, screen) in screens.iter().enumerate() {
        let first = if index == start { " first" } else { "" };
        let own = ways(&screens, index);
        moves += own.by_control.len() + own.rest.len();
        let name = named(screen);
        let _ = write!(
            list,
            r##"<li class="to-{index}{first}"><a href="#mh-{index}">{name}</a></li>"##
        );
        let (mut inner, mut at, mut phone) = (String::new(), 0, "");
        match &screen.frame {
            Some(frame) => {
                if frame.phone() {
                    phone = " phone";
                }
                for row in frame.rows() {
                    inner.push_str(r#"<div class="line">"#);
                    for one in row {
                        inner.push_str(&part(&screens, screen, &own, at, one));
                        at += 1;
                    }
                    inner.push_str("</div>");
                }
            }
            None => inner.push_str(r#"<p class="empty">Màn hình này chưa có wireframe.</p>"#),
        }
        if !own.rest.is_empty() {
            let rest = own.rest.iter().map(|way| choice(&screens, way));
            let rest = rest.collect::<String>();
            let _ = write!(inner, r#"<div class="rest"><p>Đi tiếp</p>{rest}</div>"#);
        }
        let plain = escape(&screen.name);
        let _ = writeln!(
            pages,
            r#"<section id="mh-{index}" class="screen{first}{phone}" aria-label="{plain}"><header>{plain}</header><div class="body">{inner}</div></section>"#
        );
    }
    // The list shows where people are.
    let mut here = String::new();
    for index in 0..screens.len() {
        let _ = writeln!(
            here,
            "body:has(#mh-{index}:target) .to-{index} a {{ background: #e4e9f5; font-weight: 600; }}"
        );
    }
    let title = escape(&title);
    let page = format!(
        "<!doctype html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n<style>\n{STYLE}{here}</style>\n</head>\n<body>\n\
         <nav><h1>{title}</h1><label><input type=\"checkbox\" id=\"numbers\" checked>Số và mô tả</label><ol>{list}</ol></nav>\n\
         <main>\n{pages}</main>\n</body>\n</html>\n"
    );
    Prototype {
        page,
        moves,
        remarks: remarks(&screens, start),
        screens: screens.len(),
    }
}

/// What the user should know before customers see it.
fn remarks(screens: &[Screen], start: usize) -> Vec<String> {
    let mut remarks = Vec::new();
    let name = |screen: &Screen| {
        let name = format!("{} {}", screen.code, screen.name);
        name.trim().to_string()
    };
    if screens.iter().all(|screen| screen.moves.is_empty()) {
        remarks.push("Tài liệu chưa có screen flow, nên chỉ những nút và mục menu trùng tên màn hình mới bấm được.".into());
    } else {
        // Menus lead to screens as well.
        let mut reached: BTreeSet<usize> = [start].into();
        for index in 0..screens.len() {
            let ways = ways(screens, index);
            let all = ways.by_control.iter().flat_map(|(_, ways)| ways);
            reached.extend(all.chain(&ways.rest).map(|(_, to)| *to));
        }
        let lost = (0..screens.len()).filter(|index| !reached.contains(index));
        let lost: Vec<String> = lost.map(|index| name(&screens[index])).collect();
        if !lost.is_empty() {
            remarks.push(format!(
                "Không nút nào dẫn tới {}. Người xem chỉ mở được từ danh sách bên trái.",
                some(&lost)
            ));
        }
    }
    let bare = screens.iter().filter(|screen| screen.frame.is_none());
    let bare: Vec<String> = bare.map(name).collect();
    if !bare.is_empty() {
        remarks.push(format!(
            "Chưa có wireframe cho {}. Trang của những màn hình này chỉ có tên.",
            some(&bare)
        ));
    }
    remarks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Files, markdown::parse};

    const FLOW: &str = "```screens\nBắt đầu -> MH01\nMH01: Đăng nhập\nMH02: Lịch của tôi\nMH03: Đặt lịch\nMH01 -> MH02: Đăng nhập đúng\nMH01 -> MH01b2: Bấm Quên mật khẩu\nMH01b2: Quên mật khẩu\nMH02 -> MH03: Chọn một giờ trống\nMH03 -> MH02: Đặt thành công\nMH03 -> MH01: Hết phiên đăng nhập\n```\n";

    fn blocks(text: &str) -> Vec<Block> {
        let folder = tempfile::tempdir().unwrap();
        parse(text, &Files::open(folder.path()).unwrap()).blocks
    }

    fn document() -> Vec<Block> {
        let flow = FLOW.replace("MH01b2", "MH04");
        blocks(&format!(
            "# Khám & chữa\n\n{flow}\n## MH01 Đăng nhập\n\n```wireframe\nMàn hình: Đăng nhập\nThiết bị: điện thoại\n1 Ô nhập: Mật khẩu *\n2 Liên kết: Quên mật khẩu\n3 Nút: Đăng nhập\n```\n\n| Số | Quy tắc |\n|---|---|\n| 1 | Chữ & số |\n\n## MH02 Lịch của tôi\n\n```wireframe\nMàn hình: MH02 - Lịch của tôi\nMenu: Trang chủ | Lịch của tôi | Đặt lịch\n1 Bảng: Giờ | Bác sĩ\n```\n\n## Đặt lịch\n\n```wireframe\nMàn hình: Đặt lịch\n1 Ô ngày: Ngày khám = 01/02/2027\n2 Nút: Hủy | Lưu\n```\n"
        ))
    }

    #[test]
    fn buttons_lead_to_the_next_screen() {
        let blocks = document();
        assert_eq!(count(&blocks), 3);
        let (screens, start) = gather(&blocks);
        let told = screens.iter().map(|one| (&one.code[..], &one.name[..]));
        let told: Vec<_> = told.collect();
        let names = [
            ("MH01", "Đăng nhập"),
            ("MH02", "Lịch của tôi"),
            ("MH03", "Đặt lịch"),
            ("MH04", "Quên mật khẩu"),
        ];
        assert_eq!((told, start), (names.to_vec(), 0));
        let led = |index, control| {
            let ways = ways(&screens, index);
            ways.of(control).iter().map(|way| way.1).collect::<Vec<_>>()
        };
        // The button and the link are named on their arrows.
        assert_eq!((led(0, (2, 0)), led(0, (1, 0))), (vec![1], vec![3]));
        // People choose something from the table, and the menu knows the screens by their names.
        assert_eq!((led(1, (1, 0)), led(1, (0, 2))), (vec![2], vec![2]));
        assert_eq!(led(1, (0, 1)), [0; 0]);
        // What comes of it belongs to the main button. Hủy leads back.
        assert_eq!((led(2, (1, 1)), led(2, (1, 0))), (vec![1], vec![1]));
        // Nobody presses anything for this.
        assert_eq!(ways(&screens, 2).rest, [("Hết phiên đăng nhập".into(), 0)]);
    }

    #[test]
    fn the_page_needs_nothing_else() {
        let Prototype {
            page,
            screens,
            moves,
            remarks,
        } = prototype("SRS", &document());
        assert_eq!((screens, moves), (4, 7));
        assert!(page.contains("<title>Khám &amp; chữa</title>"));
        assert!(page.contains("<dt>Quy tắc</dt><dd>Chữ &amp; số</dd>"));
        assert!(page.contains(r#"<input type="password""#) && page.contains("screen first phone"));
        assert!(page.contains(r#"<span class="item here idle">Lịch của tôi"#));
        assert!(
            !page.contains("<script") && !page.contains("http://") && !page.contains("https://")
        );
        assert_eq!(remarks.len(), 1, "{remarks:?}");
        assert!(remarks[0].contains("Chưa có wireframe cho MH04 Quên mật khẩu"));
    }

    #[test]
    fn several_ways_from_one_button_are_a_choice() {
        let text = "```screens\nMH1: Gửi đơn\nMH2: Đã gửi\nMH3: Báo lỗi\nMH1 -> MH2: Gửi thành công\nMH1 -> MH3: Thiếu giấy tờ\n```\n\n```wireframe\nMàn hình: Gửi đơn\n1 Nút: Nộp\n```\n";
        let page = prototype("Đơn", &blocks(text)).page;
        assert!(page.contains("<title>Đơn</title>"));
        assert!(page.contains(r##"<a href="#mh-2"><b>Thiếu giấy tờ</b><span>Báo lỗi</span></a>"##));
    }

    #[test]
    fn without_a_screen_flow_only_names_lead_further() {
        let text = "```wireframe\nMàn hình: Trang chủ\nMenu: Trang chủ | Báo cáo\n```\n\n```wireframe\nMàn hình: Báo cáo\n1 Nút: In\n```\n";
        let Prototype { moves, remarks, .. } = prototype("A", &blocks(text));
        assert_eq!(moves, 1);
        assert!(remarks[0].contains("chưa có screen flow"), "{remarks:?}");
        let text = text.to_string()
            + "\n```screens\nMH1: Trang chủ\nMH2: Đăng nhập\nMH2 -> MH1: Đăng nhập đúng\nMH3: Hồ sơ\nMH3 -> MH1: Xong\n```\n";
        let remarks = prototype("A", &blocks(&text)).remarks;
        assert!(
            remarks[0].contains("Không nút nào dẫn tới MH2 Đăng nhập, MH3 Hồ sơ."),
            "{remarks:?}"
        );
    }
}
