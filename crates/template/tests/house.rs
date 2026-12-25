//! Word files of companies that documents are written into.

mod common;

use common::{add_part, edit_part, fixture, hidden_text, lines_of, part, part_names};
use fuku_template::{
    house::{Change, Choice, Choices, Day, Facts, Field, House, Kind, Role, begin_of},
    mark,
};
use serde_json::Value;

const PAGE: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;

/// A Word file with this body, and the styles of a sample.
fn file(body: &str) -> Vec<u8> {
    edit_part(&fixture("srs-plain.docx"), "word/document.xml", |xml| {
        let start = xml.find("<w:body>").unwrap() + "<w:body>".len();
        let end = xml.rfind("<w:sectPr").unwrap();
        format!("{}{body}{}", &xml[..start], &xml[end..])
    })
}

fn styled(style: &str, text: &str) -> String {
    let text = text.replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

fn line(text: &str) -> String {
    styled("Normal", text)
}

fn heading(text: &str) -> String {
    styled("Heading1", text)
}

fn table(rows: &[&[&str]]) -> String {
    let cell = |text: &&str| format!("<w:tc><w:tcPr/>{}</w:tc>", line(text));
    let row = |cells: &&[&str]| {
        let cells: String = cells.iter().map(cell).collect();
        format!("<w:tr>{cells}</w:tr>")
    };
    let rows: String = rows.iter().map(row).collect();
    format!("<w:tbl><w:tblPr/><w:tblGrid/>{rows}</w:tbl>")
}

/// A row as Word writes it: every cell with its colour, how many columns it covers and what is in it.
fn row(on_top: bool, cells: &[(&str, usize, &str)]) -> String {
    let cell = |(color, span, inside): &(&str, usize, &str)| {
        let span = match span {
            1 => String::new(),
            span => format!(r#"<w:gridSpan w:val="{span}"/>"#),
        };
        let shade = match *color {
            "" => String::new(),
            color => format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{color}"/>"#),
        };
        format!("<w:tc><w:tcPr>{span}{shade}</w:tcPr>{inside}</w:tc>")
    };
    let cells: String = cells.iter().map(cell).collect();
    let top = if on_top { "<w:tblHeader/>" } else { "" };
    format!("<w:tr><w:trPr>{top}</w:trPr>{cells}</w:tr>")
}

fn grid(rows: &[String]) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/></w:tblPr><w:tblGrid/>{}</w:tbl>"#,
        rows.concat()
    )
}

/// Gives all pages a header.
fn with_header(file: &[u8], inside: &str) -> Vec<u8> {
    let word = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let header = format!(r#"<w:hdr xmlns:w="{word}">{inside}</w:hdr>"#);
    let file = add_part(file, "word/header7.xml", &header);
    let file = edit_part(&file, "[Content_Types].xml", |xml| {
        let kind = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
        let own =
            format!(r#"<Override PartName="/word/header7.xml" ContentType="{kind}"/></Types>"#);
        xml.replace("</Types>", &own)
    });
    let file = edit_part(&file, "word/_rels/document.xml.rels", |xml| {
        let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";
        let own = format!(
            r#"<Relationship Id="rId77" Type="{kind}" Target="header7.xml"/></Relationships>"#
        );
        xml.replace("</Relationships>", &own)
    });
    edit_part(&file, "word/document.xml", |xml| {
        let at = xml.rfind("<w:pgSz").unwrap();
        let link = r#"<w:headerReference w:type="default" r:id="rId77"/>"#;
        format!("{}{link}{}", &xml[..at], &xml[at..])
    })
}

fn facts(values: &[(Role, &str)]) -> Facts {
    let values = values.iter().map(|(role, text)| (*role, text.to_string()));
    Facts {
        values: values.collect(),
        changes: Vec::new(),
        today: Day {
            year: 2026,
            month: 12,
            day: 25,
        },
    }
}

fn change(version: &str, content: &str) -> Change {
    Change {
        version: version.into(),
        date: "20/12/2026".into(),
        author: "Hoa".into(),
        content: content.into(),
        ..Change::default()
    }
}

fn open(file: &[u8]) -> House {
    House::open(file, &Choices::default()).unwrap()
}

/// An old document that somebody has made by hand.
fn sample() -> Vec<u8> {
    let cover = [
        "CÔNG TY SAO MAI",
        "TÀI LIỆU PHÂN TÍCH YÊU CẦU",
        "Dự án: Quản lý nhân sự",
        "Phiên bản: 2.1",
        "Hà Nội, tháng 08 năm 2025",
    ];
    let cover: String = cover.map(line).concat();
    let old = [
        heading("Giới thiệu"),
        line("Phần mềm quản lý nhân sự của khách hàng cũ."),
        heading("Phạm vi"),
        line("Chấm công và tính lương."),
    ];
    file(&format!("{cover}{PAGE}{}", old.concat()))
}

fn content() -> Vec<u8> {
    file(&format!(
        "{}{}",
        heading("Mục đích"),
        line("Mô tả việc mượn sách.")
    ))
}

/// The same with a table of contents above it.
fn listed_content() -> Vec<u8> {
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let field = r#"<w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h </w:instrText></w:r>"#;
    let entry = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr>{}{field}{}<w:r><w:t>Mục đích</w:t></w:r></w:p>"#,
        mark("begin"),
        mark("separate"),
    );
    let end = format!("<w:p>{}</w:p>", mark("end"));
    file(&format!("{entry}{end}{}", heading("Mục đích")))
}

fn library() -> Facts {
    facts(&[
        (Role::Title, "Đặc tả yêu cầu phần mềm"),
        (Role::Project, "Mượn trả sách"),
        (Role::Version, "0.3"),
        (Role::Date, "25/12/2026"),
        (Role::Company, "Công ty Sao Mai"),
    ])
}

/// The texts on the pages that can be chosen: what they say, what they are, and whether that is still missing.
fn spots(house: House, facts: &Facts) -> Vec<(String, String, Option<Role>, bool)> {
    fn collect(value: &Value, found: &mut Vec<(String, String, Option<Role>, bool)>) {
        if let Some(spot) = value.get("spot").filter(|spot| !spot.is_null()) {
            let id = spot["id"].as_str().unwrap().to_string();
            let role = serde_json::from_value(spot["role"].clone()).unwrap();
            let text = value["text"].as_str().unwrap().to_string();
            found.push((id, text, role, spot["missing"].as_bool().unwrap()));
        }
        let inside: Box<dyn Iterator<Item = &Value>> = match value {
            Value::Array(all) => Box::new(all.iter()),
            Value::Object(all) => Box::new(all.values()),
            _ => return,
        };
        inside.for_each(|value| collect(value, found));
    }
    let front = house.show(&content(), facts).unwrap();
    let mut found = Vec::new();
    collect(&serde_json::to_value(front.pages).unwrap(), &mut found);
    found
}

#[test]
fn an_old_document_becomes_the_cover_of_a_new_one() {
    let written = open(&sample()).write(&content(), &library()).unwrap();
    assert_eq!(
        lines_of(&written),
        [
            "CÔNG TY SAO MAI",
            "ĐẶC TẢ YÊU CẦU PHẦN MỀM",
            "Dự án: Mượn trả sách",
            "Phiên bản: 0.3",
            "Hà Nội, tháng 12 năm 2026",
            "Mục đích",
            "Mô tả việc mượn sách.",
        ]
    );
    let hidden = hidden_text(&written);
    assert!(!hidden.contains("nhân sự") && !hidden.contains("tính lương"));
}

#[test]
fn a_form_says_in_brackets_what_belongs_there() {
    let form = [
        "<Project Name>",
        "Software Requirement Specification",
        "Project Code: <xxx>",
        "Document Code: <xxx_SRS> – v<x.x>",
    ];
    let form = file(&format!(
        "{}{PAGE}{}",
        form.map(line).concat(),
        heading("<Feature>")
    ));
    let facts = facts(&[
        (Role::Title, "Đặc tả yêu cầu"),
        (Role::Project, "Mượn trả sách"),
        (Role::ProjectCode, "TV-01"),
        (Role::Version, "1.2"),
    ]);
    let written = lines_of(&open(&form).write(&content(), &facts).unwrap());
    assert_eq!(written[0], "Mượn trả sách");
    assert_eq!(written[2], "Project Code: TV-01");
    assert!(written[3].ends_with("v1.2"), "{}", written[3]);
    assert!(!written.iter().any(|line| line.contains("Feature")));
    let missing: Vec<_> = spots(open(&form), &facts)
        .into_iter()
        .filter(|(.., missing)| *missing)
        .map(|(_, _, role, _)| role)
        .collect();
    assert_eq!(
        missing,
        [Some(Role::Code)],
        "the user sees what nobody has said yet"
    );
}

#[test]
fn names_of_tables_and_groups_take_the_colours_of_the_file() {
    let bold =
        |text: &str| format!(r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#);
    let small = |text: &str| styled("TableText", text);
    let form = file(&format!(
        "{}{}",
        heading("Đăng ký"),
        grid(&[
            row(false, &[("F8CBAD", 2, &bold("Request body"))]),
            row(
                false,
                &[("9DC3E6", 1, &bold("Tên")), ("9DC3E6", 1, &bold("Kiểu"))]
            ),
            row(false, &[("", 1, &line("email")), ("", 1, &line("String"))]),
        ])
    ));
    let point = r#"<w:p><w:pPr><w:pStyle w:val="TableText"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Báo lỗi</w:t></w:r></w:p>"#;
    let inner = grid(&[
        row(true, &[("EEF0F3", 1, &small("Mã"))]),
        row(false, &[("", 1, &small("01"))]),
    ]);
    let step = format!(
        "{}{point}{}{inner}<w:p/>",
        small("Tìm"),
        styled("Code", "SELECT 1")
    );
    let content = file(&format!(
        "{}{}",
        heading("Đặt lịch"),
        grid(&[
            row(true, &[("DDE1E7", 2, &small("Đầu vào"))]),
            row(
                true,
                &[("EEF0F3", 1, &small("STT")), ("EEF0F3", 1, &small("Xử lý"))]
            ),
            row(false, &[("DCE6F2", 2, &small("Người dùng"))]),
            row(false, &[("E8EFF7", 2, &small("Liên hệ"))]),
            row(false, &[("", 1, &small("1")), ("", 1, &step)]),
        ])
    ));
    let written = open(&form).write(&content, &library()).unwrap();
    let xml = part(&written, "word/document.xml");
    let rows: Vec<&str> = xml.split("<w:tr>").skip(1).collect();
    let fills = |row: &str| -> Vec<String> {
        let found = row.split(r#"w:fill=""#).skip(1);
        found.map(|rest| rest[..6].to_string()).collect()
    };
    assert_eq!(fills(rows[0]), ["F8CBAD"], "{}", rows[0]);
    assert_eq!(fills(rows[1]), ["9DC3E6", "9DC3E6"]);
    // As light as they were, but blue like the names of the columns.
    let light = |color: &str| {
        let part = |at: usize| u32::from_str_radix(&color[at..at + 2], 16).unwrap();
        (part(0), part(4))
    };
    let (group, deeper) = (&fills(rows[2])[0], &fills(rows[3])[0]);
    assert_eq!((light(group).0, light(deeper).0), (0xDC, 0xE8));
    assert!(light(group).1 > 0xF0, "{group}");
    // What stands in a step keeps its kind, and the table in it looks like the others.
    let step = rows[4..].concat();
    assert!(
        step.contains("<w:numPr>") && step.contains("SELECT 1"),
        "{step}"
    );
    assert_eq!(fills(rows[5]), ["9DC3E6"], "{step}");
    assert!(xml.contains("Đặt lịch") && !xml.contains("Request body"));
}

#[test]
fn every_change_gets_a_row_of_the_history() {
    let head = [
        "Ngày thay đổi",
        "Vị trí thay đổi",
        "A*, M, D",
        "Nguồn gốc",
        "Phiên bản cũ",
        "Mô tả thay đổi",
        "Phiên bản mới",
    ];
    let old = ["01/02/2025", "", "A", "", "", "Tạo mới", "1.0"];
    let form = file(&format!(
        "{}{}{PAGE}{}",
        line("BẢNG GHI NHẬN THAY ĐỔI"),
        table(&[&head, &old]),
        heading("Giới thiệu")
    ));
    let mut facts = library();
    facts.changes = vec![
        change("0.1", "Tạo mới"),
        Change {
            part: "UC05".into(),
            kind: Some(Kind::Added),
            source: "YC-12".into(),
            ..change("0.2", "Thêm gia hạn sách")
        },
        Change {
            part: "UC09".into(),
            kind: Some(Kind::Deleted),
            ..change("0.2", "Bỏ nhắc qua Zalo")
        },
    ];
    let house = open(&form);
    assert!(house.needs().history.contains(&Field::Source));
    assert!(!house.needs().history.contains(&Field::Author));
    let written = lines_of(&house.write(&content(), &facts).unwrap());
    assert_eq!(
        written[2..5],
        [
            "20/12/2026 |  | A |  |  | Tạo mới | 0.1",
            "20/12/2026 | UC05 | A | YC-12 | 0.1 | Thêm gia hạn sách | 0.2",
            "20/12/2026 | UC09 | D |  | 0.1 | Bỏ nhắc qua Zalo | 0.2",
        ]
    );
    assert_eq!(written[5], "Mục đích");
}

#[test]
fn the_user_corrects_what_a_text_is() {
    let id = |wanted: &str| {
        let spots = spots(open(&sample()), &library());
        let found = spots
            .into_iter()
            .find(|(_, text, ..)| text.contains(wanted));
        found
            .unwrap_or_else(|| panic!("{wanted} cannot be chosen"))
            .0
    };
    let choices = Choices {
        texts: [
            (id("0.3"), Choice::Keep),
            (id("Mượn trả sách"), Choice::Text("Thư viện quận".into())),
        ]
        .into(),
        ..Choices::default()
    };
    let house = House::open(&sample(), &choices).unwrap();
    assert!(!house.needs().roles.contains(&Role::Version));
    let written = lines_of(&house.write(&content(), &library()).unwrap());
    assert_eq!(written[2], "Dự án: Thư viện quận");
    assert_eq!(written[3], "Phiên bản: 2.1");
}

#[test]
fn the_user_says_where_the_content_begins() {
    let front = open(&sample()).show(&content(), &library()).unwrap();
    let scope = front.starts.iter().find(|start| start.text == "Phạm vi");
    let chosen = |id: &str| Choices {
        start: Some(id.into()),
        ..Choices::default()
    };
    let house = House::open(&sample(), &chosen(&scope.unwrap().id)).unwrap();
    let written = lines_of(&house.write(&content(), &library()).unwrap());
    assert!(written.contains(&"Giới thiệu".to_string()));
    assert!(!written.contains(&"Phạm vi".to_string()));

    let end = front.starts.last().unwrap();
    assert_eq!(end.text, "", "the end of the file is a place, too");
    let house = House::open(&sample(), &chosen(&end.id)).unwrap();
    let written = lines_of(&house.write(&content(), &library()).unwrap());
    assert_eq!(written.last().unwrap(), "Mô tả việc mượn sách.");
    assert!(written.contains(&"Chấm công và tính lương.".to_string()));
}

#[test]
fn a_table_of_contents_lists_the_new_chapters() {
    let choices = Choices {
        contents: Some(true),
        ..Choices::default()
    };
    let house = House::open(&sample(), &choices).unwrap();
    assert!(house.lists_contents());
    let written = house.write(&listed_content(), &library()).unwrap();
    let body = part(&written, "word/document.xml");
    assert!(
        body.contains("TOC "),
        "Word finds the page numbers by itself"
    );
    assert_eq!(body.matches("Mục đích").count(), 2);

    assert!(!open(&sample()).lists_contents(), "the sample has none");
    let written = open(&sample())
        .write(&listed_content(), &library())
        .unwrap();
    let body = part(&written, "word/document.xml");
    assert!(!body.contains("TOC "));
    assert_eq!(body.matches("Mục đích").count(), 1);
}

#[test]
fn headers_follow_the_document() {
    let number = r#"<w:r><w:t xml:space="preserve">Trang </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>4</w:t></w:r></w:fldSimple>"#;
    let header = format!("{}<w:p>{number}</w:p>", line("Quản lý nhân sự – v2.1"));
    let written = open(&with_header(&sample(), &header));
    let written = written.write(&content(), &library()).unwrap();
    let headers = part_names(&written);
    let header = headers.iter().find(|name| name.contains("header")).unwrap();
    let header = part(&written, header);
    assert!(header.contains("Mượn trả sách – v0.3"), "{header}");
    assert!(header.contains(" PAGE "), "page numbers go on counting");
}

#[test]
fn a_file_that_comes_back_tells_where_its_content_begins() {
    let written = open(&sample()).write(&content(), &library()).unwrap();
    let begin = begin_of(&written).unwrap();
    let front = open(&written).show(&content(), &library()).unwrap();
    assert_eq!(front.start, begin);
    let first = front.starts.iter().find(|start| start.id == begin);
    assert_eq!(first.unwrap().text, "Mục đích");
    assert_eq!(begin_of(&sample()), None);
}

#[test]
fn a_file_can_be_filled_again() {
    let once = open(&sample()).write(&content(), &library()).unwrap();
    let twice = open(&once).write(&content(), &library()).unwrap();
    assert_eq!(lines_of(&twice), lines_of(&once));
}

mod words_behind_the_text {
    use super::*;

    fn headers(file: &[u8]) -> Vec<String> {
        let names = part_names(file).into_iter();
        names
            .filter(|name| name.starts_with("word/header"))
            .map(|name| part(file, &name))
            .collect()
    }

    #[test]
    fn stand_on_every_page() {
        let file = with_header(&sample(), &line("Sao Mai"));
        let marked = mark::put(&file, "BẢN NHÁP", 0).unwrap();
        let [header] = &headers(&marked)[..] else {
            panic!("there is one header")
        };
        assert!(header.contains(r#"string="BẢN NHÁP""#) && header.contains("Sao Mai"));
        assert_eq!(lines_of(&marked), lines_of(&file));
    }

    #[test]
    fn are_replaced_by_new_ones() {
        let marked = mark::put(&sample(), "BẢN NHÁP", 0).unwrap();
        let marked = mark::put(&marked, "MẬT & \"KÍN\"", 0).unwrap();
        let headers = headers(&marked).concat();
        assert!(!headers.contains("BẢN NHÁP"));
        assert_eq!(headers.matches("MẬT &amp; &quot;KÍN&quot;").count(), 1);
    }

    #[test]
    fn can_leave_out_the_cover() {
        let turn =
            r#"<w:p><w:pPr><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:pPr></w:p>"#;
        let two = file(&format!("{}{turn}{}", line("Bìa"), heading("Giới thiệu")));
        let marked = mark::put(&two, "MẬT", 1).unwrap();
        let body = part(&marked, "word/document.xml");
        let (cover, rest) = body.split_once("Giới thiệu").unwrap();
        assert!(!cover.contains("headerReference") && rest.contains("headerReference"));
    }

    #[test]
    fn fit_between_the_corners() {
        let (width, height) = mark::size("BẢN NHÁP", 450.0);
        assert!(width > height && width < 450.0 * 1.42);
        let (_, long) = mark::size("LƯU HÀNH NỘI BỘ, KHÔNG SAO CHÉP", 450.0);
        assert!(long < height);
    }
}
