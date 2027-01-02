use std::time::{Duration, SystemTime};

use super::*;
use crate::{About, Choice, Pick};

const SRS: &str = "# SRS\n\n## Chức năng\n\n### UC01 – Đặt lịch\n\nChọn ca còn trống theo BR01.\n\n### UC02 – Hủy lịch\n\nHủy trước 24 giờ.\n\n### UC03 – Nhắc lịch\n\nGửi email theo BR01.\n\n## Quy tắc\n\n| Mã | Quy tắc |\n|---|---|\n| BR01 | Mỗi ca 20 phút |\n| BR02 | Giữ dữ liệu 5 năm |\n\n## Ghi chú\n\nChưa có.\n";
const TESTS: &str = "# Test\n\n| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|\n| TC_01 | UC01 | Đặt được | Chọn ca | Có mã | Thấp |\n| TC_02 | UC01 | Ca đã đầy | Chọn ca đầy | Báo lỗi | Cao |\n| TC_03 | UC02 | Hủy được | Bấm Hủy | Đã hủy | Cao |\n| TC_04 | UC02 | Hủy muộn | Bấm Hủy | Báo lỗi | Cao |\n| TC_05 | UC03 | Có email | Chờ | Có email | Cao |\n| TC_06 | UC03, UC01 | Email sau khi đặt | Đặt lịch | Có email | Cao |\n";

struct Sample {
    _folder: tempfile::TempDir,
    project: Arc<Project>,
}

impl Sample {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        let sample = Self {
            _folder: folder,
            project,
        };
        sample.save("SRS.docx", SRS, 60);
        sample.save("Test case.xlsx", TESTS, 50);
        sample
    }

    /// Saves a version as if that had been some minutes ago, or in the future when they are negative.
    fn save(&self, name: &str, text: &str, minutes: i64) {
        let documents = &self.project.documents;
        documents.next_turn();
        documents.save(name, text, &self.project.files).unwrap();
        let version = documents.load(name, None).unwrap().version;
        let path = self.project.files.root().join(".fuku/documents").join(name);
        let file = std::fs::File::options()
            .write(true)
            .open(path.join(format!("{version:04}.md")));
        let by = Duration::from_secs(minutes.unsigned_abs() * 60);
        let now = SystemTime::now();
        let time = if minutes < 0 { now + by } else { now - by };
        file.unwrap().set_modified(time).unwrap();
    }

    fn run(&self, name: &str, at: &[usize], marks: &[(usize, Mark)]) -> Since {
        let pick = Pick {
            document: "Test case.xlsx".into(),
            version: 1,
            at: at.to_vec(),
            why: Vec::new(),
        };
        let about = About {
            name: name.into(),
            ..About::default()
        };
        let id = self
            .project
            .start_run(about, &Choice::Documents(vec![pick]))
            .unwrap();
        for (at, mark) in marks {
            let outcome = Outcome {
                mark: *mark,
                actual: String::new(),
                step: None,
                severity: None,
                pictures: Vec::new(),
                bug: String::new(),
                time: 0,
            };
            self.project
                .mark_tests(&id, &[*at], Some(&outcome))
                .unwrap();
        }
        Since::Run(id)
    }

    fn retest(&self, since: Option<&Since>, named: &[&str]) -> Proposal {
        let named: Vec<String> = named.iter().map(|id| (*id).into()).collect();
        self.project.retest(since, &named).unwrap()
    }
}

const PASSED: [(usize, Mark); 6] = [
    (0, Mark::Passed),
    (1, Mark::Passed),
    (2, Mark::Passed),
    (3, Mark::Passed),
    (4, Mark::Passed),
    (5, Mark::Passed),
];
const ALL: [usize; 6] = [0, 1, 2, 3, 4, 5];

/// The chosen tests with their reasons.
fn chosen(found: &Proposal) -> Vec<(&str, String)> {
    let chosen = found.tests.iter().filter(|one| one.chosen);
    chosen.map(|one| (&one.id[..], why(one))).collect()
}

fn why(one: &Candidate) -> String {
    let why: Vec<String> = one.why.iter().map(Reason::told).collect();
    why.join("; ")
}

#[test]
fn nothing_has_to_be_run_when_nothing_has_changed() {
    let sample = Sample::new();
    let since = sample.run("Đợt 1", &ALL, &PASSED);
    let found = sample.retest(Some(&since), &[]);
    assert_eq!(found.since, "Đợt 1");
    assert!(chosen(&found).is_empty(), "{:?}", chosen(&found));
    assert!(found.touched.is_empty() && found.chapters.is_empty());
    assert_eq!(found.requirements.len(), 5);
    assert_eq!(found.tests[0].last.as_ref().unwrap().run, "Đợt 1");
}

#[test]
fn all_tests_of_a_changed_requirement_are_run_again() {
    let sample = Sample::new();
    let since = sample.run("Đợt 1", &ALL, &PASSED);
    let changed = SRS
        .replace("trước 24 giờ", "trước 12 giờ")
        .replace("Chưa có.", "Có.");
    sample.save("SRS.docx", &changed, -5);
    let found = sample.retest(Some(&since), &[]);
    assert_eq!(
        chosen(&found),
        [
            ("TC_03", "UC02 đã đổi".into()),
            ("TC_04", "UC02 đã đổi".into())
        ]
    );
    // They were written for the old one.
    assert_eq!(found.tests[2].late, ["UC02"]);
    let [touched] = &found.touched[..] else {
        panic!("{:?}", found.touched)
    };
    assert_eq!((touched.fate, touched.tests), (Fate::Changed, 2));
    assert!(touched.now.as_ref().unwrap().text.contains("12 giờ"));
    let chapters: Vec<&str> = found.chapters.iter().map(|one| &one.name[..]).collect();
    assert_eq!(chapters, ["Ghi chú"]);
}

#[test]
fn few_tests_stand_for_what_builds_on_a_change() {
    let sample = Sample::new();
    // Something tests the rule itself.
    let tests = format!("{TESTS}| TC_07 | BR01 | Độ dài ca | Mở lịch | 20 phút | Cao |\n");
    sample.save("Test case.xlsx", &tests, 40);
    let found = sample.retest(None, &["BR01"]);
    assert_eq!(found.since, "");
    // One test names both requirements that follow the rule.
    assert_eq!(
        chosen(&found),
        [
            ("TC_06", "UC01 dựa vào BR01; UC03 dựa vào BR01".into()),
            ("TC_07", "BR01 bị ảnh hưởng".into())
        ]
    );
    assert_eq!(why(&found.tests[1]), "UC01 đã có TC_06");
    assert!(sample.project.retest(None, &["UC77".into()]).is_err());
}

#[test]
fn a_rule_without_a_test_takes_all_tests_around_it() {
    let sample = Sample::new();
    let found = sample.retest(None, &["BR01"]);
    let ids: Vec<&str> = chosen(&found).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["TC_01", "TC_02", "TC_05", "TC_06"]);
    assert_eq!(found.touched[0].tests, 0);
}

#[test]
fn results_and_the_tests_themselves_count_as_well() {
    let sample = Sample::new();
    let mut marks = PASSED;
    marks[1].1 = Mark::Failed;
    marks[2].1 = Mark::Blocked;
    let since = sample.run("Đợt 1", &ALL, &marks[..4]);
    let tests = TESTS.replace("| Bấm Hủy | Báo lỗi |", "| Bấm Hủy lịch | Báo lỗi |")
        + "| TC_08 | UC02 | Hủy hai lần | Bấm hai lần | Hủy một lần | Cao |\n";
    sample.save("Test case.xlsx", &tests, -5);
    let found = sample.retest(Some(&since), &[]);
    assert_eq!(
        chosen(&found),
        [
            ("TC_02", "Fail ở Đợt 1 (BUG-01)".into()),
            ("TC_03", "Blocked ở Đợt 1".into()),
            ("TC_04", "Nội dung test đã đổi".into()),
            ("TC_05", "Chưa chạy ở Đợt 1".into()),
            ("TC_06", "Chưa chạy ở Đợt 1".into()),
            ("TC_08", "Test mới".into()),
        ]
    );
}

#[test]
fn a_test_of_something_that_is_gone_is_not_run() {
    let sample = Sample::new();
    let since = sample.project.make_baseline("Bản 1", "").unwrap();
    let since = Since::Baseline(since.id);
    sample.run("Đợt 1", &ALL, &PASSED);
    let gone = SRS.replace("### UC02 – Hủy lịch\n\nHủy trước 24 giờ.\n\n", "")
        + "\n## Thêm\n\n### UC04 – Đổi lịch\n\nĐổi ca.\n";
    sample.save("SRS.docx", &gone, -5);
    let found = sample.retest(Some(&since), &[]);
    assert!(chosen(&found).is_empty(), "{:?}", chosen(&found));
    assert_eq!(why(&found.tests[2]), "UC02 không còn");
    let touched = found.touched.iter();
    let fates: Vec<_> = touched
        .map(|one| (&one.about.id[..], one.fate, one.testable, one.tests))
        .collect();
    assert_eq!(
        fates,
        [("UC02", Fate::Gone, false, 2), ("UC04", Fate::New, true, 0)]
    );
    let told = sample.project.describe_retest("Bản 1", &[]).unwrap();
    assert!(told.contains("UC04 Đổi lịch (SRS.docx): new, 0 tests, NO TEST covers it"));
    assert!(told.contains("names UC02, which is gone"), "{told}");
    assert!(sample.project.describe_retest("Bản 9", &[]).is_err());
}

#[test]
fn a_new_run_keeps_the_reasons() {
    let sample = Sample::new();
    let why = vec![Reason {
        cause: Cause::Named,
        id: "UC02".into(),
        other: String::new(),
    }];
    let pick = Pick {
        document: "Test case.xlsx".into(),
        version: 1,
        at: vec![3, 2],
        why: vec![why.clone()],
    };
    let about = About {
        name: "Chạy lại".into(),
        ..About::default()
    };
    let choice = Choice::Changes("Đợt 1".into(), vec![pick]);
    let id = sample.project.start_run(about, &choice).unwrap();
    let run = sample.project.run(&id).unwrap().run;
    assert_eq!(run.since.as_deref(), Some("Đợt 1"));
    let kept: Vec<_> = run
        .tests
        .iter()
        .map(|test| (&test.wording.id[..], test.why.len()))
        .collect();
    assert_eq!(kept, [("TC_03", 0), ("TC_04", 1)]);
}

#[test]
fn the_agent_prepares_a_run_with_tests_that_exist() {
    let sample = Sample::new();
    let wanted = |id: &str| Wanted {
        document: "Test case.xlsx".into(),
        id: id.into(),
        reason: "Sửa code  hủy lịch".into(),
    };
    let project = &sample.project;
    let refused = project.prepare_run("Chạy lại", "", &[wanted("TC_03"), wanted("TC_99")]);
    assert!(refused.unwrap_err().contains("TC_99 (Test case.xlsx)"));
    assert!(project.runs().is_empty());
    let tests = [wanted("TC_03"), wanted("Hủy muộn"), wanted("TC_03")];
    project.prepare_run("Chạy lại", "", &tests).unwrap();
    let id = project.runs().remove(0).id;
    let run = project.run(&id).unwrap().run;
    assert_eq!(run.tests.len(), 2);
    assert_eq!(run.tests[1].why[0].told(), "Sửa code hủy lịch");
    assert!(project.prepare_run("Chạy lại", "", &tests).is_err());
    let told = project.describe_runs("Chạy lại").unwrap();
    assert!(!told.contains("Chọn theo thay đổi từ"));
}

/// Large projects must not keep people waiting. The limit is generous, as this runs without optimisation.
#[test]
fn thousands_of_tests_are_compared_quickly() {
    let sample = Sample::new();
    let srs = |changed: usize| {
        let mut text = String::from("# SRS\n\n## Chức năng\n");
        for at in 0..600 {
            let hours = if at < changed { 48 } else { 24 };
            let rule = at % 50;
            let _ = write!(
                text,
                "\n### FR-{at:03} – Chức năng {at}\n\nLàm trong {hours} giờ theo BR-{rule:03}.\n"
            );
        }
        text
    };
    let mut tests = String::from(
        "# Test\n\n| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|\n",
    );
    for at in 0..3000 {
        let about = at % 600;
        let _ = writeln!(
            tests,
            "| TC_{at:04} | FR-{about:03} | Test {at} | Bấm nút | Xong | Cao |"
        );
    }
    sample.save("SRS.docx", &srs(0), 40);
    sample.save("Test case.xlsx", &tests, 30);
    let since = sample.run("Đợt 1", &[0], &[(0, Mark::Passed)]);
    sample.save("SRS.docx", &srs(20), -5);
    let began = std::time::Instant::now();
    let found = sample.retest(Some(&since), &[]);
    let took = began.elapsed();
    assert_eq!(found.tests.len(), 3000);
    assert_eq!(chosen(&found).len(), 100);
    assert!(took < Duration::from_secs(20), "{took:?}");
}
