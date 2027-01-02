use std::sync::Arc;

use fuku_template::{Remark, read_outline, read_remarks};

use super::*;
use crate::{Chosen, Comment, NewFront};

const FIRST: &str = "# Đổi lịch\n\n## Phạm vi\n\nBệnh nhân đổi được lịch trước **24 giờ** [[a.txt:1]].\n\nLễ tân gọi lại cho bệnh nhân.\n\n\
- Đổi trên web\n- Đổi qua điện thoại\n\n```usecase\nKhách -> UC01\nUC01: Đổi lịch\n```\n\n## Quy tắc\n\n| Mã | Quy tắc | Ghi chú |\n|---|---|---|\n| BR01 | Đổi trước 24 giờ | |\n| BR02 | Đổi được 2 lần | Miễn phí |\n| BR03 | Không đổi sang bác sĩ khác | |\n\n\
1. Chọn lịch\n2. Chọn ca mới\n3. Xác nhận\n\nHết.\n";

const SECOND: &str = "# Đổi lịch\n\n## Phạm vi\n\nBệnh nhân đổi được lịch trước **12 giờ** [[a.txt:1]].\n\n\
- Đổi trên web\n- Đổi trên ứng dụng\n- Đổi qua điện thoại\n\n## Quy tắc\n\n| Mã | Quy tắc | Ghi chú |\n|---|---|---|\n| BR01 | Đổi trước 12 giờ | Trừ cấp cứu |\n| BR03 | Không đổi sang bác sĩ khác | |\n| BR04 | Báo trước cho lễ tân | |\n\n\
```usecase\nKhách -> UC01, UC02\nUC01: Đổi lịch\nUC02: Hủy lịch\n```\n\n\
1. Chọn lịch\n2. Chọn ca mới và lý do\n3. Xác nhận\n\nHết.\n\n| Trạng thái |\n|---|\n| Đã đổi |\n";

struct Desk {
    project: Arc<Project>,
    _folder: tempfile::TempDir,
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("a.txt"), "Đổi trước 24 giờ\n").unwrap();
    let project = Project::open(folder.path(), None).unwrap();
    for text in [FIRST, SECOND] {
        project.documents.next_turn();
        project
            .documents
            .save("a.docx", text, &project.files)
            .unwrap();
    }
    project.configure(&project.documents.look(), &[], "Lan Anh");
    Desk {
        project,
        _folder: folder,
    }
}

fn comment(quote: &str, by: Option<&str>, text: &str) -> Comment {
    Comment {
        quote: quote.into(),
        text: text.into(),
        by: by.map(Into::into),
        correction: None,
    }
}

/// The texts of a file, as it is when somebody accepts everything.
fn texts(data: &[u8]) -> Vec<String> {
    let outline = read_outline(data).unwrap();
    let items = outline.parts.iter().filter(|part| part.id == "b");
    let items = items.flat_map(|part| &part.items);
    items
        .map(|item| item.plain())
        .filter(|text| !text.trim().is_empty())
        .collect()
}

/// The main part of a file.
fn xml(data: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
    let mut text = String::new();
    let mut file = zip.by_name(name).unwrap();
    std::io::Read::read_to_string(&mut file, &mut text).unwrap();
    text
}

#[test]
fn changes_are_marked_as_word_does() {
    let desk = desk();
    let export = |version| desk.project.export("a.docx", Some(version), true).unwrap();
    let review = Review {
        since: Some(1),
        comments: true,
    };
    let found = desk
        .project
        .export_review("a.docx", None, true, review)
        .unwrap();
    // Whoever accepts everything has the new version.
    assert_eq!(texts(&found.data), texts(&export(2)));
    let remarks = read_remarks(&found.data).unwrap();
    assert!(remarks.changes.iter().all(|one| one.by == "Lan Anh"));
    let told: Vec<(String, String)> = remarks
        .changes
        .iter()
        .map(|one| (one.before.join(" | "), one.after.join(" | ")))
        .collect();
    let told: Vec<(&str, &str)> = told.iter().map(|(a, b)| (&a[..], &b[..])).collect();
    assert_eq!(
        told,
        [
            (
                "Bệnh nhân đổi được lịch trước 24 giờ [1, dòng 1].",
                "Bệnh nhân đổi được lịch trước 12 giờ [1, dòng 1]."
            ),
            ("Lễ tân gọi lại cho bệnh nhân.", ""),
            ("", "Đổi trên ứng dụng"),
            (
                "BR01 | Đổi trước 24 giờ | ",
                "BR01 | Đổi trước 12 giờ | Trừ cấp cứu"
            ),
            ("BR02 | Đổi được 2 lần | Miễn phí", " |  | "),
            (" |  | ", "BR04 | Báo trước cho lễ tân | "),
            ("Chọn ca mới", "Chọn ca mới và lý do"),
            ("", "Trạng thái"),
            ("", "Đã đổi"),
        ]
    );
    let document = xml(&found.data, "word/document.xml");
    // Only the number is replaced, in its own letters.
    assert!(document.contains(">24</w:delText>"), "{document}");
    assert!(document.contains(">12</w:t>"), "{document}");
    assert!(xml(&found.data, "word/settings.xml").contains("<w:trackRevisions/>"));
    let found = desk
        .project
        .export_review(
            "a.docx",
            Some(2),
            true,
            Review {
                since: Some(2),
                ..review
            },
        )
        .unwrap();
    assert_eq!(found.changes, 0);
    assert!(!xml(&found.data, "word/document.xml").contains("<w:ins"));
}

#[test]
fn comments_go_out_and_answers_come_back() {
    let desk = desk();
    let project = &desk.project;
    let notes = [
        comment("trước 12 giờ", None, "Khách muốn 6 giờ.\nHỏi lại nhé"),
        comment("Báo trước cho lễ tân", Some("AI"), "Báo bằng gì?"),
        comment("", Some("Minh"), "Thiếu mục email"),
        comment("lịch trước", None, "Ý trong ý"),
    ];
    project.documents.save_comments("a.docx", &notes).unwrap();
    let export = |since| {
        let review = Review {
            since,
            comments: true,
        };
        project
            .export_review("a.docx", None, false, review)
            .unwrap()
    };
    for since in [None, Some(1)] {
        let found = export(since);
        assert_eq!(found.loose, 0);
        let remarks = read_remarks(&found.data).unwrap().comments;
        let told: Vec<(&str, &str)> = remarks
            .iter()
            .map(|one| (&one.by[..], &one.text[..]))
            .collect();
        for one in &notes {
            let by = one.by.as_deref().unwrap_or("Lan Anh");
            assert!(told.contains(&(by, &one.text)), "{told:?}");
        }
        assert_eq!(told.len(), 4);
        // Nothing of this is new to the project.
        let back = project.returned("a.docx", &found.data).unwrap();
        assert_eq!(back.version, Some(2));
        assert!(back.comments.is_empty(), "{:?}", back.comments);
    }
}

#[test]
fn only_what_others_answered_is_new() {
    let desk = desk();
    let project = &desk.project;
    let notes = [comment("Đổi trên web", None, "Cả điện thoại?")];
    project.documents.save_comments("a.docx", &notes).unwrap();
    let remark = |by: &str, text: &str| Remark {
        spot: None,
        by: by.into(),
        text: text.into(),
        answers: vec![
            ("Hoa".into(), "Có".into()),
            ("Minh".into(), "Từ tháng 3".into()),
        ],
    };
    let mut remarks = vec![
        remark("Lan Anh", "Cả điện thoại?"),
        remark("Hoa", "Cả điện thoại?"),
    ];
    assert_eq!(
        project.answers("a.docx", &mut remarks),
        [comment(
            "Đổi trên web",
            Some("Hoa"),
            "Trả lời “Cả điện thoại?”: Có\nMinh: Từ tháng 3"
        )]
    );
    assert_eq!(remarks, [remark("Hoa", "Cả điện thoại?")]);
    assert!(remarks[0].told().ends_with("\nHoa: Có\nMinh: Từ tháng 3"));
}

#[test]
fn what_stands_nowhere_is_told_at_the_start() {
    let desk = desk();
    let project = &desk.project;
    let notes = [comment("Một câu đã bỏ từ lâu", None, "Còn cần không?")];
    project.documents.save_comments("a.docx", &notes).unwrap();
    let review = Review {
        since: None,
        comments: true,
    };
    let found = project
        .export_review("a.docx", None, false, review)
        .unwrap();
    assert_eq!(found.loose, 1);
    let remarks = read_remarks(&found.data).unwrap().comments;
    assert_eq!(remarks[0].text, "“Một câu đã bỏ từ lâu”: Còn cần không?");
    let back = project.returned("a.docx", &found.data).unwrap();
    assert!(back.comments.is_empty(), "{:?}", back.comments);
    assert!(
        project
            .export_review("a.xlsx", None, false, review)
            .is_err()
    );
}

#[test]
fn a_cover_stays_as_it_is() {
    let desk = desk();
    let project = &desk.project;
    let front = project.front("a.docx").unwrap();
    let new = NewFront {
        chosen: Chosen {
            design: "plain".into(),
            ..front.chosen
        },
        everywhere: true,
        values: front.values,
        changes: front.changes,
        ..NewFront::default()
    };
    project.save_front("a.docx", &new).unwrap();
    let review = Review {
        since: Some(1),
        comments: false,
    };
    let found = project
        .export_review("a.docx", Some(2), false, review)
        .unwrap();
    assert_eq!(
        texts(&found.data),
        texts(&project.export("a.docx", Some(2), false).unwrap())
    );
}
