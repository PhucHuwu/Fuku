//! Fuku's tools, offered to the agent over MCP. They are the only way an agent can read documents and save results.

use std::{
    io,
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header::AUTHORIZATION},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
};
use base64::prelude::{BASE64_STANDARD, Engine as _};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::common::schema_for_input,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;
use subtle::ConstantTimeEq;
use tokio::{net::TcpListener, task::spawn_blocking};
use tokio_util::sync::{CancellationToken, DropGuard};

/// Name of the tool server. Engines add it to the names of the tools.
pub(crate) const SERVER: &str = "fuku";

/// Something the agent can do in Fuku.
#[derive(Clone)]
pub struct Tool {
    definition: rmcp::model::Tool,
    run: Arc<Run>,
    /// What people call it, if it comes from another service.
    pub title: String,
    /// It is known that it changes nothing.
    pub reads: bool,
}

type Run = dyn Fn(Value) -> Result<Answer, String> + Send + Sync;

/// What the agent gets back from a tool.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub text: String,
    /// The agent sees these, if its model can.
    pub pictures: Vec<Picture>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Such as `image/png`.
    pub kind: &'static str,
    pub data: Vec<u8>,
}

impl From<String> for Answer {
    fn from(text: String) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }
}

impl Tool {
    /// Declares a tool. The agent reads the `Err` text, corrects its input and calls again.
    pub fn new<Input: JsonSchema + DeserializeOwned + 'static>(
        name: &'static str,
        description: &'static str,
        run: impl Fn(Input) -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        Self::with_pictures(name, description, move |input| run(input).map(Answer::from))
    }

    /// Like `new`, for a tool that can also show something.
    pub fn with_pictures<Input: JsonSchema + DeserializeOwned + 'static>(
        name: &'static str,
        description: &'static str,
        run: impl Fn(Input) -> Result<Answer, String> + Send + Sync + 'static,
    ) -> Self {
        let schema = schema_for_input::<Input>().expect("the input of a tool must be a struct");
        Self {
            definition: rmcp::model::Tool::new(name, description, schema),
            run: Arc::new(move |input| {
                run(serde_json::from_value(input)
                    .map_err(|error| format!("Dữ liệu gửi lên chưa đúng: {error}"))?)
            }),
            title: String::new(),
            reads: false,
        }
    }
}

impl Tool {
    /// A tool that is declared somewhere else, such as by another service.
    pub fn declared(
        name: String,
        description: String,
        schema: serde_json::Map<String, Value>,
        run: impl Fn(Value) -> Result<Answer, String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            definition: rmcp::model::Tool::new(name, description, Arc::new(schema)),
            run: Arc::new(run),
            title: String::new(),
            reads: false,
        }
    }

    pub fn known(self, title: &str, reads: bool) -> Self {
        Self {
            title: title.into(),
            reads,
            ..self
        }
    }

    pub fn run(&self, input: Value) -> Result<Answer, String> {
        (self.run)(input)
    }

    pub fn name(&self) -> &str {
        &self.definition.name
    }

    /// What the model reads about the tool before it uses any.
    pub fn declaration(&self) -> String {
        serde_json::to_string(&self.definition).unwrap_or_default()
    }

    /// Also tells `see` what the agent asked for and got.
    pub fn watched(
        self,
        see: impl Fn(&Value, &Result<Answer, String>) + Send + Sync + 'static,
    ) -> Self {
        let run = self.run;
        Self {
            run: Arc::new(move |input| {
                let result = run(input.clone());
                see(&input, &result);
                result
            }),
            ..self
        }
    }

    /// First asks `guard`. The tool does nothing when that has an answer.
    pub fn guarded(
        self,
        guard: impl Fn(&Value) -> Option<Result<Answer, String>> + Send + Sync + 'static,
    ) -> Self {
        let run = self.run;
        Self {
            run: Arc::new(move |input| match guard(&input) {
                Some(answer) => answer,
                None => run(input),
            }),
            ..self
        }
    }
}

/// Serves the tools to one session, on this machine only. Dropping it stops the server.
pub(crate) struct ToolServer {
    pub url: String,
    /// Keeps other programs on the machine from calling the tools.
    pub token: String,
    pub names: Vec<String>,
    offered: Arc<AtomicBool>,
    _stop: DropGuard,
}

impl ToolServer {
    pub async fn start(tools: Vec<Tool>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let url = format!("http://{}/mcp", listener.local_addr()?);
        let token: String = rand::random::<[u8; 32]>()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let names = tools
            .iter()
            .map(|tool| tool.definition.name.to_string())
            .collect();
        let handler = Handler {
            tools: tools.into(),
            offered: Arc::default(),
        };
        let offered = Arc::clone(&handler.offered);

        let stop = CancellationToken::new();
        let config = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            .with_cancellation_token(stop.child_token());
        let service = StreamableHttpService::new(
            move || Ok(handler.clone()),
            NeverSessionManager::default().into(),
            config,
        );
        let app = Router::new()
            .route_service("/mcp", service)
            .layer(from_fn_with_state(
                Arc::from(format!("Bearer {token}")),
                authorize,
            ));
        let stopped = stop.clone().cancelled_owned();
        tokio::spawn(async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(stopped)
                .await
        });
        Ok(Self {
            url,
            token,
            names,
            offered,
            _stop: stop.drop_guard(),
        })
    }

    /// Whether an engine has asked for the list of tools.
    pub fn offered(&self) -> bool {
        self.offered.load(Ordering::Relaxed)
    }
}

async fn authorize(State(expected): State<Arc<str>>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(AUTHORIZATION)
        .map_or(&[][..], |value| value.as_bytes());
    if bool::from(given.ct_eq(expected.as_bytes())) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

#[derive(Clone)]
struct Handler {
    tools: Arc<[Tool]>,
    offered: Arc<AtomicBool>,
}

impl ServerHandler for Handler {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(SERVER, env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        self.offered.store(true, Ordering::Relaxed);
        Ok(ListToolsResult::with_all_items(
            self.tools
                .iter()
                .map(|tool| tool.definition.clone())
                .collect(),
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(index) = self
            .tools
            .iter()
            .position(|tool| tool.definition.name == request.name)
        else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool: {}", request.name),
                None,
            ));
        };
        let tools = Arc::clone(&self.tools);
        let input = Value::Object(request.arguments.unwrap_or_default());
        // Tools read and write files, which would block the server.
        let outcome = spawn_blocking(move || (tools[index].run)(input)).await;
        let result = match outcome {
            Ok(Ok(Answer { text, pictures })) => {
                let mut content = vec![ContentBlock::text(text)];
                content.extend(pictures.into_iter().map(|picture| {
                    ContentBlock::image(BASE64_STANDARD.encode(picture.data), picture.kind)
                }));
                CallToolResult::success(content)
            }
            Ok(Err(text)) => CallToolResult::error(vec![ContentBlock::text(text)]),
            Err(_) => {
                CallToolResult::error(vec![ContentBlock::text("Công cụ gặp lỗi bên trong Fuku.")])
            }
        };
        Ok(result.into())
    }
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    use super::*;

    async fn status(server: &ToolServer, authorization: &str) -> String {
        let address = server
            .url
            .trim_start_matches("http://")
            .trim_end_matches("/mcp");
        let mut stream = TcpStream::connect(address).await.unwrap();
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: {address}\r\n{authorization}Connection: close\r\nAccept: application/json, text/event-stream\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response.split(' ').nth(1).unwrap().into()
    }

    #[tokio::test]
    async fn rejects_callers_without_the_token() {
        let server = ToolServer::start(vec![]).await.unwrap();
        assert_eq!(status(&server, "").await, "401");
        assert_eq!(
            status(&server, "Authorization: Bearer wrong\r\n").await,
            "401"
        );
        assert_eq!(
            status(
                &server,
                &format!("Authorization: Bearer {}\r\n", "0".repeat(64))
            )
            .await,
            "401"
        );
        assert_eq!(
            status(
                &server,
                &format!("Authorization: Bearer {}\r\n", server.token)
            )
            .await,
            "200"
        );
    }
}
