//! The Word file made from a project.

use std::collections::BTreeMap;

use fuku_documents::{
    Entry, Group, Outline, Planned, Project, Question, Text, export, read_source, srs,
};
use fuku_template::{Item, read_outline};

fn text(text: &str) -> Text {
    Text::Text(text.into())
}

fn entry(values: &[(&str, &str)]) -> Entry {
    values
        .iter()
        .map(|(name, value)| (name.to_string(), text(value)))
        .collect()
}

fn project() -> Project {
    let mut project = Project {
        name: "Đặt lịch khám An Tâm".into(),
        info: BTreeMap::from(
            [
                ("ma_tai_lieu", "AT-01"),
                ("phien_ban", "1.0"),
                ("ngay", "23/12/2026"),
                ("nguoi_lap", "Trần Minh Anh"),
            ]
            .map(|(name, value)| (name.to_string(), value.to_string())),
        ),
        ..Project::default()
    };
    let notes = "Bệnh nhân đặt lịch qua web.\n\nMỗi ca 20 phút.";
    project
        .sources
        .push(read_source("TL1", "Biên bản họp.txt", notes.as_bytes()).unwrap());
    project.questions = Some(vec![Question {
        id: "1".into(),
        text: "Có cho hủy không?".into(),
        why: String::new(),
        options: vec![],
        answer: "Có".into(),
    }]);
    let item = |title: &str| Planned {
        id: String::new(),
        title: title.into(),
        summary: String::new(),
        sources: vec![],
    };
    let group = |title: &str, items| Group {
        title: title.into(),
        items,
    };
    let outline = Outline {
        groups: vec![
            group("Lịch khám", vec![item("Đặt lịch"), item("Hủy lịch")]),
            group("Báo cáo", vec![item("Xem báo cáo")]),
        ],
    };
    project.set_outline(outline, "UC").unwrap();
    project
}

fn lines(file: &[u8]) -> Vec<String> {
    let outline = read_outline(file).unwrap();
    let mut lines = Vec::new();
    for item in outline.parts.iter().flat_map(|part| &part.items) {
        match item {
            Item::Table(table) => lines.extend(table.rows.iter().map(Item::plain)),
            item => lines.push(item.plain()),
        }
    }
    lines
}

#[test]
fn everything_that_was_written_ends_up_in_the_file() {
    let mut project = project();
    let unit = project.target(srs(), "UC01").unwrap();
    let content = entry(&[
        ("tac_nhan", "Bệnh nhân"),
        ("mo_ta", "Chọn giờ khám."),
        ("tien_dieu_kien", "Đã đăng nhập."),
        ("ket_qua", "Có lịch khám."),
        ("luong_chinh", "1. Chọn bác sĩ.\n2. Chọn giờ.\n3. Xác nhận."),
        ("luong_thay_the", "Không có."),
        ("quy_tac", "1. Mỗi ca 20 phút."),
    ]);
    let sources = ["TL1.2", "HD.1", "TL1.1"].map(String::from).to_vec();
    project
        .save_section(
            &unit,
            content,
            sources,
            vec!["Đặt trước tối đa 30 ngày".into()],
            true,
        )
        .unwrap();
    let table = project.target(srs(), "phi-chuc-nang").unwrap();
    let row = entry(&[
        ("nhom_nfr", "Hiệu năng"),
        ("yeu_cau_nfr", "Mở lịch trong 2 giây."),
        ("nguon_nfr", ""),
    ]);
    let content = Entry::from([("ds_nfr".to_string(), Text::Rows(vec![row]))]);
    project
        .save_section(&table, content, vec![], vec![], true)
        .unwrap();

    let file = export(&project, srs()).unwrap();
    let lines = lines(&file);
    let all = lines.join("\n");
    for line in [
        "Đặt lịch khám An Tâm",
        "Mã tài liệu | AT-01",
        "1.0 | 23/12/2026 | Trần Minh Anh | Tạo mới",
        "TL1 | Biên bản họp.txt",
        "HD | Câu trả lời của người dùng",
        "Lịch khám",
        "UC01 – Đặt lịch",
        "Luồng chính | Chọn bác sĩ. ⏎ Chọn giờ. ⏎ Xác nhận.",
        "Nguồn | TL1 đoạn 1, 2; HD đoạn 1",
        "UC02 – Hủy lịch",
        "Luồng chính | [Chưa viết]",
        "Báo cáo",
        "UC03 – Xem báo cáo",
        "NFR01 | Hiệu năng | Mở lịch trong 2 giây. | Giả định, cần xác nhận",
        "UC01 | Đặt trước tối đa 30 ngày",
        "NFR01 | Mở lịch trong 2 giây.",
        "Đặt lịch khám An Tâm – Đặc tả yêu cầu phần mềm",
    ] {
        assert!(
            lines.iter().any(|found| found == line),
            "{line} not in\n{all}"
        );
    }
    assert!(!all.contains("{{") && !all.contains("Mộc Lan"), "{all}");
    if let Ok(target) = std::env::var("FUKU_KEEP") {
        std::fs::write(target, file).unwrap();
    }
}

#[test]
fn an_empty_project_can_be_exported() {
    let project = Project {
        name: "Mới".into(),
        ..Project::default()
    };
    let lines = lines(&export(&project, srs()).unwrap());
    assert!(lines.iter().any(|line| line == "[Chưa viết]"));
    assert!(lines.iter().any(|line| line == "– | Không có"));
}
