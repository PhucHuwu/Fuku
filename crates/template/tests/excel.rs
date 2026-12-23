//! Excel templates, from sample to filled document.

mod common;

use std::collections::BTreeMap;

use common::{
    build, check, data, edit_part, fixture, hidden_text, labels, messages, part, part_names,
};
use fuku_template::{
    BlockLabel, Data, Item, Labels, Level, Paragraph, RemoveLabel, RepeatLabel, Template,
    check_labels, read_outline, render,
};
use regex::Regex;
use serde_json::{Value, json};

/// A list of functions, a sheet with test cases for each of them, and a report.
const MODULES: &str = "testcase-modules.xlsx";
/// One sheet with groups of test cases.
const FLAT: &str = "testcase-flat.xlsx";

/// What is in every cell, and in the names and headers of the sheets. Formulas start with "=".
fn cells(file: &[u8]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut add = |paragraph: &Paragraph| {
        let formula = paragraph.formula.as_ref();
        let text = formula.map_or(paragraph.text.clone(), |formula| format!("={formula}"));
        if !text.is_empty() {
            out.insert(paragraph.id.clone(), text);
        }
    };
    for sheet in &read_outline(file).unwrap().parts[0].items {
        let Item::Table(sheet) = sheet else {
            panic!("{sheet:?}")
        };
        for row in &sheet.rows {
            match row {
                Item::Row(row) => {
                    let items = row.cells.iter().flat_map(|cell| &cell.items);
                    items.filter_map(Item::paragraph).for_each(&mut add);
                }
                other => add(other.paragraph().unwrap()),
            }
        }
    }
    out
}

/// The cells of one column or row, or of a whole sheet, with their short names.
fn some(file: &[u8], sheet: usize, pattern: &str) -> Vec<String> {
    let pattern = Regex::new(&format!("^s{sheet}!({pattern})$")).unwrap();
    let mut found: Vec<_> = cells(file)
        .into_iter()
        .filter_map(|(id, text)| {
            let name = pattern.captures(&id)?[1].to_string();
            Some((name.len(), format!("{name} {text}")))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, line)| line).collect()
}

fn sheet_names(file: &[u8]) -> Vec<String> {
    let names = Regex::new(r#"<sheet [^>]*name="([^"]*)""#).unwrap();
    let workbook = part(file, "xl/workbook.xml");
    let names = names.captures_iter(&workbook);
    names.map(|name| name[1].to_string()).collect()
}

/// The XML of a sheet by its place.
fn sheet_xml(file: &[u8], number: usize) -> String {
    let ids = Regex::new(r#"<sheet [^>]*r:id="([^"]*)""#).unwrap();
    let workbook = part(file, "xl/workbook.xml");
    let id = ids.captures_iter(&workbook).nth(number - 1).unwrap()[1].to_string();
    let links = part(file, "xl/_rels/workbook.xml.rels");
    let link = links
        .split('<')
        .find(|link| link.contains(&format!("Id=\"{id}\"")));
    let target = Regex::new(r#"Target="/?(?:xl/)?([^"]*)""#).unwrap();
    let target = target.captures(link.unwrap()).unwrap()[1].to_string();
    part(file, &format!("xl/{target}"))
}

/// Values of an attribute in the XML of a sheet.
fn attributes(xml: &str, element: &str, name: &str) -> Vec<String> {
    let pattern = Regex::new(&format!(r#"<{element} (?:[^>]* )?{name}="([^"]*)""#)).unwrap();
    let found = pattern.captures_iter(xml);
    found.map(|found| found[1].to_string()).collect()
}

fn block<'l>(labels: &'l mut Labels, id: &str) -> &'l mut BlockLabel {
    let mut blocks = labels.blocks.iter_mut();
    blocks.find(|block| block.id == id).unwrap()
}

fn repeat(name: &str, [from, to, example_from, example_to]: [&str; 4]) -> RepeatLabel {
    RepeatLabel {
        name: name.into(),
        label: name.into(),
        region_from: from.into(),
        region_to: to.into(),
        example_from: example_from.into(),
        example_to: example_to.into(),
    }
}

fn remove(from: &str, to: &str) -> RemoveLabel {
    RemoveLabel {
        from: from.into(),
        to: to.into(),
        why: String::new(),
    }
}

mod round_trip {
    use super::*;

    fn refills_the_sample(sample: &str, counts: &[(&str, usize)]) {
        let result = check(sample, &labels(sample));
        let problems: Vec<_> = result.issues.iter().map(|issue| &issue.message).collect();
        assert_eq!(problems, Vec::<&String>::new());
        let found: Vec<_> = result
            .counts
            .iter()
            .map(|(name, &count)| (name.as_str(), count))
            .collect();
        assert_eq!(found, counts);
        // Ranges with room for more rows end somewhere else, because every sheet starts as a copy of the example.
        let room = Regex::new(r"\b(\$?[A-Z]\$?)(19\d|200)\b").unwrap();
        let cells = |file: &[u8]| -> BTreeMap<String, String> {
            let cells = cells(file).into_iter();
            cells
                .map(|(id, text)| (id, room.replace_all(&text, "${1}END").into_owned()))
                .collect()
        };
        assert_eq!(
            cells(&result.success.unwrap().refilled),
            cells(&fixture(sample))
        );
    }

    #[test]
    fn one_sheet_per_function() {
        refills_the_sample(
            MODULES,
            &[("chuc_nang", 3), ("lich_su", 3), ("test_case", 9)],
        );
    }

    #[test]
    fn groups_on_one_sheet() {
        refills_the_sample(FLAT, &[("nhom", 3), ("test_case", 8)]);
    }

    #[test]
    fn a_list_in_several_places_is_extracted_once() {
        let content = build(MODULES).data;
        let functions = content["chuc_nang"].entries();
        let names: Vec<_> = functions
            .iter()
            .map(|entry| &entry["ten_chuc_nang"])
            .collect();
        assert_eq!(
            names,
            [
                &"Đăng nhập".into(),
                &"Đặt lịch khám".into(),
                &"Nhắc lịch".into()
            ]
        );
        // From the list, from the sheet and from the report.
        assert_eq!(
            functions[1]["mo_ta_chuc_nang"],
            "Chọn bác sĩ, chọn giờ và đặt lịch".into()
        );
        assert_eq!(functions[1]["yeu_cau"], "UC-03".into());
        assert_eq!(functions[1]["stt"], "2".into());
    }

    #[test]
    fn leaves_nothing_of_the_old_project_in_any_part() {
        let old = [
            "an tâm",
            "at-tc",
            "trần minh anh",
            "quốc huy",
            "ngô thị lan",
            "uc-0",
            "otp",
            "zalo",
            "bug-17",
            "bác sĩ",
            "sông xanh",
            "quản lý kho",
            "hoài nam",
            "kho-",
            "phiếu",
            "893456",
            "nhà cung cấp",
            "xlsxwriter",
            "openpyxl",
            "người ghi chú",
            "c:\\",
            "/home/",
        ];
        for sample in [MODULES, FLAT] {
            let all = hidden_text(&build(sample).template.file).to_lowercase();
            for text in old {
                assert!(!all.contains(text), "{sample}: {text}");
            }
        }
    }

    #[test]
    fn the_template_can_be_read_by_people() {
        let file = build(FLAT).template.file;
        assert_eq!(
            some(&file, 1, "[A-L](?:9|10)|A1[1-9]"),
            [
                "A9 «#nhom»«ten_nhom»",
                "A10 =MAX(A$9:A9)+1",
                "A12 Người lập: «nguoi_lap»",
                "B10 «#test_case»«man_hinh»",
                "C10 «ma_tc»",
                "D10 «mo_ta»",
                "E10 «cac_buoc»",
                "F10 «mong_doi»",
                "G10 «ket_qua_1»",
                "H10 «ngay_1:so»",
                "I10 «nguoi_chay»",
                "J10 «ket_qua_2:so»",
                "K10 «ngay_2:so»",
                "L10 «uu_tien:so»«/test_case»«/nhom»",
            ]
        );
        assert_eq!(some(&file, 1, "D1"), ["D1 TEST CASE «ten_du_an:hoa»"]);
        assert_eq!(some(&file, 1, "footer1"), ["footer1 «khach_hang»"]);
    }
}

mod filling {
    use super::*;

    fn test_cases(count: usize) -> Vec<Value> {
        let case = |number| {
            json!({
                "ten_test_case": format!("Trường hợp {number}"), "dieu_kien_truoc": "", "cac_buoc": "1. Mở\n2. Lưu", "du_lieu": "007",
                "ket_qua_mong_doi": "Đã lưu", "ket_qua": "Đạt", "ngay_chay": "02/09/2026", "nguoi_chay": "Hà", "ghi_chu": "",
            })
        };
        (1..=count).map(case).collect()
    }

    fn function(name: &str, count: usize) -> Value {
        json!({
            "ten_chuc_nang": name, "mo_ta_chuc_nang": "Mô tả", "dieu_kien_chung": "", "yeu_cau": "UC-9", "nguoi_kiem_thu": "Hà", "stt": "1",
            "test_case": test_cases(count),
        })
    }

    fn modules(functions: &[Value]) -> Vec<u8> {
        let data = data(json!({
            "ten_du_an": "Thư viện & \"Kho sách\"", "ma_tai_lieu": "TV", "phien_ban": "0.1", "nguoi_viet": "Hà", "ngay_phat_hanh": "01/09/2026",
            "lich_su": [], "chuc_nang": functions,
        }));
        render(&build(MODULES).template, &data).unwrap()
    }

    fn groups(groups: &[&[&str]]) -> Data {
        let case = |screen: &&str| {
            json!({
                "man_hinh": screen, "ma_tc": "A", "mo_ta": "B", "cac_buoc": "C", "mong_doi": "D", "ket_qua_1": "Pass", "ngay_1": "",
                "nguoi_chay": "", "ket_qua_2": "", "ngay_2": "", "uu_tien": "2",
            })
        };
        let group = |cases: &&[&str]| {
            let cases: Vec<Value> = cases.iter().map(case).collect();
            json!({ "ten_nhom": "Nhóm", "test_case": cases })
        };
        data(json!({
            "ten_du_an": "Thư viện", "khach_hang": "Trường Hoa Sen", "phien_ban": "3", "ngay_viet": "1/1/2027", "nguoi_lap": "Hà",
            "nhom": groups.iter().map(group).collect::<Vec<_>>(),
        }))
    }

    #[test]
    fn sheets_and_their_rows_follow_the_content() {
        let file = modules(&[
            function("Mượn", 1),
            function("Trả", 5),
            function("Tìm", 2),
            function("Phạt", 0),
        ]);
        assert_eq!(
            sheet_names(&file),
            [
                "Trang bìa",
                "Danh sách",
                "Mượn",
                "Trả",
                "Tìm",
                "Phạt",
                "Báo cáo"
            ]
        );
        // Summaries of one sheet.
        assert_eq!(
            some(&file, 4, "[AE]6|A9|A13|A14"),
            [
                "A6 =COUNTIF($G$9:$G$201,A5)",
                "A9 =IF(B9=\"\",\"\",$B$2&\"-\"&TEXT(ROW()-8,\"00\"))",
                "E6 =COUNTA(B9:B201)",
                "A13 =IF(B13=\"\",\"\",$B$2&\"-\"&TEXT(ROW()-8,\"00\"))",
            ]
        );
        // The report has a line for each sheet.
        assert_eq!(
            some(&file, 7, "[BC](?:[5-9]|1[0-2])"),
            [
                "B5 ='Mượn'!B1",
                "B6 ='Trả'!B1",
                "B7 ='Tìm'!B1",
                "B8 ='Phạt'!B1",
                "C5 ='Mượn'!A6",
                "C6 ='Trả'!A6",
                "C7 ='Tìm'!A6",
                "C8 ='Phạt'!A6",
                "C9 =SUM(C5:C8)",
                "B11 Tỷ lệ đã chạy",
                "B12 Tỷ lệ đạt",
                "C11 =IF(G9=0,0,(C9+D9)/G9)",
                "C12 =IF(G9=0,0,C9/G9)",
            ]
        );
        let chart = part_names(&file)
            .into_iter()
            .find(|name| name.starts_with("xl/charts/chart"));
        let chart = part(&file, &chart.unwrap());
        assert!(chart.contains("$C$5:$C$8</c:f>"), "{chart}");
        assert!(
            chart.contains("Kết quả kiểm thử Thư viện &amp; \"Kho sách\""),
            "{chart}"
        );
        // Links in the list lead to the sheets.
        assert_eq!(
            attributes(&sheet_xml(&file, 2), "hyperlink", "location"),
            ["'Mượn'!A1", "'Trả'!A1", "'Tìm'!A1", "'Phạt'!A1"]
        );
        // An empty list keeps one blank row, so that people can go on by hand.
        assert_eq!(some(&file, 6, "[B-J]9"), Vec::<String>::new());
        assert!(!hidden_text(&file).contains('«'));
    }

    #[test]
    fn settings_of_areas_grow_with_the_rows() {
        let file = modules(&[function("Mượn", 1), function("Trả", 5)]);
        let sheet = sheet_xml(&file, 4);
        assert_eq!(attributes(&sheet, "autoFilter", "ref"), ["A8:J13"]);
        assert_eq!(attributes(&sheet, "dataValidation", "sqref"), ["G9:G201"]);
        assert_eq!(
            attributes(&sheet, "conditionalFormatting", "sqref"),
            ["A9:J201", "G9:G201"]
        );
        let template = build(FLAT).template;
        let file = render(&template, &groups(&[&["x"; 6], &["y"]])).unwrap();
        let sheet = sheet_xml(&file, 1);
        assert_eq!(attributes(&sheet, "autoFilter", "ref"), ["A8:L17"]);
        let names = part(&file, "xl/workbook.xml");
        assert!(names.contains("'Test case'!$A$1:$L$17<"), "{names}");
    }

    #[test]
    fn running_numbers_go_through_all_groups() {
        let template = build(FLAT).template;
        let file = render(&template, &groups(&[&["x", "x"], &["y"], &["z", "z"]])).unwrap();
        assert_eq!(
            some(&file, 1, "A(?:9|1.)|C5"),
            [
                "A9 Nhóm",
                "C5 =COUNTA(C9:C16)",
                "A10 =MAX(A$9:A9)+1",
                "A11 =MAX(A$9:A10)+1",
                "A12 Nhóm",
                "A13 =MAX(A$9:A12)+1",
                "A14 Nhóm",
                "A15 =MAX(A$9:A14)+1",
                "A16 =MAX(A$9:A15)+1",
                "A18 Người lập: Hà",
            ]
        );
    }

    #[test]
    fn running_numbers_start_again_if_they_do_in_the_sample() {
        let sample = edit_part(&fixture(FLAT), "xl/worksheets/sheet1.xml", |xml| {
            let group = Regex::new(r"MAX\(A\$9:A1([4578])\)").unwrap();
            let start = |row: &str| if row < "7" { "14" } else { "17" };
            group
                .replace_all(&xml, |found: &regex::Captures| {
                    format!("MAX(A${}:A1{})", start(&found[1]), &found[1])
                })
                .into_owned()
        });
        let result = check_labels(&sample, &labels(FLAT)).unwrap();
        assert!(result.issues.is_empty(), "{:?}", result.issues);
        let template = result.success.unwrap().template;
        let file = render(&template, &groups(&[&["x", "x"], &["y", "y"]])).unwrap();
        assert_eq!(
            some(&file, 1, "A1[0-4]"),
            [
                "A10 =MAX(A$9:A9)+1",
                "A11 =MAX(A$9:A10)+1",
                "A12 Nhóm",
                "A13 =MAX(A$12:A12)+1",
                "A14 =MAX(A$12:A13)+1",
            ]
        );
    }

    #[test]
    fn neighbours_with_the_same_value_are_merged_like_in_the_sample() {
        let template = build(FLAT).template;
        let content = groups(&[&["Phiếu", "Phiếu", "", "Quét", "Tìm"], &["Tìm", "Tìm"]]);
        let file = render(&template, &content).unwrap();
        let merges = attributes(&sheet_xml(&file, 1), "mergeCell", "ref");
        let merges: Vec<_> = merges
            .into_iter()
            .filter(|area| area.starts_with("B1"))
            .collect();
        assert_eq!(merges, ["B10:B12", "B16:B17"]);
    }

    #[test]
    fn values_become_numbers_and_dates_only_where_the_sample_has_them() {
        let mut cases = test_cases(3);
        cases[1]["ngay_chay"] = "tuần sau".into();
        cases[2]["ngay_chay"] = "31/02/2026".into();
        let mut function = function("Mượn", 0);
        function["test_case"] = cases.into();
        let sheet = sheet_xml(&modules(&[function]), 3);
        let cell = |place: &str| {
            let cell = Regex::new(&format!(r#"<c r="{place}"[^>]*?(?:/>|>.*?</c>)"#)).unwrap();
            let look = Regex::new(r#" s="\d+""#).unwrap();
            look.replace(cell.find(&sheet).unwrap().as_str(), "")
                .into_owned()
        };
        // 02/09/2026 as a number of days.
        assert_eq!(cell("H9"), r#"<c r="H9"><v>46267</v></c>"#);
        assert!(cell("H10").contains(">tuần sau<"));
        assert!(cell("H11").contains(">31/02/2026<"));
        // Codes with zeros in front are no numbers.
        assert!(cell("E9").contains(">007<"));
    }

    #[test]
    fn names_of_sheets_are_made_valid() {
        let names = [
            "Thêm/sửa: [nháp]",
            "Quản lý danh sách bạn đọc quá hạn trả",
            "tìm",
            "TÌM",
            "'",
            "History",
        ];
        let functions: Vec<Value> = names.iter().map(|name| function(name, 1)).collect();
        let file = modules(&functions);
        assert_eq!(
            sheet_names(&file)[2..8],
            [
                "Thêm sửa nháp",
                "Quản lý danh sách bạn đọc quá",
                "tìm",
                "TÌM (2)",
                "Trang",
                "History (2)"
            ]
        );
        assert_eq!(
            some(&file, 9, "B[58]"),
            ["B5 ='Thêm sửa nháp'!B1", "B8 ='TÌM (2)'!B1"]
        );
        assert_eq!(some(&file, 3, "B1"), ["B1 Thêm/sửa: [nháp]"]);
    }

    #[test]
    fn rows_are_as_high_as_their_content() {
        let mut long = function("Mượn", 2);
        long["yeu_cau"] = "Yêu cầu dài ".repeat(40).into();
        let sample = edit_part(&fixture(MODULES), "xl/worksheets/sheet3.xml", |xml| {
            let wide = Regex::new(r#"<row r="(2|9)"([^>]*)>"#).unwrap();
            wide.replace_all(&xml, r#"<row r="$1" ht="30" customHeight="1">"#)
                .into_owned()
        });
        let template = check_labels(&sample, &labels(MODULES))
            .unwrap()
            .success
            .unwrap()
            .template;
        let content = data(json!({ "chuc_nang": [long] }));
        let sheet = sheet_xml(&render(&template, &content).unwrap(), 3);
        let height = |row: usize| {
            let rows = Regex::new(&format!(r#"<row r="{row}"([^>]*)>"#)).unwrap();
            let height = Regex::new(r#" ht="([\d.]+)""#).unwrap();
            let row = rows.captures(&sheet).unwrap()[1].to_string();
            height
                .captures(&row)
                .map(|height| height[1].parse::<f64>().unwrap())
        };
        // Excel finds the height of rows without merged cells by itself.
        assert_eq!((height(9), height(10)), (None, None));
        assert!(
            height(2).is_some_and(|height| height > 60.0),
            "{:?}",
            height(2)
        );
    }

    #[test]
    fn special_characters_are_text() {
        let text = "=1+1 & <b> \"x\"\u{7}\u{ffff} _x0041_";
        let mut content = groups(&[&[text]]);
        content.insert("khach_hang".into(), text.into());
        let file = render(&build(FLAT).template, &content).unwrap();
        let shown = "=1+1 & <b> \"x\" _x0041_";
        assert_eq!(some(&file, 1, "B10"), [format!("B10 {shown}")]);
        assert_eq!(some(&file, 1, "A4"), [format!("A4 Khách hàng: {shown}")]);
        assert_eq!(some(&file, 1, "footer1"), [format!("footer1 {shown}")]);
    }

    #[test]
    fn text_that_does_not_fit_into_a_cell_is_reported() {
        let content = groups(&[&[&"dài ".repeat(9000)]]);
        let error = render(&build(FLAT).template, &content)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("quá dài") && error.contains("32.767"),
            "{error}"
        );
    }

    #[test]
    fn missing_values_are_left_empty() {
        for sample in [MODULES, FLAT] {
            let file = render(&build(sample).template, &Data::new()).unwrap();
            assert!(!hidden_text(&file).contains('«'), "{sample}");
        }
    }

    #[test]
    fn tags_moved_by_people_are_checked() {
        let Template { file, manifest } = build(FLAT).template;
        let broken = edit_part(&file, "xl/worksheets/sheet1.xml", |xml| {
            xml.replace("«/nhom»", "")
        });
        let template = Template {
            file: broken,
            manifest,
        };
        let error = render(&template, &Data::new()).unwrap_err().to_string();
        assert!(
            error.contains("«#nhom» và «/nhom» phải đi thành cặp"),
            "{error}"
        );
    }
}

mod wrong_labels {
    use super::*;

    /// Every case: what is wrong, the change that causes it, and texts the errors must contain.
    type Case = (&'static str, fn(&mut Labels), &'static [&'static str]);

    const FLAT_CASES: &[Case] = &[
        (
            "a cell under a merged cell",
            |labels| block(labels, "s1!A21").id = "s1!B9".into(),
            &["s1!B9 nằm trong ô gộp s1!A9. Hãy gán nhãn cho s1!A9."],
        ),
        (
            "text and field on a formula",
            |labels| {
                *block(labels, "s1!A21") = BlockLabel {
                    id: "s1!C5".into(),
                    text: "Tổng {{nguoi_lap}}".into(),
                };
            },
            &["s1!C5 là công thức nên không chèn trường vào giữa được"],
        ),
        (
            "a repeat over the headings of the table",
            |labels| labels.repeats[0].region_from = "s1!8".into(),
            &["không khớp ở s1!G8"],
        ),
        (
            "a group row in the list of cases",
            |labels| {
                labels.repeats[1].region_to = "s1!16".into();
                labels.repeats[0] = repeat("nhom", ["s1!9", "s1!19", "s1!9", "s1!16"]);
            },
            &["s1!14"],
        ),
        (
            "a repeat over names of sheets",
            |labels| {
                labels.repeats[1] =
                    repeat("test_case", ["s1!tab", "s1!footer1", "s1!tab", "s1!tab"])
            },
            &["Vùng lặp \"test_case\" phải gồm các dòng, ví dụ s1!5–s1!9, hoặc các trang tính"],
        ),
        (
            "removing the name of a sheet",
            |labels| labels.remove.push(remove("s1!tab", "s1!tab")),
            &["Không bỏ riêng tên trang tính được", "bằng mã s1."],
        ),
        (
            "removing everything",
            |labels| {
                labels.repeats.clear();
                labels.blocks.clear();
                labels.fields.clear();
                labels.remove.push(remove("s1", "s2"));
            },
            &["Không thể bỏ mọi trang tính"],
        ),
        (
            "removing rows that formulas need",
            |labels| labels.remove.push(remove("s1!9", "s1!19")),
            &["s1!9"],
        ),
    ];

    const MODULE_CASES: &[Case] = &[
        (
            "sheets that are not alike",
            |labels| labels.repeats[2].region_to = "s6".into(),
            &["s6"],
        ),
        (
            "a list that is shorter elsewhere",
            |labels| labels.repeats[1].region_to = "s2!5".into(),
            &["\"chuc_nang\" có 3 lần ở s3–s5 nhưng 2 lần ở s2!4–s2!5"],
        ),
        (
            "one name on different levels",
            |labels| labels.repeats[3].name = "lich_su".into(),
            &["\"lich_su\"", "không cùng cấp"],
        ),
        (
            "different values in different places",
            |labels| block(labels, "s2!D4").text = "{{ten_chuc_nang}}".into(),
            &["\"ten_chuc_nang\" có hai giá trị khác nhau"],
        ),
        (
            "removing a sheet that a formula needs",
            |labels| {
                labels
                    .repeats
                    .retain(|repeat| repeat.name != "chuc_nang" || repeat.region_from == "s2!4");
                labels.repeats.retain(|repeat| repeat.name != "test_case");
                labels
                    .blocks
                    .retain(|block| !block.id.starts_with("s3") && !block.id.starts_with("s6"));
                let used: Vec<String> = labels
                    .blocks
                    .iter()
                    .map(|block| block.text.clone())
                    .collect();
                labels.fields.retain(|field| {
                    let tag = format!("{{{{{}}}}}", field.name);
                    field.everywhere.is_some() || used.iter().any(|text| text.contains(&tag))
                });
                labels.remove.push(remove("s3", "s5"));
            },
            &["Công thức ở s6!B5", "đã bị bỏ đi"],
        ),
    ];

    #[test]
    fn are_explained() {
        let mut unclear = Vec::new();
        for (sample, cases) in [(FLAT, FLAT_CASES), (MODULES, MODULE_CASES)] {
            for (what, change, expected) in cases {
                let mut labels = labels(sample);
                change(&mut labels);
                let errors = messages(&check(sample, &labels));
                if expected.iter().any(|text| !errors.contains(text)) {
                    unclear.push(format!("{what}: expected {expected:?} in:\n{errors}"));
                }
            }
        }
        assert!(unclear.is_empty(), "{}", unclear.join("\n\n"));
    }

    #[test]
    fn doubts_are_explained() {
        type Doubt = (&'static str, fn(&mut Labels), &'static str);
        let doubts: [Doubt; 4] = [
            (
                FLAT,
                |labels| labels.repeats[0].region_to = "s1!18".into(),
                "Dòng s1!19 \"(công thức) | Xuất Excel",
            ),
            (
                MODULES,
                |labels| {
                    labels.repeats[0] = repeat("lich_su", ["s1!14", "s1!15", "s1!14", "s1!14"]);
                    for block in &mut labels.blocks {
                        block.id = block.id.replace("13", "14");
                    }
                },
                "Dòng s1!13",
            ),
            (
                MODULES,
                |labels| labels.repeats[0].name = "chuc_nang".into(),
                "Phần lặp \"chuc_nang\" ở s1!13–s1!15 dùng chung tên với s2!4–s2!6 nhưng không có trường",
            ),
            (
                MODULES,
                |labels| {
                    labels.blocks.retain(|block| block.id != "s1!C9");
                    labels.fields.retain(|field| field.name != "ngay_phat_hanh");
                },
                "s1!C9 có ngày tháng nhưng đang được giữ nguyên",
            ),
        ];
        for (sample, change, expected) in doubts {
            let mut labels = labels(sample);
            change(&mut labels);
            let result = check(sample, &labels);
            let warnings: Vec<_> = result
                .issues
                .iter()
                .filter(|issue| issue.level == Level::Warning)
                .map(|issue| issue.message.as_str())
                .collect();
            let found = warnings.iter().any(|warning| warning.starts_with(expected));
            assert!(
                found,
                "expected {expected:?} in {warnings:#?}\n{}",
                messages(&result)
            );
        }
    }
}
