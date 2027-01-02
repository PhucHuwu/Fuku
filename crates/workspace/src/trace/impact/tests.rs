use super::*;

const SRS: &str = "# SRS\n\n## Chức năng\n\n### UC01 – Đặt lịch\n\nChọn ca còn trống theo BR01.\n\n### UC02 – Hủy lịch\n\nBệnh nhân hủy lịch trước 24 giờ.\n\n### UC03 – Nhắc lịch\n\nGửi email trước 24 giờ, không gửi khi đã hủy theo UC02.\n\n## Quy tắc\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Mỗi ca 20 phút |\n| BR02 | Khóa tài khoản sau 124 giờ |\n\n## Phân quyền\n\nLễ tân làm được UC02.\n\n## Màn hình\n\n```wireframe\nMàn hình: Lịch của tôi\n1 Nhãn: Hủy trước 24 giờ\n```\n\n*Hình 1. Lịch của tôi*\n";
const TESTS: &str = "# Hủy\n\n| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|\n| TC_01 | UC02 | Hủy được | Bấm Hủy | Đã hủy | Cao |\n| TC_02 | UC03 | Có email | Chờ | Có email | Cao |\n| TC_03 | UC01 | Đặt được | Chọn ca | Có mã | Cao |\n";
const SLIDES_TEXT: &str =
    "# Giới thiệu\n\n## Hủy lịch dễ dàng\n\nHủy trước 24 giờ\n\n## Liên hệ\n\nGọi lễ tân\n";

struct Sample {
    _folder: tempfile::TempDir,
    project: std::sync::Arc<Project>,
}

fn sample() -> Sample {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("Biên bản.txt"),
        "Họp lần 1\n\nKhách chốt hủy trước 24 giờ.\n\nUC02 làm trước.\n",
    )
    .unwrap();
    let project = Project::open(folder.path(), None).unwrap();
    for (name, text) in [
        ("SRS.docx", SRS),
        ("Test case.xlsx", TESTS),
        ("Giới thiệu.pptx", SLIDES_TEXT),
    ] {
        project.documents.save(name, text, &project.files).unwrap();
    }
    Sample {
        _folder: folder,
        project,
    }
}

impl Sample {
    fn impact(&self, change: &str, named: &[&str], words: &[&str]) -> Impact {
        let all = |texts: &[&str]| texts.iter().map(|text| (*text).into()).collect::<Vec<_>>();
        self.project.impact(change, &all(named), &all(words))
    }
}

/// What is touched, in short: what it is called, its sort, and why.
fn told(found: &Impact, near: bool) -> Vec<String> {
    let places = found.places.iter().filter(|one| one.near == near);
    places
        .map(|one| {
            let Subject { id, name, .. } = &one.about;
            let why = one.why.iter();
            let why = why.map(|Ground { tie, id, other }| format!("{tie:?} {id} {other}"));
            let why: Vec<String> = why.map(|one| one.trim().into()).collect();
            let name = if id.is_empty() { name } else { id };
            format!("{:?} {name}: {}", one.sort, why.join(", "))
        })
        .collect()
}

#[test]
fn everything_that_names_a_requirement_is_found() {
    let found = sample().impact("", &["UC02"], &[]);
    assert_eq!(
        told(&found, true),
        [
            "Requirement UC02: Itself UC02",
            "Requirement UC03: Names UC02",
            "Chapter Phân quyền: Names UC02",
            "Test TC_01: Names UC02",
            "File Biên bản.txt: Names UC02",
        ]
    );
    // TC_02 tests something that builds on it.
    assert_eq!(told(&found, false), ["Test TC_02: Through UC03 UC02"]);
    let quote = |id: &str| {
        let mut places = found.places.iter();
        let one = places.find(|one| one.about.id == id || one.about.name == id);
        one.unwrap().quote.clone()
    };
    assert_eq!(quote("Phân quyền"), "Lễ tân làm được UC02.");
    assert_eq!(quote("TC_01"), "");
    assert_eq!(quote("UC02"), "");
}

#[test]
fn words_are_found_in_pictures_slides_and_files_too() {
    let found = sample().impact("", &[], &["24 giờ"]);
    assert_eq!(
        told(&found, true),
        [
            "Requirement UC02: Says 24 giờ",
            "Requirement UC03: Says 24 giờ",
            "Screen Hình 1. Lịch của tôi: Says 24 giờ",
            "Slide Hủy lịch dễ dàng: Says 24 giờ",
            "File Biên bản.txt: Says 24 giờ",
        ]
    );
    let screen = &found.places[2];
    assert_eq!(
        (&screen.within[..], &screen.quote[..]),
        ("Màn hình", "1 Nhãn: Hủy trước 24 giờ")
    );
    assert_eq!(found.places[4].about.place, Some(3));
}

#[test]
fn a_change_in_words_leads_to_requirements() {
    let sample = sample();
    let change = "Cho hủy lịch trước 12 giờ thay vì 24 giờ";
    let found = sample.impact(change, &[], &[]);
    assert!(found.places.is_empty());
    assert_eq!(found.suggested[0].id, "UC02");
    assert!(found.suggested.iter().all(|one| one.id != "BR01"));
    // Nothing says "12 giờ" yet.
    assert_eq!(found.phrases, ["24 giờ"]);
    let found = sample.impact(change, &["UC02"], &["24 giờ"]);
    assert!(found.suggested.iter().all(|one| one.id != "UC02"));
    assert!(found.phrases.is_empty());
    // People also write without accents, and name ids.
    assert_eq!(sample.impact("huy lich", &[], &[]).suggested[0].id, "UC02");
    let named = sample.impact("Bỏ BR02 và hủy lịch", &[], &[]).suggested;
    assert_eq!(named[0].id, "BR02");
    assert!(sample.impact("Xin chào", &[], &[]).suggested.is_empty());
}

#[test]
fn what_is_gone_is_left_out_but_the_agent_is_told() {
    let sample = sample();
    assert!(sample.impact("", &["UC09"], &[]).places.is_empty());
    let describe = |named: &str| sample.project.describe_impact("", &[named.into()], &[]);
    assert!(describe("UC09").unwrap_err().contains("UC09"));
    let text = describe("UC02").unwrap();
    assert!(
        text.contains("- TC_01 Hủy được (Test case.xlsx), test: names UC02"),
        "{text}"
    );
    assert!(text.contains("Touched only through something else, mostly unchanged (1):"));
}

#[test]
fn documents_in_latex_are_looked_at_as_well() {
    let sample = sample();
    let text = "\\section{Quy trình}\nHủy theo UC02.\n\n\\begin{states}\nĐã đặt -> Đã hủy: UC02\n\\end{states}\n";
    let Project {
        documents, files, ..
    } = &*sample.project;
    documents.save("Quy trình.pdf", text, files).unwrap();
    let found = told(&sample.impact("", &["UC02"], &[]), true);
    let has = |text: &str| found.iter().any(|one| one.starts_with(text));
    assert!(
        has("Chapter Quy trình: Names UC02") && has("Diagram"),
        "{found:?}"
    );
}

/// The limit is generous, as this runs without optimisation.
#[test]
fn large_projects_do_not_keep_people_waiting() {
    let sample = sample();
    let mut srs = String::from("# SRS\n");
    for at in 0..600 {
        let on = at / 50;
        let _ = write!(
            srs,
            "\n### FR-{at:03} – Chức năng {at}\n\nLàm trong {at} giờ theo FR-{on:03}.\n"
        );
    }
    let mut tests = String::from(
        "# Test\n\n| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi |\n|---|---|---|---|---|\n",
    );
    for at in 0..3000 {
        let about = at % 600;
        let _ = writeln!(
            tests,
            "| TC_{at:04} | FR-{about:03} | Test {at} | Bấm nút | Xong |"
        );
    }
    let Project {
        documents, files, ..
    } = &*sample.project;
    documents.save("SRS.docx", &srs, files).unwrap();
    documents.save("Test case.xlsx", &tests, files).unwrap();
    let began = std::time::Instant::now();
    let found = sample.impact("Chức năng 3 làm trong 8 giờ", &["FR-003"], &["3 giờ"]);
    let took = began.elapsed();
    let tests = |near| {
        let places = found.places.iter().filter(move |one| one.near == near);
        places.filter(|one| one.sort == Sort::Test).count()
    };
    assert_eq!((tests(true), tests(false)), (5, 250));
    assert!(took < std::time::Duration::from_secs(20), "{took:?}");
}
