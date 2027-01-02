use super::{
    report::{bugs, report},
    *,
};
use crate::{cases::items, pictures::tests::sample};

const BOOK: &str = "# Test case\n\n## Đặt lịch\n\n| Mã | Yêu cầu | Tiêu đề | Điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|---|---|\n| TC_DL_01 | FR-01 | Đặt ca còn trống | Đã đăng nhập | 1. Mở lịch<br>2. Chọn ca<br>3. Bấm Đặt | Ca 9:00 | Lịch được giữ | Cao |\n| TC_DL_02 | FR-02 | Đặt ca đã đầy | | 1. Chọn ca đầy | Ca 10:00 | Báo ca đã đầy | Cao |\n\n## Hủy lịch\n\n| Mã | Yêu cầu | Tiêu đề | Điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|---|---|\n| TC_HL_01 | FR-03 | Hủy trước 24 giờ | | 1. Bấm Hủy | | Lịch bị hủy | Thấp |\n\n## Email\n\n| Mã | Yêu cầu | Tiêu đề | Điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên |\n|---|---|---|---|---|---|---|---|\n| TC_EM_01 | FR-04 | Nhận email | | 1. Đặt lịch | | Có email | Thấp |\n";

fn project() -> (tempfile::TempDir, std::sync::Arc<Project>) {
    let folder = tempfile::tempdir().unwrap();
    let project = Project::open(folder.path(), None).unwrap();
    project
        .documents
        .save("Test case.xlsx", BOOK, &project.files)
        .unwrap();
    project.documents.next_turn();
    (folder, project)
}

fn about(name: &str) -> About {
    About {
        name: name.into(),
        build: "1.2.0".into(),
        place: "Chrome".into(),
        tester: "Lan".into(),
    }
}

fn all() -> Choice {
    Choice::Documents(vec![Pick {
        document: "Test case.xlsx".into(),
        version: 1,
        at: vec![0, 1, 2, 3],
        why: Vec::new(),
    }])
}

fn outcome(mark: Mark, actual: &str) -> Outcome {
    Outcome {
        mark,
        actual: actual.into(),
        step: None,
        severity: None,
        pictures: Vec::new(),
        bug: String::new(),
        time: 0,
    }
}

#[test]
fn a_run_keeps_its_tests_and_what_came_out() {
    let (_folder, project) = project();
    let found = project.testable();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].tests.len(), 4);
    let first = &found[0].tests[0];
    assert_eq!(first.group, ["Đặt lịch"]);
    let actions: Vec<&str> = first.steps.iter().map(|step| &step.action[..]).collect();
    assert_eq!(actions, ["Mở lịch", "Chọn ca", "Bấm Đặt"]);

    assert!(project.start_run(about(" "), &all()).is_err());
    assert!(
        project
            .start_run(about("A"), &Choice::Documents(Vec::new()))
            .is_err()
    );
    let id = project.start_run(about("Đợt  1"), &all()).unwrap();
    let passed = outcome(Mark::Passed, "");
    project.mark_tests(&id, &[0], Some(&passed)).unwrap();
    let mut failed = outcome(Mark::Failed, " Vẫn đặt được \n");
    failed.bug = "BUG-77".into();
    failed.severity = Some(Severity::High);
    let run = project.mark_tests(&id, &[1, 2], Some(&failed)).unwrap().run;
    let bugs = [1, 2].map(|at| run.tests[at].outcome.clone().unwrap());
    assert_eq!([&bugs[0].bug, &bugs[1].bug], ["BUG-01", "BUG-02"]);
    assert_eq!(bugs[0].actual, "Vẫn đặt được");
    assert!(bugs[0].time > 0);
    // The same bug when the words about it change.
    failed.actual = "Đặt được hai lần".into();
    let run = project.mark_tests(&id, &[1], Some(&failed)).unwrap().run;
    assert_eq!(run.tests[1].outcome.as_ref().unwrap().bug, "BUG-01");
    assert!(project.mark_tests(&id, &[9], None).is_err());
    let listed = project.runs().remove(0);
    assert_eq!(listed.about.name, "Đợt 1");
    let counts = listed.counts;
    assert_eq!((counts.all, counts.passed, counts.failed), (4, 1, 2));
    assert_eq!(counts.open(), 1);

    project.change_run(&id, about("Đợt 1"), true).unwrap();
    assert!(project.mark_tests(&id, &[3], Some(&passed)).is_err());
    project.change_run(&id, about("Đợt 1"), false).unwrap();
    project.mark_tests(&id, &[3], Some(&passed)).unwrap();

    // What failed is run once more, and keeps its bug.
    let again = Choice::Again(id, vec![1, 2]);
    let next = project.start_run(about("Đợt 2"), &again).unwrap();
    let run = project.run(&next).unwrap().run;
    assert_eq!(run.repeats.as_deref(), Some("Đợt 1"));
    assert_eq!(run.tests.len(), 2);
    assert!(run.tests[0].outcome.is_none());
    project.mark_tests(&next, &[0], Some(&failed)).unwrap();
    let run = project.mark_tests(&next, &[1], Some(&passed)).unwrap().run;
    assert_eq!(run.tests[0].outcome.as_ref().unwrap().bug, "BUG-01");
    let text = report(&run);
    assert!(text.contains("- 1 lỗi đã hết: BUG-02\n- 1 lỗi vẫn còn: BUG-01\n"));
}

#[test]
fn a_changed_test_is_told_and_taken_over() {
    let (_folder, project) = project();
    let id = project.start_run(about("Đợt 1"), &all()).unwrap();
    let passed = outcome(Mark::Passed, "");
    project.mark_tests(&id, &[0], Some(&passed)).unwrap();
    let text = BOOK
        .replace("Lịch được giữ", "Lịch được giữ 15 phút")
        .replace("Báo ca đã đầy", "Nút Đặt bị khóa");
    project
        .documents
        .save("Test case.xlsx", &text, &project.files)
        .unwrap();
    // What has a result stays as it was tested.
    assert_eq!(project.run(&id).unwrap().stale, [1]);
    let fresh = project.refresh_run(&id).unwrap();
    assert!(fresh.stale.is_empty());
    let expected = |at: usize| &fresh.run.tests[at].wording.steps.last().unwrap().expected;
    assert_eq!(expected(0), "Lịch được giữ");
    assert_eq!(expected(1), "Nút Đặt bị khóa");

    project
        .rename_document("Test case.xlsx", "Kịch bản.xlsx")
        .unwrap();
    let run = project.run(&id).unwrap().run;
    assert!(run.tests.iter().all(|one| one.document == "Kịch bản.xlsx"));
}

#[test]
fn a_deleted_run_comes_back() {
    let (_folder, project) = project();
    let id = project.start_run(about("Đợt 1"), &all()).unwrap();
    let gone = project.delete_run(&id).unwrap();
    assert!(project.runs().is_empty() && project.run(&id).is_err());
    let (kind, back) = project.bring_back(&gone).unwrap();
    assert_eq!(kind, Kind::Run);
    assert_eq!(project.run(&back).unwrap().run.about.name, "Đợt 1");
    for wrong in ["", "../documents", "0123456789abcdeg"] {
        assert!(project.run(wrong).is_err());
    }
}

#[test]
fn reports_hold_the_figures_and_the_bugs() {
    let (folder, project) = project();
    let id = project.start_run(about("Đợt 1"), &all()).unwrap();
    assert!(project.report_run(&id).is_err() && project.report_bugs(&id).is_err());
    let picture = folder.path().join("màn hình [1].png");
    fs::write(&picture, sample(40, 30, image::ImageFormat::Png)).unwrap();
    let kept = project.take_evidence(&picture).unwrap();
    let other = project.take_evidence(&picture).unwrap();
    assert_ne!(kept, other);

    let passed = outcome(Mark::Passed, "");
    project.mark_tests(&id, &[2], Some(&passed)).unwrap();
    let mut failed = outcome(Mark::Failed, "Hiện | *trắng*\n- rồi treo");
    (failed.step, failed.severity) = (Some(1), Some(Severity::Critical));
    failed.pictures = vec![kept.clone()];
    project.mark_tests(&id, &[0], Some(&failed)).unwrap();
    let blocked = outcome(Mark::Blocked, "Chưa có máy chủ email");
    project.mark_tests(&id, &[3], Some(&blocked)).unwrap();

    let name = project.report_run(&id).unwrap();
    assert_eq!(name, "Test report Đợt 1.docx");
    let text = project.documents.load(&name, None).unwrap().text;
    for wanted in [
        "Đã chạy 3/4 test case. Pass 1 (25%), Fail 1, Blocked 1, Skip 0, chưa chạy 1. Có 1 lỗi, trong đó có 1 lỗi mức nghiêm trọng.",
        "Đặt lịch: 0 | 1 | 0 | 1\n",
        "| Đặt lịch | 2 | 0 | 1 | 0 | 0 | 1 | 0% |\n",
        "| **Tổng** | 4 | 1 | 1 | 1 | 0 | 1 | 25% |\n",
        "| BUG-01 | Đặt ca còn trống: Hiện \\| \\*trắng\\* | Nghiêm trọng | TC_DL_01 |\n",
        "| TC_EM_01 | Nhận email | Blocked | Chưa có máy chủ email |\n",
        "| TC_DL_02 | Đặt ca đã đầy | Chưa chạy | – |\n",
    ] {
        assert!(text.contains(wanted), "{wanted}\n{text}");
    }
    let name = project.report_bugs(&id).unwrap();
    let document = project.documents.load(&name, None).unwrap();
    let text = &document.text;
    for wanted in [
        "## BUG-01 – Đặt ca còn trống: Hiện \\| \\*trắng\\*\n",
        "1. Mở lịch",
        "2. Chọn ca",
        "**Kết quả mong đợi**\n\nLịch được giữ\n",
        "Hiện \\| \\*trắng\\*\n\n\\- rồi treo\n",
        &format!("](<{kept}>)"),
    ] {
        assert!(text.contains(wanted), "{wanted}\n{text}");
    }
    assert!(!text.contains("Bấm Đặt"), "nothing comes after the step");
    // Other programs take them as bugs, and nobody takes them for tests.
    let blocks = parse(text, &project.files).blocks;
    let found = items(&blocks);
    assert_eq!(found.len(), 1);
    assert!(found[0].work == cases::Work::Bug && found[0].id == "BUG-01");
    assert_eq!(project.testable().len(), 1);
    assert!(
        project
            .documents
            .export(&name, None, &project.files, false)
            .is_ok()
    );
    assert!(!project.export_run(&id).unwrap().is_empty());
    let told = project.describe_runs("Đợt 1").unwrap();
    assert!(told.contains("TC_DL_01 Đặt ca còn trống: Fail (BUG-01, severity: Nghiêm trọng"));
    assert!(project.describe_runs("").unwrap().contains("4 tests"));
    assert!(project.describe_runs("Đợt 9").is_err());
    assert!(!bugs(&project.run(&id).unwrap().run).contains("BUG-02"));
}
