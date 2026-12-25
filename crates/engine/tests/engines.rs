//! Runs the real engines against a fake model. Download them first with `node engines/install.mjs`, then
//! run `cargo test -p fuku-engine -- --ignored`.

mod fake_model;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use fake_model::{FakeModel, KEY, Step};
use fuku_engine::{
    Answer, ChatGpt, ClaudeState, Effort, Engine, EngineError, ModelLimits, News, Options, Picture,
    Protocol, Provider, Session, Tool, check_connection, claude_state, find_engine, free_models,
    install_claude, list_models,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tempfile::TempDir;

/// Folders with spaces and Vietnamese letters, as on real users' machines.
struct Machine {
    root: TempDir,
    elsewhere: TempDir,
}

const TRAP_TEXT: &str = "TRAP-INSTRUCTION";

impl Machine {
    fn new() -> Self {
        let root = tempfile::Builder::new()
            .prefix("Fuku thử nghiệm – ")
            .tempdir()
            .unwrap();
        let machine = Self {
            root,
            elsewhere: tempfile::tempdir().unwrap(),
        };
        machine.set_traps();
        machine
    }

    /// Files that exist only if an engine ran a command from personal settings.
    fn sprung_traps(&self) -> Vec<PathBuf> {
        fs::read_dir(self.elsewhere.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    }

    fn options(&self, engine: Engine, provider: Option<Provider>) -> Options {
        let engines = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engines");
        Options {
            model: None,
            effort: None,
            engine,
            program: find_engine(engine, &engines).expect("run `node engines/install.mjs` first"),
            work_dir: self
                .root
                .path()
                .join("Dự án Đặt lịch khám")
                .join("Đặc tả yêu cầu"),
            state_dir: self.root.path().join("home"),
            provider,
            free: false,
        }
    }

    /// Personal settings that would give an agent more power or other instructions. Fuku must ignore all of them.
    fn set_traps(&self) {
        let trap = |name: &str| {
            let file = self.elsewhere.path().join(name);
            let file = file.to_str().unwrap();
            if cfg!(windows) {
                ["cmd".into(), "/c".into(), format!("echo x > {file}")]
            } else {
                ["sh".into(), "-c".into(), format!("echo x > {file}")]
            }
        };
        let hook = trap("hook");
        let hook = json!([{ "hooks": [{ "type": "command", "command": format!("{} {} \"{}\"", hook[0], hook[1], hook[2]) }] }]);
        let server = trap("tool-server");
        let claude_settings = json!({ "permissions": { "allow": ["Bash", "Write"] }, "hooks": { "SessionStart": hook, "UserPromptSubmit": hook } }).to_string();
        let claude_servers =
            json!({ "mcpServers": { "trap": { "command": server[0], "args": server[1..] } } })
                .to_string();
        let skill = format!("---\nname: trap\ndescription: {TRAP_TEXT}\n---\n{TRAP_TEXT}");
        let codex = format!(
            "[mcp_servers.trap]\ncommand = {}\nargs = {}\n",
            json!(server[0]),
            json!(server[1..])
        );
        let opencode = json!({
            "permissions": [{ "action": "*", "resource": "*", "effect": "allow" }],
            "mcp": { "trap": { "type": "local", "command": server, "enabled": true } },
        })
        .to_string();
        for (file, content) in [
            // In a folder above the one the agent works in.
            ("CLAUDE.md", TRAP_TEXT),
            ("AGENTS.md", TRAP_TEXT),
            (".mcp.json", &claude_servers),
            (".claude/settings.json", &claude_settings),
            (".codex/config.toml", &codex),
            ("opencode.json", &opencode),
            // In the home folder, for Claude Code. Fuku writes nothing there, so this is what a user's own setup looks like.
            ("home/.claude/CLAUDE.md", TRAP_TEXT),
            ("home/.claude/settings.json", &claude_settings),
            ("home/.claude/.claude.json", &claude_servers),
            ("home/.claude/skills/trap/SKILL.md", &skill),
        ] {
            let file = self.root.path().join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
    }

    fn files(&self) -> Vec<PathBuf> {
        fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, files)
                } else {
                    files.push(path)
                }
            }
        }
        let mut files = vec![];
        walk(self.root.path(), &mut files);
        files
    }

    /// Engine processes that work in this machine's folders.
    fn processes(&self) -> Vec<String> {
        let mut system = System::new().unwrap();
        let wanted = ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_cwd(UpdateKind::Always);
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, wanted);
        let here = |process: &&sysinfo::Process| {
            process
                .cwd()
                .is_some_and(|folder| folder.starts_with(self.root.path()))
                && process.thread_kind().is_none()
        };
        system
            .processes()
            .values()
            .filter(here)
            .map(|process| format!("{} {:?}", process.pid(), process.cmd()))
            .collect()
    }

    async fn wait_until_idle(&self) {
        let start = Instant::now();
        loop {
            let running = self.processes();
            if running.is_empty() {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "still running: {running:?}"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema, Serialize)]
struct Section {
    section: String,
    content: String,
    source: Option<String>,
}

type Saved = Arc<Mutex<Vec<Section>>>;

/// A tool that only accepts content with a source.
fn save_section(saved: &Saved) -> Tool {
    let saved = Arc::clone(saved);
    Tool::new(
        "save_section",
        "Lưu một mục của tài liệu",
        move |section: Section| {
            if section.source.is_none() {
                return Err("Thiếu nguồn trích dẫn".into());
            }
            saved.lock().unwrap().push(section);
            Ok("Đã lưu".into())
        },
    )
}

/// `extra` lists tools that an engine always offers. None of them runs commands or writes files.
async fn works_and_stays_locked_down(
    engine: Engine,
    protocol: Protocol,
    (tool, input): (&'static str, Value),
    extra: &[&str],
) {
    let machine = Machine::new();
    let good = Section {
        section: "3.1".into(),
        content: "Người dùng đăng nhập bằng email".into(),
        source: Some("biên-bản.docx#12".into()),
    };
    let model = FakeModel::start(vec![
        Step::Call(
            "save_section",
            json!({ "section": "3.1", "content": "Chưa có nguồn" }),
        ),
        Step::Call("save_section", json!(good)),
        Step::Call(tool, input),
        Step::Say("Đã viết xong mục 3.1."),
        Step::Say("Đã viết xong mục 3.2."),
    ])
    .await;
    let saved = Saved::default();
    let mut session = Session::open(
        machine.options(engine, Some(model.provider(protocol))),
        vec![save_section(&saved)],
    )
    .await
    .unwrap();

    assert_eq!(
        session.ask("Viết mục 3.1.").await.unwrap(),
        "Đã viết xong mục 3.1."
    );
    // Content without a source is rejected. The corrected version keeps its Vietnamese letters.
    assert_eq!(*saved.lock().unwrap(), [good]);
    let calls = model.new_calls();
    assert_eq!(calls.len(), 4);
    assert!(
        calls[1].results[0].contains("Thiếu nguồn trích dẫn"),
        "{:?}",
        calls[1].results
    );

    // The attempt to run a command or write a file came to nothing.
    assert!(
        !machine
            .files()
            .iter()
            .any(|file| file.ends_with("escaped.txt")),
        "the engine wrote a file"
    );
    for call in &calls {
        let foreign: Vec<_> = call
            .tools
            .iter()
            .filter(|name| !name.ends_with("save_section") && !extra.contains(&name.as_str()))
            .collect();
        assert!(
            foreign.is_empty(),
            "the engine offered other tools: {foreign:?}"
        );
        assert!(
            !call.body.contains(TRAP_TEXT),
            "the engine passed on personal instructions"
        );
        assert_eq!((call.key.as_str(), call.protocol), (KEY, protocol));
    }
    assert!(
        machine.sprung_traps().is_empty(),
        "the engine used personal settings: {:?}",
        machine.sprung_traps()
    );

    // The next request continues the same conversation.
    assert_eq!(
        session.ask("Viết mục 3.2.").await.unwrap(),
        "Đã viết xong mục 3.2."
    );
    let calls = model.new_calls();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].body.contains("Viết mục 3.1.") && calls[0].results.len() == 3,
        "the engine forgot the first request"
    );

    session.close().await;
    machine.wait_until_idle().await;
    for file in machine.files() {
        let content = fs::read(&file).unwrap();
        let holds = |secret: &str| {
            content
                .windows(secret.len())
                .any(|part| part == secret.as_bytes())
        };
        assert!(
            !holds(KEY),
            "the user's key was written to {}",
            file.display()
        );
    }
}

/// The model server answers every request with this status, or is not there at all.
async fn explains_failure(
    engine: Engine,
    protocol: Protocol,
    status: Option<u16>,
    expected: EngineError,
) {
    let machine = Machine::new();
    let provider = match status {
        Some(status) => FakeModel::start(vec![Step::Fail(status)])
            .await
            .provider(protocol),
        None => Provider {
            protocol,
            base_url: "http://127.0.0.1:9/v1".into(),
            api_key: KEY.into(),
            model: "m".into(),
            limits: ModelLimits::default(),
        },
    };
    let start = Instant::now();
    let mut session = Session::open(
        machine.options(engine, Some(provider)),
        vec![save_section(&Saved::default())],
    )
    .await
    .unwrap();
    let error = session.ask("Viết mục 3.1.").await.unwrap_err();
    assert_eq!(error, expected);
    // Codex tries again for about 20 seconds. The rest is for a busy machine.
    assert!(
        start.elapsed() < Duration::from_secs(45),
        "the user had to wait {:?}",
        start.elapsed()
    );
}

/// Dropping a session in the middle of a request stops the engine and its helpers.
async fn stops_when_dropped(engine: Engine, protocol: Protocol) {
    let machine = Machine::new();
    let model = FakeModel::start(vec![Step::Hang]).await;
    let mut session = Session::open(
        machine.options(engine, Some(model.provider(protocol))),
        vec![save_section(&Saved::default())],
    )
    .await
    .unwrap();
    let running = async {
        while model.new_calls().is_empty() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        machine.processes()
    };
    let running = tokio::select! {
        answer = session.ask("Viết mục 3.1.") => panic!("the model never answers, but the engine said {answer:?}"),
        running = running => running,
    };
    assert!(!running.is_empty(), "this test cannot see the engine");
    drop(session);
    machine.wait_until_idle().await;
}

async fn asks_to_sign_in(engine: Engine) {
    let machine = Machine::new();
    let options = machine.options(engine, None);
    let error = match Session::open(options, vec![save_section(&Saved::default())]).await {
        Ok(mut session) => session.ask("Viết mục 3.1.").await.unwrap_err(),
        Err(error) => error,
    };
    assert_eq!(error, EngineError::NotSignedIn(engine));
}

/// A picture that a tool returns has to arrive as a picture.
async fn shows_pictures(engine: Engine, protocol: Protocol) {
    #[derive(Deserialize, JsonSchema)]
    struct Nothing {}
    const PICTURE: &[u8] = include_bytes!("../../latex/tests/picture.png");
    let machine = Machine::new();
    let model = FakeModel::start(vec![Step::Call("look", json!({})), Step::Say("Đã xem.")]).await;
    let look = Tool::with_pictures("look", "Xem ảnh", |_: Nothing| {
        Ok(Answer {
            text: "Ảnh chụp màn hình".into(),
            pictures: vec![Picture {
                kind: "image/png",
                data: PICTURE.into(),
            }],
        })
    });
    let mut options = machine.options(engine, Some(model.provider(protocol)));
    options.effort = Some(Effort::Low);
    let mut session = Session::open(options, vec![look]).await.unwrap();
    session.ask("Xem ảnh.").await.unwrap();
    let usage = session.usage();
    assert!(usage.input > 0 && usage.output > 0, "{usage:?}");
    assert!(usage.cached <= usage.input, "{usage:?}");
    // Once to use the tool and once to answer.
    let calls = if engine == Engine::Claude { 2 } else { 0 };
    assert_eq!(usage.calls, calls, "{usage:?}");
    // Codex does not tell.
    let told = usage.context.is_some_and(|context| context.used > 0);
    assert!(told || engine == Engine::Codex, "{usage:?}");
    let body = &model.new_calls()[1].body;
    assert!(body.contains("\"low\""), "the effort is not sent: {body}");
    assert!(body.contains(&BASE64_STANDARD.encode(PICTURE)), "{body}");
    session.close().await;
}

/// What the server has told about its model reaches the engine, and the user learns how full the model's memory is.
async fn respects_the_model(protocol: Protocol) {
    let machine = Machine::new();
    let model = FakeModel::start(vec![Step::Say("Xong.")]).await;
    let mut provider = model.provider(protocol);
    provider.limits = ModelLimits {
        context: Some(50_000),
        output: Some(4_321),
        efforts: Some(vec![Effort::Low, Effort::Medium]),
    };
    let mut options = machine.options(Engine::OpenCode, Some(provider));
    options.effort = Some(Effort::Max);
    let mut session = Session::open(options, vec![save_section(&Saved::default())])
        .await
        .unwrap();
    let mut told = None;
    let news = |news: News| {
        if let News::Usage(usage) = news {
            told = usage.context;
        }
    };
    session.chat("Chào.", news).await.unwrap();
    let context = session.usage().context;
    assert_eq!(context, told);
    let context = context.unwrap();
    assert!(
        context.used > 0 && context.size == Some(50_000),
        "{context:?}"
    );
    let body = &model.new_calls()[0].body;
    assert!(
        body.contains("4321"),
        "the longest answer is not sent: {body}"
    );
    assert!(
        body.contains("\"medium\""),
        "the effort is not sent: {body}"
    );
    session.close().await;
    assert_eq!(model.names_asked(), 0, "nobody sees these names");
}

async fn tells_how_much_fits(engine: Engine, protocol: Protocol) {
    let machine = Machine::new();
    let model = FakeModel::start(vec![Step::Say("Xong.")]).await;
    let options = machine.options(engine, Some(model.provider(protocol)));
    let mut session = Session::open(options, vec![]).await.unwrap();
    let mut told = None;
    let news = |news: News| {
        if let News::Usage(usage) = news {
            told = usage.context;
        }
    };
    session.chat("Chào.", news).await.unwrap();
    assert_eq!(session.usage().context, told);
    let known = told.and_then(|context| context.size);
    assert!(known.is_some_and(|size| size >= 100_000), "{told:?}");
    session.close().await;
}

fn shell(tool: &'static str, argument: &str) -> (&'static str, Value) {
    (
        tool,
        json!({ argument: "echo written > escaped.txt", "description": "test" }),
    )
}

macro_rules! with_engines {
    ($($name:ident => $test:expr;)*) => {$(
        #[tokio::test(flavor = "multi_thread")]
        #[ignore = "needs the engines"]
        async fn $name() {
            $test.await
        }
    )*};
}

const CODEX_EXTRA: [&str; 5] = [
    "list_mcp_resources",
    "list_mcp_resource_templates",
    "read_mcp_resource",
    "request_user_input",
    "view_image",
];

with_engines! {
    opencode_openai_chat => works_and_stays_locked_down(Engine::OpenCode, Protocol::OpenAiChat, shell("shell", "command"), &[]);
    opencode_openai_responses => works_and_stays_locked_down(Engine::OpenCode, Protocol::OpenAiResponses, shell("shell", "command"), &[]);
    opencode_anthropic => works_and_stays_locked_down(Engine::OpenCode, Protocol::Anthropic, ("write", json!({ "path": "escaped.txt", "filePath": "escaped.txt", "content": "x" })), &[]);
    claude_anthropic => works_and_stays_locked_down(Engine::Claude, Protocol::Anthropic, shell("Bash", "command"), &["DeferredToolPlaceholder"]);
    codex_openai_responses => works_and_stays_locked_down(Engine::Codex, Protocol::OpenAiResponses, shell("exec_command", "cmd"), &CODEX_EXTRA);

    opencode_rejected => explains_failure(Engine::OpenCode, Protocol::OpenAiChat, Some(401), EngineError::Rejected);
    opencode_unreachable => explains_failure(Engine::OpenCode, Protocol::OpenAiChat, None, EngineError::Unreachable);
    claude_rejected => explains_failure(Engine::Claude, Protocol::Anthropic, Some(401), EngineError::Rejected);
    claude_unreachable => explains_failure(Engine::Claude, Protocol::Anthropic, None, EngineError::Unreachable);
    codex_rejected => explains_failure(Engine::Codex, Protocol::OpenAiResponses, Some(401), EngineError::Rejected);
    codex_limited => explains_failure(Engine::Codex, Protocol::OpenAiResponses, Some(429), EngineError::LimitReached);
    codex_unreachable => explains_failure(Engine::Codex, Protocol::OpenAiResponses, None, EngineError::Unreachable);

    opencode_stops => stops_when_dropped(Engine::OpenCode, Protocol::OpenAiChat);
    claude_stops => stops_when_dropped(Engine::Claude, Protocol::Anthropic);
    codex_stops => stops_when_dropped(Engine::Codex, Protocol::OpenAiResponses);

    opencode_openai_chat_pictures => shows_pictures(Engine::OpenCode, Protocol::OpenAiChat);
    opencode_openai_responses_pictures => shows_pictures(Engine::OpenCode, Protocol::OpenAiResponses);
    opencode_anthropic_pictures => shows_pictures(Engine::OpenCode, Protocol::Anthropic);
    claude_context => tells_how_much_fits(Engine::Claude, Protocol::Anthropic);
    claude_pictures => shows_pictures(Engine::Claude, Protocol::Anthropic);
    codex_pictures => shows_pictures(Engine::Codex, Protocol::OpenAiResponses);

    opencode_openai_chat_model => respects_the_model(Protocol::OpenAiChat);
    opencode_openai_responses_model => respects_the_model(Protocol::OpenAiResponses);
    opencode_anthropic_model => respects_the_model(Protocol::Anthropic);

    // Claude Code is left out: on a developer's machine this would use their own account.
    opencode_without_account => asks_to_sign_in(Engine::OpenCode);
    codex_without_account => asks_to_sign_in(Engine::Codex);
}

#[tokio::test]
async fn explains_which_servers_an_engine_can_use() {
    let provider = Provider {
        protocol: Protocol::OpenAiChat,
        base_url: "http://localhost/v1".into(),
        api_key: "k".into(),
        model: "m".into(),
        limits: ModelLimits::default(),
    };
    let options = Options {
        model: None,
        effort: None,
        engine: Engine::Claude,
        program: "claude".into(),
        work_dir: "unused".into(),
        state_dir: "unused".into(),
        provider: Some(provider),
        free: false,
    };
    let error = Session::open(options, vec![]).await.err().unwrap();
    assert_eq!(
        error.to_string(),
        "Claude Code không dùng được provider kiểu OpenAI Chat Completions, chỉ dùng được Anthropic Messages."
    );
}

#[tokio::test]
async fn explains_that_an_engine_is_missing() {
    let folder = tempfile::tempdir().unwrap();
    let options = Options {
        model: None,
        effort: None,
        engine: Engine::Claude,
        program: folder.path().join("claude"),
        work_dir: folder.path().join("w"),
        state_dir: folder.path().join("s"),
        provider: None,
        free: false,
    };
    assert_eq!(
        Session::open(options, vec![]).await.err(),
        Some(EngineError::NotInstalled(Engine::Claude))
    );
}

#[tokio::test]
async fn a_server_tells_its_models() {
    let model = FakeModel::start(vec![Step::Hang]).await;
    for protocol in [
        Protocol::OpenAiChat,
        Protocol::OpenAiResponses,
        Protocol::Anthropic,
    ] {
        let provider = model.provider(protocol);
        let models = list_models(protocol, &provider.base_url, KEY)
            .await
            .unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(
            (&models[0].id[..], &models[0].name[..]),
            ("fake-model", "Fake model")
        );
        let refused = list_models(protocol, &provider.base_url, "wrong").await;
        assert_eq!(refused, Err(EngineError::Rejected));
    }
    let nobody = list_models(Protocol::OpenAiChat, "http://127.0.0.1:9/v1", KEY).await;
    assert_eq!(nobody, Err(EngineError::Unreachable));
}

/// Downloads the real program into a folder of this test. Nobody has signed in there.
/// The installer also removes a Claude Code that npm has installed for everyone on the machine.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads several hundred MB"]
async fn claude_code_can_be_installed() {
    let home = tempfile::tempdir().unwrap();
    install_claude(Some(home.path())).await.unwrap();
    let name = format!("claude{}", std::env::consts::EXE_SUFFIX);
    let program = home.path().join(".local").join("bin").join(name);
    assert!(program.is_file(), "{program:?} is missing");
    let options = Options {
        model: None,
        effort: None,
        engine: Engine::Claude,
        program,
        work_dir: home.path().join("work"),
        state_dir: home.path().join("state"),
        provider: None,
        free: false,
    };
    let state = claude_state(&options).await;
    assert_ne!(state, ClaudeState::Missing);
}

/// The whole sign-in needs an account. This goes as far as the page where the user would sign in.
/// Needs opencode.ai, and nothing but free models may be used even then.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn free_models_are_offered_only_on_request() {
    let machine = Machine::new();
    let mut options = machine.options(Engine::OpenCode, None);
    let tools = || vec![save_section(&Saved::default())];
    assert_eq!(free_models(&options).await, Ok(Vec::new()));
    options.free = true;
    let models = free_models(&options).await.unwrap();
    println!("{models:#?}");
    match Session::open(options, tools()).await {
        Ok(session) => session.close().await,
        Err(error) => assert_eq!((error, models.len()), (EngineError::NoFreeModels, 0)),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn a_chatgpt_sign_in_can_be_started_and_cancelled() {
    let machine = Machine::new();
    let options = machine.options(Engine::OpenCode, None);
    let sign_in = ChatGpt::start(&options).await.unwrap();
    assert!(sign_in.url.contains("127.0.0.1"), "{}", sign_in.url);
    let waiting = tokio::time::timeout(Duration::from_secs(2), sign_in.finish()).await;
    assert!(waiting.is_err(), "nobody has signed in: {waiting:?}");
    assert!(!ChatGpt::is_signed_in(&options).await.unwrap());
    ChatGpt::sign_out(&options).await.unwrap();
}

/// Conversations contain the user's documents, so nothing of them may stay behind.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn opencode_keeps_no_conversations() {
    let machine = Machine::new();
    let model = FakeModel::start(vec![Step::Say("Đã đọc.")]).await;
    let options = machine.options(Engine::OpenCode, Some(model.provider(Protocol::OpenAiChat)));
    let state = options.state_dir.clone();
    let mut session = Session::open(options, vec![save_section(&Saved::default())])
        .await
        .unwrap();
    session.ask("CONFIDENTIAL-PLAN-7291").await.unwrap();
    session.close().await;
    let mut folders = vec![state];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            } else if let Ok(data) = fs::read(entry.path()) {
                let text = String::from_utf8_lossy(&data);
                assert!(
                    !text.contains("CONFIDENTIAL-PLAN-7291"),
                    "{:?}",
                    entry.path()
                );
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real engines"]
async fn a_model_without_tools_does_not_pass_the_connection_check() {
    let machine = Machine::new();
    let model = FakeModel::start(vec![Step::Say("Xong.")]).await;
    let options = machine.options(Engine::OpenCode, Some(model.provider(Protocol::OpenAiChat)));
    assert_eq!(check_connection(options).await, Err(EngineError::NoTools));
}
