//! Labels a sample with the real engines and a scripted model. Download the engines first with
//! `node engines/install.mjs`, then run `cargo test -p fuku-labelling -- --ignored`.

#[allow(dead_code)]
#[path = "../../engine/tests/fake_model/mod.rs"]
mod fake_model;

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use fake_model::{FakeModel, Step};
use fuku_engine::{Engine, Options, Protocol, find_engine};
use fuku_labelling::{Labelled, LabellingError, Progress, label};
use serde_json::{Value, json};

const SAMPLE: &str = "srs-plain.docx";

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn correct_labels() -> Value {
    let file = root().join("fixtures/srs-plain.labels.json");
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

async fn run(
    engine: Engine,
    model: &FakeModel,
    protocol: Protocol,
) -> (Result<Labelled, LabellingError>, Vec<Progress>) {
    let folder = tempfile::tempdir().unwrap();
    let options = Options {
        model: None,
        effort: None,
        engine,
        program: find_engine(engine, &root().join("engines"))
            .expect("run `node engines/install.mjs` first"),
        work_dir: folder.path().join("work"),
        state_dir: folder.path().join("state"),
        provider: Some(model.provider(protocol)),
        free: false,
    };
    let sample = std::fs::read(root().join("fixtures").join(SAMPLE)).unwrap();
    let seen = Arc::<Mutex<Vec<Progress>>>::default();
    let log = Arc::clone(&seen);
    let outcome = label(options, SAMPLE, sample, move |step| {
        log.lock().unwrap().push(step);
    })
    .await;
    let seen = seen.lock().unwrap().clone();
    (outcome, seen)
}

async fn corrects_its_labels(engine: Engine, protocol: Protocol) {
    let mut wrong = correct_labels();
    wrong["repeats"][0]["region_to"] = json!("b999");
    let model = FakeModel::start(vec![
        Step::Call("read_sample", json!({ "page": 1 })),
        Step::Call("save_labels", wrong),
        // Stops too early and is sent back.
        Step::Say("Xong."),
        Step::Call("save_labels", correct_labels()),
        Step::Say("Đã đạt."),
    ])
    .await;
    let (outcome, seen) = run(engine, &model, protocol).await;
    let labelled = outcome.unwrap();
    assert_eq!(labelled.attempts, 2);
    assert!(labelled.result.success.is_some());
    assert_eq!(seen[0], Progress::Reading { page: 1, pages: 1 });
    assert!(
        matches!(
            seen[1],
            Progress::Checked {
                attempt: 1,
                errors: 1..,
                ..
            }
        ),
        "{seen:?}"
    );
    assert!(
        matches!(
            seen[2],
            Progress::Checked {
                attempt: 2,
                errors: 0,
                ..
            }
        ),
        "{seen:?}"
    );

    let calls = model.new_calls();
    let results = &calls.last().unwrap().results;
    assert!(results[0].contains("b9 Mã yêu cầu: FR01"), "{results:?}");
    assert!(
        results[1].contains("Not passed") && results[1].contains("b999"),
        "{results:?}"
    );
    assert!(results[2].contains("Passed"), "{results:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn claude_corrects_its_labels() {
    corrects_its_labels(Engine::Claude, Protocol::Anthropic).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn codex_corrects_its_labels() {
    corrects_its_labels(Engine::Codex, Protocol::OpenAiResponses).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn opencode_corrects_its_labels() {
    corrects_its_labels(Engine::OpenCode, Protocol::OpenAiChat).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn an_agent_that_only_talks_is_reported() {
    let model = FakeModel::start(vec![Step::Say("Tôi đã gán nhãn xong.")]).await;
    let (outcome, seen) = run(Engine::Claude, &model, Protocol::Anthropic).await;
    assert!(matches!(outcome, Err(LabellingError::NothingSaved)));
    assert_eq!(seen, []);
    // The first request and two reminders.
    assert_eq!(model.new_calls().len(), 3);
}
