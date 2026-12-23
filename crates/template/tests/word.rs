//! Word templates, from sample to filled document.

mod common;

use std::collections::HashSet;

use common::{
    add_part, build, check, data, drop_unused_fields, edit_part, fixture, hidden_text, labels,
    lines_of, messages, part, part_names,
};
use fuku_template::{
    BlockLabel, ContentLabel, Data, Labels, Level, RemoveLabel, RepeatLabel, check_labels,
    read_outline, render,
};
use regex::Regex;
use serde_json::{Value, json};

const SRS: &str = "srs-use-case.docx";
const PLAIN: &str = "srs-plain.docx";

mod round_trip {
    use super::*;

    fn refills_the_sample(sample: &str, counts: &[(&str, usize)]) {
        let result = check(sample, &labels(sample));
        assert_eq!(messages(&result), "");
        let found: Vec<_> = result
            .counts
            .iter()
            .map(|(name, &count)| (name.as_str(), count))
            .collect();
        assert_eq!(found, counts);
        let dropped = ["(hình)", "(mục lục)", "Chi phí tin nhắn", "[Chèn hình"];
        let keep = |file: &[u8]| -> Vec<String> {
            lines_of(file)
                .into_iter()
                .filter(|line| !dropped.iter().any(|text| line.starts_with(text)))
                .collect()
        };
        assert_eq!(
            keep(&result.success.unwrap().refilled),
            keep(&fixture(sample))
        );
    }

    #[test]
    fn use_cases_in_tables() {
        refills_the_sample(
            SRS,
            &[
                ("ds_tac_nhan", 3),
                ("ds_thuat_ngu", 3),
                ("lich_su", 3),
                ("phan_he", 2),
                ("phan_quyen", 3),
                ("phi_chuc_nang", 6),
                ("use_case", 4),
            ],
        );
    }

    #[test]
    fn typed_headings_and_no_tables() {
        refills_the_sample(PLAIN, &[("yeu_cau", 3)]);
    }

    #[test]
    fn accepts_tracked_changes_and_drops_comments_and_authors() {
        let success = build(SRS);
        assert!(
            lines_of(&success.refilled)
                .iter()
                .any(|line| line.ends_with("làm cơ sở để thiết kế, lập trình và kiểm thử."))
        );
        let hidden = hidden_text(&success.template.file);
        for text in [
            "làm cơ sở để lập trình",
            "Công tác xã hội",
            "Phạm Thu Hà",
            "Reviewer",
            "python-docx",
        ] {
            assert!(!hidden.contains(text), "{text}");
        }
    }

    #[test]
    fn leaves_nothing_of_the_old_project_in_any_part() {
        let old = [
            "an tâm",
            "đặt lịch",
            "at-srs",
            "trần minh anh",
            "lê quốc huy",
            "uc-0",
            "bác sĩ",
            "nfr-0",
            "sông xanh",
            "ngô thị lan",
            "fr0",
            "thủ kho",
            "long an",
            "sắp hết hạn",
        ];
        for sample in [SRS, PLAIN] {
            let hidden = hidden_text(&build(sample).template.file).to_lowercase();
            for text in old {
                assert!(!hidden.contains(text), "{sample}: {text}");
            }
        }
    }

    #[test]
    fn deletes_the_picture_that_became_a_placeholder_but_not_the_logo() {
        let pictures = |file: &[u8]| {
            part_names(file)
                .into_iter()
                .filter(|name| name.starts_with("word/media/"))
                .count()
        };
        assert_eq!(pictures(&fixture(SRS)), 2);
        assert_eq!(pictures(&build(SRS).template.file), 1);
    }
}

mod filling {
    use super::*;

    fn use_case(code: &str, steps: usize) -> Value {
        let steps: Vec<Value> = (1..=steps)
            .map(|step| json!({ "kind": "number", "text": format!("Bước {step}") }))
            .collect();
        json!({
            "ma_uc": code, "ten_uc": format!("Chức năng {code}"), "tac_nhan_uc": "Thủ thư", "mo_ta_uc": "Mô tả", "tien_dieu_kien": "",
            "luong_chinh": steps, "luong_thay_the": [], "quy_tac": [{ "kind": "bullet", "text": "Quy tắc" }],
        })
    }

    fn content() -> Data {
        data(json!({
            "ten_du_an": "Thư viện số",
            "don_vi": "Trường Hoa Sen",
            "ma_tai_lieu": "TV-02",
            "lich_su": [],
            "phan_he": [
                { "ten_phan_he": "Mượn trả", "use_case": [use_case("M1", 5), use_case("M2", 1)] },
                { "ten_phan_he": "Tra cứu", "use_case": [use_case("T1", 2)] },
            ],
            "phi_chuc_nang": [{ "nhom_yeu_cau": "A", "yeu_cau": "x" }, { "nhom_yeu_cau": "", "yeu_cau": "y" }, { "nhom_yeu_cau": "B", "yeu_cau": "z" }],
        }))
    }

    fn fill(change: impl Fn(&mut Data)) -> Vec<u8> {
        let mut data = content();
        change(&mut data);
        render(&build(SRS).template, &data).unwrap()
    }

    #[test]
    fn project_wide_values_reach_cover_header_footer_and_text_box() {
        let lines = lines_of(&fill(|_| {}));
        for text in [
            "THƯ VIỆN SỐ",
            "TRƯỜNG HOA SEN",
            "Thư viện số – Đặc tả yêu cầu phần mềm",
            "Tài liệu nội bộ của Trường Hoa Sen",
        ] {
            assert!(lines.iter().any(|line| line == text), "{text}");
        }
        assert!(lines.iter().any(|line| line.starts_with("TV-02")));
    }

    #[test]
    fn nested_repeats_keep_their_order_and_empty_ones_leave_the_table_header() {
        let lines = lines_of(&fill(|_| {}));
        let headings = Regex::new("^(Mượn trả|Tra cứu|[MT]\\d – )").unwrap();
        let found: Vec<_> = lines
            .iter()
            .filter(|line| headings.is_match(line))
            .collect();
        assert_eq!(
            found,
            [
                "Mượn trả",
                "M1 – Chức năng M1",
                "M2 – Chức năng M2",
                "Tra cứu",
                "T1 – Chức năng T1"
            ]
        );
        let history = lines
            .iter()
            .position(|line| line == "Phiên bản | Ngày | Người sửa | Nội dung thay đổi")
            .unwrap();
        assert_eq!(lines[history + 1], "Mục lục");
    }

    #[test]
    fn numbered_steps_start_again_from_1_in_every_use_case() {
        let file = fill(|_| {});
        let document = part(&file, "word/document.xml");
        let id = Regex::new(r#"<w:numId w:val="(\d+)"/>"#).unwrap();
        let first_steps = document
            .split("<w:p>")
            .filter(|paragraph| paragraph.contains(">Bước 1<"));
        let lists: Vec<String> = first_steps
            .map(|paragraph| id.captures(paragraph).unwrap()[1].to_string())
            .collect();
        assert_eq!(lists.len(), 3);
        assert_eq!(lists.iter().collect::<HashSet<_>>().len(), 3);
        let numbering = part(&file, "word/numbering.xml");
        for list in &lists[1..] {
            let definition = numbering
                .split(&format!(r#"<w:num w:numId="{list}">"#))
                .nth(1)
                .unwrap()
                .split("</w:num>")
                .next()
                .unwrap();
            assert!(
                definition.contains(r#"<w:startOverride w:val="1"/>"#),
                "{definition}"
            );
        }
    }

    #[test]
    fn an_empty_group_cell_is_merged_with_the_one_above() {
        let document = part(&fill(|_| {}), "word/document.xml");
        let table = document
            .split("<w:tbl>")
            .find(|table| table.contains(">Nhóm<"))
            .unwrap();
        let merge = Regex::new(r#"<w:vMerge(?: w:val="(\w+)")?/>"#).unwrap();
        let merges: Vec<_> = table
            .split("<w:tr")
            .skip(2)
            .map(|row| {
                merge.captures(row).map_or("none", |found| {
                    found.get(1).map_or("continue", |value| value.as_str())
                })
            })
            .collect();
        assert_eq!(merges, ["restart", "continue", "restart"]);
    }

    #[test]
    fn special_characters_are_text_and_forbidden_ones_are_dropped() {
        let file = fill(|data| {
            drop(data.insert(
                "nguoi_lap".into(),
                "A & B <w:p> \"C\"\u{7}\u{0}\u{ffff}".into(),
            ))
        });
        assert!(
            lines_of(&file)
                .iter()
                .any(|line| line.starts_with("Người lập | A & B <w:p> \"C\""))
        );
        assert!(!part(&file, "word/document.xml").contains(['\u{0}', '\u{7}', '\u{ffff}']));
    }

    #[test]
    fn a_list_the_sample_does_not_have_is_typed_out() {
        let blocks = json!([{ "kind": "text", "text": "Gồm:" }, { "kind": "bullet", "text": "Mượn" }, { "kind": "number", "text": "Một" }, { "kind": "number", "text": "Hai" }]);
        let lines = lines_of(&fill(|data| {
            drop(data.insert(
                "pham_vi".into(),
                serde_json::from_value(blocks.clone()).unwrap(),
            ))
        }));
        let start = lines.iter().position(|line| line == "Gồm:").unwrap();
        assert_eq!(
            lines[start..start + 4],
            ["Gồm:", "Mượn", "1. Một", "2. Hai"]
        );
    }

    #[test]
    fn missing_values_are_left_empty() {
        let file = render(&build(SRS).template, &Data::new()).unwrap();
        assert!(lines_of(&file).iter().any(|line| line == "Người lập | "));
        assert!(!hidden_text(&file).contains('«'));
    }
}

/// Things that Word and people do, but the generated samples do not have.
mod unusual_files {
    use super::*;

    #[test]
    fn word_templates_and_files_with_macros_become_plain_documents() {
        const PLAIN: &str =
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
        let types = "[Content_Types].xml";
        let template = edit_part(&fixture(SRS), types, |xml| {
            xml.replace(PLAIN, &PLAIN.replace("document.main", "template.main"))
        });
        let with_macros = edit_part(&fixture(SRS), types, |xml| {
            let main = "application/vnd.ms-word.document.macroEnabled.main+xml";
            let binary = r#"<Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/><Default "#;
            xml.replace(PLAIN, main).replacen("<Default ", binary, 1)
        });
        let with_macros = edit_part(&with_macros, "word/_rels/document.xml.rels", |xml| {
            let kind = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";
            let link =
                format!(r#"<Relationship Id="rId99" Type="{kind}" Target="vbaProject.bin"/>"#);
            xml.replace("</Relationships>", &format!("{link}</Relationships>"))
        });
        let with_macros = add_part(&with_macros, "word/vbaProject.bin", "Sub Old()");
        for sample in [template, with_macros] {
            let result = check_labels(&sample, &labels(SRS)).unwrap();
            assert_eq!(messages(&result), "");
            let file = result.success.unwrap().template.file;
            assert!(part(&file, types).contains(PLAIN));
            assert!(!part_names(&file).contains(&"word/vbaProject.bin".to_string()));
        }
    }

    #[test]
    fn removed_tables_and_rows_are_gone() {
        let mut labels = labels(SRS);
        labels.repeats.retain(|repeat| repeat.name != "lich_su");
        labels.blocks.retain(|block| {
            !["b10.", "b7.r5."]
                .iter()
                .any(|start| block.id.starts_with(start))
        });
        drop_unused_fields(&mut labels);
        for (from, to) in [("b9", "b10"), ("b7.r5", "b7.r5")] {
            labels.remove.push(RemoveLabel {
                from: from.into(),
                to: to.into(),
                why: String::new(),
            });
        }
        let result = check(SRS, &labels);
        assert_eq!(messages(&result), "");
        let lines = lines_of(&result.success.unwrap().template.file).join("\n");
        assert!(lines.contains("Người lập"), "{lines}");
        for gone in ["Người duyệt", "Lịch sử thay đổi", "Người sửa"] {
            assert!(!lines.contains(gone), "{gone} in {lines}");
        }
    }

    #[test]
    fn addresses_behind_links_are_pointed_out() {
        let link = |id: &str, target: &str| {
            format!(
                r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{target}" TargetMode="External"/>"#
            )
        };
        let sample = edit_part(&fixture(SRS), "word/_rels/document.xml.rels", |xml| {
            let links = link("rId98", "https://jira.example.com/AT")
                + &link("rId99", "https://example.com/cu");
            xml.replace("</Relationships>", &format!("{links}</Relationships>"))
        });
        // One link on a heading that stays, one on a value that is replaced.
        let sample = edit_part(&sample, "word/document.xml", |xml| {
            let texts = [("Mục đích", "rId98"), ("AT-SRS-01", "rId99")];
            texts.iter().fold(xml, |xml, (text, id)| {
                let end = xml.find(&format!(">{text}</w:t></w:r>")).unwrap();
                let start = xml[..end].rfind("<w:r>").unwrap();
                let end = end + text.len() + "></w:t></w:r>".len();
                format!(
                    r#"{}<w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="{id}">{}</w:hyperlink>{}"#,
                    &xml[..start],
                    &xml[start..end],
                    &xml[end..]
                )
            })
        });
        let result = check_labels(&sample, &labels(SRS)).unwrap();
        assert_eq!(messages(&result), "");
        let warnings = result.issues.iter().map(|issue| issue.message.as_str());
        assert_eq!(
            warnings.collect::<Vec<_>>(),
            [
                "Liên kết tới \"https://jira.example.com/AT\" vẫn nằm trong template và sẽ có trong mọi tài liệu mới."
            ]
        );
    }
}

mod wrong_labels {
    use super::*;

    fn errors(change: impl Fn(&mut Labels)) -> String {
        let mut labels = labels(SRS);
        change(&mut labels);
        messages(&check(SRS, &labels))
    }

    fn block<'l>(labels: &'l mut Labels, id: &str) -> &'l mut BlockLabel {
        labels
            .blocks
            .iter_mut()
            .find(|block| block.id == id)
            .unwrap()
    }

    fn repeat<'l>(labels: &'l mut Labels, name: &str) -> &'l mut RepeatLabel {
        labels
            .repeats
            .iter_mut()
            .find(|repeat| repeat.name == name)
            .unwrap()
    }

    /// Every case: what is wrong, the change that causes it, and texts the errors must contain.
    type Case = (&'static str, fn(&mut Labels), &'static [&'static str]);

    const CASES: &[Case] = &[
        (
            "an id that does not exist",
            |labels| block(labels, "b34").id = "b999".into(),
            &["b999"],
        ),
        (
            "text that differs from the sample",
            |labels| block(labels, "b34").text = "Mã {{ma_uc}}: {{ten_uc}}".into(),
            &[
                "b34: \"Mã {{ma_uc}}: {{ten_uc}}\" không khớp với nội dung gốc \"UC-01 – Đăng nhập\"",
            ],
        ),
        (
            "a field that is not declared",
            |labels| block(labels, "b7.r2.c2").text = "{{khong_co}}".into(),
            &["\"khong_co\" ở b7.r2.c2 chưa được khai báo"],
        ),
        (
            "a field that is never used",
            |labels| labels.blocks.retain(|block| block.id != "b7.r2.c2"),
            &["\"phien_ban\" đã khai báo nhưng không dùng"],
        ),
        (
            "two different values in one field",
            |labels| block(labels, "b7.r5.c2").text = "{{nguoi_lap}}".into(),
            &[
                "\"nguoi_lap\" có hai giá trị khác nhau: \"Trần Minh Anh\"",
                "\"Lê Quốc Huy\"",
            ],
        ),
        (
            "a repeat that covers the table header",
            |labels| repeat(labels, "ds_tac_nhan").region_from = "b27.r1".into(),
            &["b27.r1 \"STT | Tác nhân | Vai trò\" in đậm"],
        ),
        (
            "a repeat that stops one item early",
            |labels| repeat(labels, "phan_he").region_to = "b52".into(),
            &["từ b53 \"UC-04 – Hủy lịch\" có cấu trúc của phần lặp \"use_case\""],
        ),
        (
            "an example that spans two instances",
            |labels| repeat(labels, "use_case").example_to = "b40".into(),
            &["không khớp ở b41", "phần lặp \"use_case\", bản mẫu b34–b40"],
        ),
        (
            "fixed text that other instances do not have",
            |labels| labels.blocks.retain(|block| block.id != "b35.r2.c2"),
            &["không khớp ở b41.r2.c2"],
        ),
        (
            "ends on different levels",
            |labels| repeat(labels, "ds_tac_nhan").region_to = "b28".into(),
            &["không cùng cấp"],
        ),
        (
            "a content area over a table",
            |labels| labels.contents[0].to = "b24".into(),
            &["chứa bảng b24"],
        ),
        (
            "labels on instances other than the example",
            |labels| {
                labels.contents[1] = ContentLabel {
                    field: "quy_tac".into(),
                    from: "b43".into(),
                    to: "b43".into(),
                }
            },
            &["chỉ gán nhãn bên trong bản mẫu"],
        ),
        (
            "the same name for a field and a repeat",
            |labels| repeat(labels, "phan_he").name = "ten_du_an".into(),
            &["vừa là tên trường vừa là tên phần lặp"],
        ),
        (
            "a name with diacritics",
            |labels| repeat(labels, "phan_he").name = "phân hệ".into(),
            &["Tên \"phân hệ\" không hợp lệ"],
        ),
        (
            "all problems at once",
            |labels| {
                block(labels, "b34").text = "Sai {{ma_uc}} – {{ten_uc}}".into();
                block(labels, "b7.r3.c2").id = "b7.r30.c2".into();
            },
            &["b34", "b7.r30.c2"],
        ),
    ];

    #[test]
    fn diagrams_of_the_old_project_are_pointed_out() {
        let mut labels = labels(SRS);
        labels.blocks.retain(|block| block.id != "b30");
        drop_unused_fields(&mut labels);
        let result = check(SRS, &labels);
        assert!(result.success.is_some());
        let warnings: Vec<_> = result.issues.iter().map(|issue| &issue.message).collect();
        // The logo on the cover is not one of them.
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with("Hình b30 trong mục \"Sơ đồ use case\" đang được giữ nguyên"),
            "{warnings:?}"
        );
    }

    #[test]
    fn are_explained() {
        for (what, change, expected) in CASES {
            let errors = errors(change);
            for text in *expected {
                assert!(
                    errors.contains(text),
                    "{what}: expected {text:?} in:\n{errors}"
                );
            }
        }
    }

    #[test]
    fn old_content_in_fixed_text_is_pointed_out() {
        let mut labels = labels(SRS);
        labels.blocks.retain(|block| block.id != "b7.r3.c2");
        labels.fields.retain(|field| field.name != "ngay_ban_hanh");
        let result = check(SRS, &labels);
        assert!(
            result
                .issues
                .iter()
                .any(|issue| issue.level == Level::Warning
                    && issue.id.as_deref() == Some("b7.r3.c2.1")
                    && issue.message.contains("ngày tháng")),
            "{:?}",
            result.issues
        );
        assert!(result.kept.iter().any(|kept| kept.text == "15/03/2026"));
    }
}

#[test]
fn files_that_cannot_be_used_are_explained() {
    let mut other = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    other
        .start_file("a.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    let other = other.finish().unwrap().into_inner();
    let old = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1];
    for (data, expected) in [
        (b"hello".as_slice(), "không phải .docx, .xlsx"),
        (&old, "bảo vệ bằng mật khẩu"),
        (&other, "không phải file Word hay Excel"),
    ] {
        let message = read_outline(data).unwrap_err().to_string();
        assert!(message.contains(expected), "{message}");
    }
}
