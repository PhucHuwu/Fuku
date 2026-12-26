//! Tests are written into Excel files of a company that look very different.

mod common;

use common::fixture;
use fuku_template::{
    casebook::{Case, Casebook, CellShown, Extra, Line, Screen, SheetShown, show},
    house::{Change, Facts, Role, read_day},
};

fn case(id: &str, title: &str) -> Line {
    Line::Case(Box::new(Case {
        id: id.into(),
        title: title.into(),
        steps: "1. Mở trang\n2. Bấm Lưu".into(),
        data: "T-09".into(),
        expected: "Báo lỗi".into(),
        before: "Đã đăng nhập".into(),
        about: "UC07".into(),
        ..Case::default()
    }))
}

fn screens() -> Vec<Screen> {
    let screen = |name: &str, code: &str, lines| Screen {
        name: name.into(),
        code: code.into(),
        lines,
    };
    let field = Line::Group(1, "Mã thẻ".into());
    vec![
        screen(
            "Mượn sách",
            "TC_MUON",
            vec![
                field,
                case("TC_MUON_01", "Để trống"),
                case("TC_MUON_02", "Hết hạn"),
            ],
        ),
        screen("Trả sách", "TC_TRA", vec![case("TC_TRA_01", "Trả muộn")]),
    ]
}

fn facts() -> Facts {
    let values = [
        (Role::Title, "Kịch bản kiểm thử thư viện"),
        (Role::Project, "Thư viện số"),
        (Role::Code, "TV-TC"),
        (Role::Version, "0.3"),
        (Role::Author, "Hoa"),
    ];
    Facts {
        values: values.map(|(role, value)| (role, value.into())).into(),
        changes: vec![Change {
            version: "0.3".into(),
            date: "02/03/2027".into(),
            author: "Hoa".into(),
            content: "Tạo mới".into(),
            ..Change::default()
        }],
        today: read_day("02/03/2027").unwrap(),
    }
}

fn filled(form: &str, extras: &[Extra]) -> Vec<SheetShown> {
    let form = Casebook::open(&fixture(form)).unwrap();
    show(&form.write(&screens(), extras, &facts()).unwrap(), 200).unwrap()
}

/// The cells of a row with words, and `=` for what Excel works out.
fn lines(sheet: &SheetShown) -> Vec<String> {
    let text = |cell: &CellShown| match (cell.counted, &*cell.text) {
        (true, "") => "=".to_string(),
        (_, text) => text.replace('\n', " / "),
    };
    let line = |row: &Vec<CellShown>| {
        let cells = row.iter().map(text).filter(|text| !text.is_empty());
        cells.collect::<Vec<_>>().join(" | ")
    };
    let lines = sheet.rows.iter().map(line);
    lines.filter(|line| !line.is_empty()).collect()
}

#[test]
fn every_screen_gets_a_sheet_and_a_row_in_the_lists() {
    let extra = Extra {
        name: "Nhắc lịch".into(),
        rows: vec![(true, vec!["Ký hiệu".into()]), (false, vec!["An".into()])],
    };
    let sheets = filled("testcase-modules.xlsx", &[extra]);
    let names: Vec<&str> = sheets.iter().map(|sheet| &*sheet.name).collect();
    assert_eq!(
        names,
        [
            "Trang bìa",
            "Danh sách",
            "Mượn sách",
            "Trả sách",
            "Báo cáo",
            "Nhắc lịch"
        ]
    );
    let cover = lines(&sheets[0]);
    assert!(
        cover.contains(&"Tên dự án | Thư viện số".into()),
        "{cover:#?}"
    );
    assert!(cover.contains(&"Mã tài liệu | TV-TC".into()), "{cover:#?}");
    assert!(cover.contains(&"Người viết | Hoa".into()), "{cover:#?}");
    assert_eq!(
        lines(&sheets[1])[2..],
        ["= | Mượn sách | Mượn sách", "= | Trả sách | Trả sách"]
    );
    assert_eq!(
        lines(&sheets[2]),
        [
            "Chức năng | Mượn sách",
            "Yêu cầu | UC07",
            "Người kiểm thử",
            "Đạt | Lỗi | Chưa chạy | Bỏ qua | Tổng số",
            "= | = | = | = | =",
            "Mã | Tên test case | Điều kiện trước | Các bước | Dữ liệu | Kết quả mong đợi | Kết quả | Ngày chạy | Người chạy | Ghi chú",
            "Mã thẻ",
            "TC_MUON_01 | Để trống | Đã đăng nhập | 1. Mở trang / 2. Bấm Lưu | T-09 | Báo lỗi | UC07",
            "TC_MUON_02 | Hết hạn | Đã đăng nhập | 1. Mở trang / 2. Bấm Lưu | T-09 | Báo lỗi | UC07",
        ]
    );
    let report = lines(&sheets[4]);
    assert_eq!(report[2], "1 | Mượn sách | = | = | = | = | =");
    assert_eq!(report[4], "Tổng cộng | = | = | = | = | =");
    let all: String = sheets.iter().flat_map(lines).collect();
    for old in ["Trần", "Quốc", "OTP", "An Tâm", "UC-0"] {
        assert!(!all.contains(old), "{old} is about the old project");
    }
}

#[test]
fn a_file_with_one_sheet_gets_all_tests_there() {
    let sheets = filled("testcase-flat.xlsx", &[]);
    let names: Vec<&str> = sheets.iter().map(|sheet| &*sheet.name).collect();
    assert_eq!(names, ["Test case"]);
    let lines = lines(&sheets[0]);
    assert_eq!(lines[0], "KỊCH BẢN KIỂM THỬ THƯ VIỆN");
    let from = lines.iter().position(|line| line == "Mượn sách").unwrap();
    assert_eq!(
        lines[from..],
        [
            "Mượn sách",
            "Mã thẻ",
            "1 | Mượn sách > Mã thẻ | TC_MUON_01 | Để trống | Điều kiện: Đã đăng nhập / 1. Mở trang / 2. Bấm Lưu / Dữ liệu: T-09 | Báo lỗi",
            "2 | Mượn sách > Mã thẻ | TC_MUON_02 | Hết hạn | Điều kiện: Đã đăng nhập / 1. Mở trang / 2. Bấm Lưu / Dữ liệu: T-09 | Báo lỗi",
            "Trả sách",
            "3 | Trả sách | TC_TRA_01 | Trả muộn | Điều kiện: Đã đăng nhập / 1. Mở trang / 2. Bấm Lưu / Dữ liệu: T-09 | Báo lỗi",
        ]
    );
}

#[test]
fn files_without_tests_are_refused() {
    let error = Casebook::open(&fixture("srs-plain.docx")).err();
    assert!(error.is_some());
    let form = Casebook::open(&fixture("testcase-flat.xlsx")).unwrap();
    let error = form.write(&[], &[], &facts()).unwrap_err();
    assert!(error.to_string().contains("chưa có test case"));
}
