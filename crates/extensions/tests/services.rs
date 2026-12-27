//! Uses a service that was made for these tests, with the same way to sign in as real ones.

use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use axum::{
    Form, Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use fuku_engine::Tool;
use fuku_extensions::{Client, Extensions, Item, ServiceError, Vault, Way};
use fuku_workspace::Skills;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
        PaginatedRequestParams, ServerCapabilities, ServerConfig, ToolAnnotations,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use serde_json::{Value, json};
use tokio::net::TcpListener;

/// Keeps secrets like the vault of the system does.
#[derive(Clone, Default)]
struct Safe(Arc<Mutex<HashMap<String, String>>>);

struct Place(Safe, String);

impl Vault for Place {
    fn load(&self) -> Result<Option<String>, String> {
        Ok(self.0.0.lock().unwrap().get(&self.1).cloned())
    }
    fn save(&self, secret: &str) -> Result<(), String> {
        self.0
            .0
            .lock()
            .unwrap()
            .insert(self.1.clone(), secret.into());
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        self.0.0.lock().unwrap().remove(&self.1);
        Ok(())
    }
}

impl Safe {
    fn vaults(&self) -> impl Fn(&str) -> Arc<dyn Vault> + Send + Sync + 'static {
        let safe = self.clone();
        move |url: &str| Arc::new(Place(safe.clone(), url.into())) as Arc<dyn Vault>
    }
}

#[derive(Clone)]
struct Tracker;

impl ServerHandler for Tracker {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tool = |name: &'static str, reads: bool| {
            let schema =
                json!({ "type": "object", "properties": { "text": { "type": "string" } } });
            rmcp::model::Tool::new(
                name,
                "Issues",
                Arc::new(schema.as_object().unwrap().clone()),
            )
            .with_annotations(ToolAnnotations::new().read_only(reads))
        };
        Ok(ListToolsResult::with_all_items(vec![
            tool("searchIssues", true),
            tool("createIssue", false),
        ]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let input = request.arguments.unwrap_or_default();
        let text = input.get("text").and_then(Value::as_str).unwrap_or("-");
        let content = vec![ContentBlock::text(format!("{}: {text}", request.name))];
        Ok(match text {
            "bad" => CallToolResult::error(content),
            _ => CallToolResult::success(content),
        }
        .into())
    }
}

#[derive(Clone)]
struct Doors {
    base: String,
    /// The secret that opens the service, or nothing when anybody may use it.
    secret: Option<&'static str>,
}

async fn guard(State(doors): State<Doors>, request: Request, next: Next) -> Response {
    let given = request.headers().get(header::AUTHORIZATION);
    let given = given.and_then(|value| value.to_str().ok());
    if let Some(secret) = doors.secret
        && given != Some(&format!("Bearer {secret}"))
    {
        let base = &doors.base;
        let hint =
            format!("Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource\"");
        return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, hint)]).into_response();
    }
    next.run(request).await
}

/// Starts the service and returns its address.
async fn start(secret: Option<&'static str>) -> String {
    start_with(secret, true).await
}

/// Without `registers`, only a client with a secret that was made before gets in. Its token has to be renewed at once.
async fn start_with(secret: Option<&'static str>, registers: bool) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let doors = Doors {
        base: base.clone(),
        secret,
    };
    let service = StreamableHttpService::new(
        || Ok(Tracker),
        NeverSessionManager::default().into(),
        StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true),
    );
    let resource = json!({ "resource": format!("{base}/mcp"), "authorization_servers": [base] });
    let mut server = json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize"),
        "token_endpoint": format!("{base}/token"),
        "registration_endpoint": format!("{base}/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
    });
    if !registers {
        server
            .as_object_mut()
            .unwrap()
            .remove("registration_endpoint");
        server["token_endpoint_auth_methods_supported"] = json!(["client_secret_post"]);
    }
    let register = |Json(mut wanted): Json<Value>| async move {
        wanted["client_id"] = json!("fuku-client");
        (StatusCode::CREATED, Json(wanted))
    };
    let token = move |Form(form): Form<HashMap<String, String>>| async move {
        let known = registers
            || form
                .get("client_secret")
                .is_some_and(|given| given == "hush");
        let renews = form["grant_type"] == "refresh_token" && form["refresh_token"] == "again";
        let right = known && renews
            || known
                && form["grant_type"] == "authorization_code"
                && form["code"] == "a-code"
                && form["client_id"] == "fuku-client"
                && form["code_verifier"].len() >= 43;
        if !right {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "invalid_grant" })),
            );
        }
        let token = json!({
            "access_token": "from-account", "token_type": "Bearer",
            "expires_in": if registers { 3600 } else { 1 },
            "refresh_token": "again",
        });
        (StatusCode::OK, Json(token))
    };
    let app = Router::new()
        .route_service("/mcp", service)
        .layer(from_fn_with_state(doors, guard))
        .route(
            "/.well-known/oauth-protected-resource",
            get(move || async move { Json(resource) }),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(move || async move { Json(server) }),
        )
        .route("/register", post(register))
        .route("/token", post(token));
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("{base}/mcp")
}

struct Desk {
    _folder: tempfile::TempDir,
    safe: Safe,
    extensions: Extensions,
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let skills = Arc::new(Skills::new(folder.path().join("skills")));
    Desk {
        extensions: Extensions::new(folder.path(), skills),
        safe: Safe::default(),
        _folder: folder,
    }
}

impl Desk {
    fn item(&self, key: &str) -> Item {
        let items = self.extensions.list(Some("/a"));
        items.into_iter().find(|item| item.key == key).unwrap()
    }

    async fn tools(&self, project: &str) -> (Vec<Tool>, Vec<String>) {
        let vaults = self.safe.vaults();
        let services = self
            .extensions
            .services(project, &vaults, |_, _, _| {})
            .await;
        let tools = services.tools.into_iter().flat_map(|(_, tools)| tools);
        (tools.collect(), services.missing)
    }
}

async fn run(tool: Tool, input: Value) -> Result<String, String> {
    let work = tokio::task::spawn_blocking(move || tool.run(input));
    work.await.unwrap().map(|answer| answer.text)
}

#[tokio::test]
async fn a_service_is_only_used_where_the_user_wants_it() {
    let desk = desk();
    let url = start(None).await;
    let key = desk
        .extensions
        .add_service("Việc của đội", &url, Some("/a"))
        .unwrap();
    assert_eq!(key, "service/viec-cua-doi");
    let vaults = desk.safe.vaults();
    // It has never worked, so the user has to look at it first.
    assert_eq!(desk.tools("/a").await.1, ["Việc của đội"]);
    desk.extensions
        .connect("viec-cua-doi", None, &vaults)
        .await
        .unwrap();

    let service = desk.item(&key).service.unwrap();
    assert!(service.ready && service.way == Way::Open);
    assert_eq!(service.abilities[0].title, "Search issues");
    // What changes something waits for the user.
    assert_eq!(service.allowed, ["searchIssues".to_string()].into());

    let (mut tools, missing) = desk.tools("/a").await;
    assert_eq!((tools.len(), missing.len()), (1, 0));
    let tool = tools.remove(0);
    assert_eq!(tool.name(), "service_viec_cua_doi_searchIssues");
    assert_eq!(
        run(tool, json!({ "text": "x" })).await.unwrap(),
        "searchIssues: x\n"
    );
    assert!(desk.tools("/b").await.0.is_empty());

    desk.extensions
        .allow("viec-cua-doi", "createIssue", true)
        .unwrap();
    let (mut tools, _) = desk.tools("/a").await;
    assert_eq!(tools.len(), 2);
    assert!(
        run(tools.remove(1), json!({ "text": "bad" }))
            .await
            .is_err()
    );

    desk.extensions.switch(&key, None, true).unwrap();
    assert_eq!(desk.tools("/b").await.0.len(), 2);
    desk.extensions.remove(&key, &vaults).unwrap();
    assert!(desk.tools("/a").await.0.is_empty());
}

#[tokio::test]
async fn a_key_is_kept_only_when_it_is_right() {
    let desk = desk();
    let url = start(Some("right")).await;
    let extensions = &desk.extensions;
    extensions.add_service("Kho", &url, None).unwrap();
    let vaults = desk.safe.vaults();
    assert_eq!(
        extensions.connect("kho", None, &vaults).await,
        Err(ServiceError::NotSignedIn)
    );
    assert_eq!(
        extensions.connect("kho", Some("wrong"), &vaults).await,
        Err(ServiceError::Rejected)
    );
    assert!(desk.safe.0.lock().unwrap().is_empty());
    extensions
        .connect("kho", Some(" right "), &vaults)
        .await
        .unwrap();
    assert_eq!(desk.tools("/a").await.0.len(), 1);
    extensions.remove("service/kho", &vaults).unwrap();
    assert!(desk.safe.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_user_signs_in_on_the_page_of_the_service() {
    let desk = desk();
    let url = start(Some("from-account")).await;
    let extensions = &desk.extensions;
    extensions.add_service("Jira", &url, None).unwrap();
    let vaults = desk.safe.vaults();
    let sign_in = extensions.sign_in("jira", &vaults).await.unwrap();
    let page = reqwest::Url::parse(&sign_in.url).unwrap();
    let given: HashMap<_, _> = page.query_pairs().into_owned().collect();
    assert_eq!(page.path(), "/authorize");
    assert_eq!(given["code_challenge_method"], "S256");

    let waiting = tokio::spawn(sign_in.finish());
    let back = |path: &str| {
        format!(
            "{}{path}",
            given["redirect_uri"].trim_end_matches("/callback")
        )
    };
    // Other things that a browser asks for do not end the wait.
    let icon = reqwest::get(back("/favicon.ico")).await.unwrap();
    assert_eq!(icon.status(), 404);
    let state = &given["state"];
    let answer = reqwest::get(back(&format!("/callback?code=a-code&state={state}")));
    let answer = answer.await.unwrap().text().await.unwrap();
    assert!(answer.contains("Đã kết nối"));
    waiting.await.unwrap().unwrap();
    extensions.signed_in("jira").unwrap();
    extensions.connect("jira", None, &vaults).await.unwrap();
    assert_eq!(desk.tools("/a").await.0.len(), 1);
    // Secrets are not in the file with the settings.
    let settings = std::fs::read_to_string(desk._folder.path().join("extensions.json")).unwrap();
    assert!(!settings.contains("from-account") && !settings.contains("again"));

    // Somebody else's answer is not taken.
    let sign_in = extensions.sign_in("jira", &vaults).await.unwrap();
    let page = reqwest::Url::parse(&sign_in.url).unwrap();
    let given: HashMap<_, _> = page.query_pairs().into_owned().collect();
    let waiting = tokio::spawn(sign_in.finish());
    let forged = format!("{}?code=a-code&state=forged", given["redirect_uri"]);
    let answer = reqwest::get(forged).await.unwrap().text().await.unwrap();
    assert!(answer.contains("Chưa kết nối được"));
    assert_eq!(waiting.await.unwrap(), Err(ServiceError::SignInFailed));
}

#[tokio::test]
async fn a_service_may_ask_for_a_client_that_the_user_brings() {
    let desk = desk();
    let url = start_with(Some("from-account"), false).await;
    let extensions = &desk.extensions;
    extensions.add_service("Kho", &url, Some("/a")).unwrap();
    let vaults = desk.safe.vaults();
    let refused = extensions.sign_in("kho", &vaults).await.err();
    assert_eq!(refused, Some(ServiceError::NeedsClient));

    let file = r#"{"installed":{"client_id":"fuku-client","client_secret":"hush","auth_uri":"x"}}"#;
    let client = Client::read(file, "").unwrap();
    assert_eq!(client, Client::read(" fuku-client ", "hush").unwrap());
    assert!(Client::read("", "x").is_err() && Client::read("{}", "").is_err());
    extensions.bring_client("kho", &client, &vaults).unwrap();
    let sign_in = extensions.sign_in("kho", &vaults).await.unwrap();
    let page = reqwest::Url::parse(&sign_in.url).unwrap();
    let given: HashMap<_, _> = page.query_pairs().into_owned().collect();
    assert_eq!(given["client_id"], "fuku-client");
    let waiting = tokio::spawn(sign_in.finish());
    let back = format!(
        "{}?code=a-code&state={}",
        given["redirect_uri"], given["state"]
    );
    reqwest::get(back).await.unwrap();
    waiting.await.unwrap().unwrap();
    extensions.signed_in("kho").unwrap();
    // The token is over already, and only the secret gets a new one.
    extensions.connect("kho", None, &vaults).await.unwrap();
    assert_eq!(desk.tools("/a").await.0.len(), 1);

    let settings = std::fs::read_to_string(desk._folder.path().join("extensions.json")).unwrap();
    assert!(!settings.contains("hush"));
    extensions.remove("service/kho", &vaults).unwrap();
    assert!(desk.safe.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn services_of_google_share_a_client_and_only_read_at_first() {
    let desk = desk();
    let extensions = &desk.extensions;
    let vaults = desk.safe.vaults();
    extensions
        .add("service/google-docs", Some("/a"))
        .await
        .unwrap();
    let refused = extensions.sign_in("google-docs", &vaults).await.err();
    assert_eq!(refused, Some(ServiceError::NeedsClient));
    let client = Client::read("some-id", "some-secret").unwrap();
    extensions
        .bring_client("google-docs", &client, &vaults)
        .unwrap();
    extensions
        .add("service/google-drive", Some("/a"))
        .await
        .unwrap();
    let kept = |key| desk.item(key).service.unwrap().client.unwrap().kept;
    assert!(kept("service/google-docs") && kept("service/google-drive"));
    extensions.remove("service/google-docs", &vaults).unwrap();
    assert_eq!(desk.safe.0.lock().unwrap().len(), 1);
    extensions.remove("service/google-drive", &vaults).unwrap();
    assert!(desk.safe.0.lock().unwrap().is_empty());
}

/// Uses the network: `cargo test -p fuku-extensions -- --ignored`.
#[tokio::test]
#[ignore]
async fn google_can_be_asked_to_sign_in() {
    let desk = desk();
    let extensions = &desk.extensions;
    let vaults = desk.safe.vaults();
    let client = Client::read("some-id.apps.googleusercontent.com", "x").unwrap();
    for (id, writes, scope) in [
        ("google-docs", false, "documents.readonly"),
        ("google-drive", true, "drive"),
    ] {
        extensions
            .add(&format!("service/{id}"), Some("/a"))
            .await
            .unwrap();
        extensions.bring_client(id, &client, &vaults).unwrap();
        extensions.let_write(id, writes).unwrap();
        let sign_in = extensions.sign_in(id, &vaults).await.unwrap();
        println!("{}", sign_in.url);
        let page = reqwest::Url::parse(&sign_in.url).unwrap();
        let given: HashMap<_, _> = page.query_pairs().into_owned().collect();
        assert_eq!(page.host_str(), Some("accounts.google.com"));
        assert_eq!(
            given["scope"],
            format!("https://www.googleapis.com/auth/{scope}")
        );
        assert_eq!(given["access_type"], "offline");
    }
}

#[test]
fn single_files_can_be_used_for_reference() {
    let desk = desk();
    let (outside, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let place = project.path().to_str().unwrap();
    let extensions = &desk.extensions;
    let files = fuku_workspace::Files::open(project.path()).unwrap();
    let path = |name: &str| outside.path().join(name);
    for name in ["a.txt", "b.txt"] {
        std::fs::write(path(name), "Giữ hồ sơ 10 năm").unwrap();
    }
    std::fs::create_dir(path("Quy định")).unwrap();
    let from = [
        path("a.txt"),
        path("gone.txt"),
        path("Quy định"),
        path("b.txt"),
    ];
    let problems = extensions.refer(&files, place, &from).unwrap();
    assert_eq!(problems.len(), 1);
    let own = extensions.own_references(place);
    let folders = |project: &str| {
        let folders = extensions.references(project).into_iter();
        folders.map(|(_, name, _)| name).collect::<Vec<_>>()
    };
    assert_eq!(folders(place), ["Quy định", "File đã thêm"]);
    assert_eq!(folders("/b"), [""; 0]);
    assert!(own.join("a.txt").exists() && own.join("b.txt").exists());

    let outsider = own.parent().unwrap().join("c.txt");
    std::fs::write(&outsider, "").unwrap();
    assert!(
        extensions
            .delete_references(place, Some("../c.txt"))
            .is_err()
    );
    extensions.delete_references(place, Some("a.txt")).unwrap();
    assert!(!own.join("a.txt").exists() && outsider.exists());
    assert_eq!(folders(place).len(), 2);
    // The folder goes with its last file.
    extensions.delete_references(place, Some("b.txt")).unwrap();
    assert_eq!(folders(place), ["Quy định"]);
    assert!(path("a.txt").exists() && path("b.txt").exists());

    extensions.refer(&files, place, &from[..1]).unwrap();
    extensions.delete_references(place, None).unwrap();
    assert!(!own.exists());
    assert_eq!(folders(place), ["Quy định"]);
}

#[test]
fn projects_choose_their_folders_for_reference() {
    let desk = desk();
    let (shared, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let inside = project.path().join("docs");
    std::fs::create_dir(&inside).unwrap();
    let first = project.path().to_str().unwrap();
    let extensions = &desk.extensions;
    let places = |project: &str| {
        let folders = extensions.references(project).into_iter();
        folders.map(|(_, _, place)| place).collect::<Vec<_>>()
    };
    assert!(extensions.add_library(&inside, Some(first)).is_err());
    assert!(
        extensions
            .add_library(&shared.path().join("x"), None)
            .is_err()
    );
    let key = extensions.add_library(shared.path(), Some(first)).unwrap();
    assert_eq!(
        (places(first), places("/b")),
        (vec![shared.path().into()], vec![])
    );
    // A second project does not take it from the first one.
    assert_eq!(
        extensions.add_library(shared.path(), Some("/b")).unwrap(),
        key
    );
    assert_eq!((places(first).len(), places("/b").len()), (1, 1));
    extensions.drop_reference(&key, first).unwrap();
    assert_eq!((places(first).len(), places("/b").len()), (0, 1));
    extensions.drop_reference(&key, "/b").unwrap();
    assert!(extensions.list(None).iter().all(|item| item.key != key));
    // One for all projects stays when a single project does not want it.
    let key = extensions.add_library(shared.path(), None).unwrap();
    extensions.drop_reference(&key, "/b").unwrap();
    assert_eq!((places(first).len(), places("/b").len()), (1, 0));
}
