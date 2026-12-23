//! Writes a document with the real engines and a scripted model. Download the engines first with
//! `node engines/install.mjs`, then run `cargo test -p fuku-documents -- --ignored`.

#[allow(dead_code)]
#[path = "../../engine/tests/fake_model/mod.rs"]
mod fake_model;

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use fake_model::{FakeModel, Step};
use fuku_documents::{AuthorError, Event, Job, Project, Store, read_source, run, srs};
use fuku_engine::{Engine, EngineError, Options, Protocol, find_engine};
use serde_json::{Value, json};

struct Desk {
    folder: tempfile::TempDir,
    store: Arc<Store>,
    project: String,
}

impl Desk {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::new(folder.path().join("projects")));
        let notes = "Bệnh nhân đặt lịch qua web.\n\nMỗi ca 20 phút.";
        let project = Project {
            name: "Đặt lịch".into(),
            sources: vec![read_source("TL1", "Biên bản.txt", notes.as_bytes()).unwrap()],
            ..Project::default()
        };
        let project = store.create(project).unwrap().id;
        Self {
            folder,
            store,
            project,
        }
    }

    async fn run(
        &self,
        engine: Engine,
        protocol: Protocol,
        model: &FakeModel,
        job: Job,
    ) -> (Result<(), AuthorError>, Vec<Event>) {
        let downloads = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engines"));
        let options = Options {
            engine,
            program: find_engine(engine, downloads).expect("run `node engines/install.mjs` first"),
            work_dir: self.folder.path().join("work"),
            state_dir: self.folder.path().join("state"),
            provider: Some(model.provider(protocol)),
        };
        let seen = Arc::<Mutex<Vec<Event>>>::default();
        let log = Arc::clone(&seen);
        let report = move |event| log.lock().unwrap().push(event);
        let outcome = run(
            options,
            Arc::clone(&self.store),
            &self.project,
            srs(),
            job,
            report,
        )
        .await;
        let seen = seen.lock().unwrap().clone();
        (outcome, seen)
    }

    fn load(&self) -> Project {
        self.store.load(&self.project).unwrap()
    }
}

fn outline(source: &str) -> Step {
    let item = json!({ "id": "", "title": "Đặt lịch", "summary": "Bệnh nhân đặt lịch.", "sources": [source] });
    Step::Call(
        "save_outline",
        json!({ "groups": [{ "title": "Lịch khám", "items": [item] }] }),
    )
}

fn section(id: &str, content: Value, sources: &[&str]) -> Step {
    Step::Call(
        "save_section",
        json!({ "section": id, "content": content, "sources": sources, "assumptions": [] }),
    )
}

fn introduction() -> Step {
    let content = json!({ "muc_dich": "Mô tả.", "pham_vi": "Gồm:\n- Đặt lịch", "ds_thuat_ngu": [{ "thuat_ngu": "Ca", "giai_thich": "20 phút" }] });
    section("gioi-thieu", content, &["TL1.1"])
}

fn overview() -> Step {
    let content = json!({ "boi_canh": "Sổ giấy.", "rang_buoc": "- Web", "ds_vai_tro": [{ "vai_tro": "Bệnh nhân", "mo_ta_vai_tro": "Đặt lịch" }] });
    section("tong-quan", content, &["TL1.1"])
}

fn use_case(source: &str) -> Step {
    let content = json!({
        "tac_nhan": "Bệnh nhân", "mo_ta": "Đặt lịch.", "tien_dieu_kien": "Đã đăng nhập.", "ket_qua": "Có lịch.",
        "luong_chinh": "1. Chọn giờ.", "luong_thay_the": "Không có.", "quy_tac": "1. Mỗi ca 20 phút."
    });
    section("UC01", content, &[source])
}

fn quality() -> Step {
    let content = json!({ "ds_nfr": [{ "ma_nfr": "", "nhom_nfr": "Hiệu năng", "yeu_cau_nfr": "Mở trong 2 giây.", "nguon_nfr": "" }] });
    section("phi-chuc-nang", content, &[])
}

async fn writes_a_document(engine: Engine, protocol: Protocol) {
    let desk = Desk::new();
    let model = FakeModel::start(vec![
        Step::Call("read_source", json!({ "source": "TL1", "page": 1 })),
        Step::Call("save_questions", json!({ "questions": [] })),
        Step::Say("Không có gì cần hỏi."),
        // Nothing to ask, so the outline follows. The first one refers to a passage that does not exist.
        outline("TL1.9"),
        outline("TL1.1"),
        Step::Say("Xong."),
    ])
    .await;
    let (outcome, seen) = desk.run(engine, protocol, &model, Job::Questions).await;
    outcome.unwrap();
    let reading = Event::Reading {
        name: "Biên bản.txt".into(),
        page: 1,
        pages: 1,
    };
    assert_eq!(
        seen,
        [
            reading,
            Event::Asked { count: 0 },
            Event::Outlined { count: 1 }
        ]
    );
    let calls = model.new_calls();
    let results = &calls.last().unwrap().results;
    assert!(results[0].contains("TL1.2 Mỗi ca 20 phút."), "{results:?}");
    assert!(
        results[2].contains("Không có đoạn nào mang mã TL1.9"),
        "{results:?}"
    );

    let model = FakeModel::start(vec![
        introduction(),
        Step::Say("Xong."),
        // Claims to be done, and is sent back.
        Step::Say("Đã viết xong."),
        overview(),
        Step::Say("Xong."),
        use_case("TL1.2"),
        Step::Say("Xong."),
        quality(),
        Step::Say("Xong."),
    ])
    .await;
    let (outcome, seen) = desk.run(engine, protocol, &model, Job::Write).await;
    outcome.unwrap();
    let written: Vec<&str> = seen
        .iter()
        .filter_map(|event| match event {
            Event::Saved { section } => Some(section.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        written,
        ["gioi-thieu", "tong-quan", "UC01", "phi-chuc-nang"]
    );
    let project = desk.load();
    assert_eq!(project.sections["UC01"].sources, ["TL1.2"]);
    assert_eq!(
        project.sections["phi-chuc-nang"].content["ds_nfr"].as_rows()[0]["ma_nfr"].as_text(),
        "NFR01"
    );

    let model = FakeModel::start(vec![use_case("TL1.1"), Step::Say("Xong.")]).await;
    let job = Job::Rewrite {
        section: "UC01".into(),
        wish: "Thêm bước xác nhận".into(),
    };
    desk.run(engine, protocol, &model, job).await.0.unwrap();
    assert_eq!(desk.load().sections["UC01"].version, 2);
    let body = &model.new_calls()[0].body;
    assert!(body.contains("Thêm bước xác nhận") && body.contains("Mỗi ca 20 phút"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn claude_writes_a_document() {
    writes_a_document(Engine::Claude, Protocol::Anthropic).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn opencode_writes_a_document() {
    writes_a_document(Engine::OpenCode, Protocol::OpenAiChat).await;
}

/// What was written before a failure is kept, and the next run goes on from there.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn work_continues_after_a_failure() {
    let (engine, protocol) = (Engine::Claude, Protocol::Anthropic);
    let desk = Desk::new();
    let model = FakeModel::start(vec![outline("TL1.1"), Step::Say("Xong.")]).await;
    desk.run(engine, protocol, &model, Job::Outline)
        .await
        .0
        .unwrap();

    let model = FakeModel::start(vec![introduction(), Step::Say("Xong."), Step::Fail(401)]).await;
    let (outcome, _) = desk.run(engine, protocol, &model, Job::Write).await;
    assert!(
        matches!(outcome, Err(AuthorError::Engine(EngineError::Rejected))),
        "{outcome:?}"
    );
    assert_eq!(desk.load().sections.len(), 1);

    // Stopped by the user in the middle of a section.
    let model = FakeModel::start(vec![overview(), Step::Say("Xong."), Step::Hang]).await;
    let running = desk.run(engine, protocol, &model, Job::Write);
    let stop = async {
        while desk.load().sections.len() < 2 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::select! {
        (outcome, _) = running => panic!("{outcome:?}"),
        () = stop => {}
    }

    let model = FakeModel::start(vec![
        use_case("TL1.1"),
        Step::Say("Xong."),
        quality(),
        Step::Say("Xong."),
    ])
    .await;
    let (outcome, seen) = desk.run(engine, protocol, &model, Job::Write).await;
    outcome.unwrap();
    assert!(
        matches!(&seen[0], Event::Writing { section, done: 2, total: 4, .. } if section == "UC01"),
        "{seen:?}"
    );
    assert_eq!(desk.load().sections.len(), 4);
}
