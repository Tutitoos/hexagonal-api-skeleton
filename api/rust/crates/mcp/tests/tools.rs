//! Behaviour of the MCP adapter, driven through rmcp's real client. The client's HTTP layer calls the handler that
//! `create_mcp_handler` returns, in process: no socket, one request per POST, no session.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::any::Any;
use std::collections::HashMap;
use std::convert::Infallible;
use std::fmt::{Debug, Write as _};
use std::sync::{Arc, LazyLock, Mutex};

use application::AppError;
use application::creating::CreateCourseCommand;
use application::finding::{CourseById, CourseResponse, Courses, CoursesPage};
use application::registering::RegisterAuthorCommand;
use async_trait::async_trait;
use axum::body::{Body, to_bytes};
use domain::DomainError;
use futures_util::stream::BoxStream;
use http::{HeaderName, HeaderValue, Request, StatusCode, header};
use kit::{AuthError, BoxError, CommandBus, Context, Principal, QueryBus};
use mcp::{McpDeps, McpHandler, create_mcp_handler};
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientJsonRpcMessage, ServerJsonRpcMessage};
use rmcp::service::{RoleClient, RunningService, ServiceExt};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::{
    StreamableHttpClient, StreamableHttpClientTransportConfig, StreamableHttpError, StreamableHttpPostResponse,
};
use serde_json::{Value, json};
use sse_stream::{Error as SseError, Sse};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context as LayerContext, Layer, SubscriberExt};

const ADMIN_ID: &str = "00000000-0000-4000-8000-000000000001";
const AUTHOR_ID: &str = "11111111-1111-4111-8111-111111111111";
const COURSE_ID: &str = "33333333-3333-4333-8333-333333333333";
const URL: &str = "http://mcp.test/mcp";

fn admin() -> Context {
    Context::with_principal(Principal {
        subject: ADMIN_ID.into(),
        roles: vec!["admin".into()],
    })
}

fn author() -> Context {
    Context::with_principal(Principal {
        subject: AUTHOR_ID.into(),
        roles: vec!["author".into()],
    })
}

fn admin_principal() -> Option<Principal> {
    admin().principal
}

/// One message that reached a fake bus, with the principal of the context it arrived with.
struct Call {
    type_name: &'static str,
    principal: Option<Principal>,
    payload: Box<dyn Any + Send>,
}

#[derive(Default)]
struct Log(Mutex<Vec<Call>>);

impl Log {
    fn record(&self, ctx: &Context, type_name: &'static str, payload: Box<dyn Any + Send>) {
        self.0.lock().unwrap().push(Call {
            type_name,
            principal: ctx.principal.clone(),
            payload,
        });
    }

    fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    fn seen(&self) -> Vec<(&'static str, Option<Principal>)> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|call| (call.type_name, call.principal.clone()))
            .collect()
    }

    fn sent<T: Any + Clone>(&self) -> Vec<T> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|call| call.payload.downcast_ref::<T>().cloned())
            .collect()
    }
}

type CommandOutcome = Box<dyn Fn() -> Result<(), BoxError> + Send + Sync>;
type QueryOutcome = Box<dyn Fn() -> Result<Box<dyn Any + Send>, BoxError> + Send + Sync>;

struct FakeCommands {
    log: Log,
    outcome: CommandOutcome,
}

#[async_trait]
impl CommandBus for FakeCommands {
    async fn dispatch_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        command: Box<dyn Any + Send>,
    ) -> Result<(), BoxError> {
        self.log.record(ctx, type_name, command);
        (self.outcome)()
    }
}

struct FakeQueries {
    log: Log,
    outcome: QueryOutcome,
}

#[async_trait]
impl QueryBus for FakeQueries {
    async fn ask_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        query: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, BoxError> {
        self.log.record(ctx, type_name, query);
        (self.outcome)()
    }
}

fn commands(outcome: impl Fn() -> Result<(), BoxError> + Send + Sync + 'static) -> Arc<FakeCommands> {
    Arc::new(FakeCommands {
        log: Log::default(),
        outcome: Box::new(outcome),
    })
}

fn queries(outcome: impl Fn() -> Result<Box<dyn Any + Send>, BoxError> + Send + Sync + 'static) -> Arc<FakeQueries> {
    Arc::new(FakeQueries {
        log: Log::default(),
        outcome: Box::new(outcome),
    })
}

fn accepting_commands() -> Arc<FakeCommands> {
    commands(|| Ok(()))
}

fn course() -> CourseResponse {
    CourseResponse {
        id: COURSE_ID.into(),
        name: "Rust".into(),
        duration: "10 hours".into(),
        author_id: AUTHOR_ID.into(),
    }
}

fn course_queries() -> Arc<FakeQueries> {
    queries(|| Ok(Box::new(course()) as Box<dyn Any + Send>))
}

/// A failure a fake bus returns, built fresh for each call.
type Failure = fn() -> BoxError;

fn boxed(error: impl std::error::Error + Send + Sync + 'static) -> BoxError {
    Box::new(error)
}

/// rmcp's client over the in-process handler: each JSON-RPC message is one POST answered by one JSON response.
#[derive(Clone)]
struct InProcess {
    handler: McpHandler,
    ctx: Context,
    session_ids: Arc<Mutex<Vec<Option<String>>>>,
}

impl StreamableHttpClient for InProcess {
    type Error = Infallible;

    async fn post_message(
        &self,
        uri: Arc<str>,
        message: ClientJsonRpcMessage,
        session_id: Option<Arc<str>>,
        _auth_header: Option<String>,
        _custom_headers: HashMap<HeaderName, HeaderValue>,
    ) -> Result<StreamableHttpPostResponse, StreamableHttpError<Infallible>> {
        let body = serde_json::to_vec(&message)?;
        let mut request = Request::post(&*uri)
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(session) = session_id {
            request = request.header("mcp-session-id", &*session);
        }
        let request = request
            .body(Body::from(body))
            .map_err(|error| StreamableHttpError::UnexpectedServerResponse(error.to_string().into()))?;

        let (parts, body) = (self.handler)(request, self.ctx.clone()).await.into_parts();
        let session = parts
            .headers
            .get("mcp-session-id")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        self.session_ids.lock().unwrap().push(session);
        let bytes = to_bytes(body, usize::MAX)
            .await
            .map_err(|error| StreamableHttpError::Io(std::io::Error::other(error)))?;

        match parts.status {
            StatusCode::ACCEPTED => Ok(StreamableHttpPostResponse::Accepted),
            StatusCode::OK => {
                let is_json = parts
                    .headers
                    .get(header::CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|value| value.starts_with("application/json"));
                if !is_json {
                    return Err(StreamableHttpError::UnexpectedContentType(None));
                }
                let message: ServerJsonRpcMessage = serde_json::from_slice(&bytes)?;
                Ok(StreamableHttpPostResponse::Json(message, None))
            }
            status => Err(StreamableHttpError::UnexpectedServerResponse(
                format!("HTTP {status}: {}", String::from_utf8_lossy(&bytes)).into(),
            )),
        }
    }

    async fn get_stream(
        &self,
        _uri: Arc<str>,
        _session_id: Option<Arc<str>>,
        _last_event_id: Option<String>,
        _auth_header: Option<String>,
        _custom_headers: HashMap<HeaderName, HeaderValue>,
    ) -> Result<BoxStream<'static, Result<Sse, SseError>>, StreamableHttpError<Infallible>> {
        Err(StreamableHttpError::ServerDoesNotSupportSse)
    }

    async fn delete_session(
        &self,
        _uri: Arc<str>,
        _session_id: Arc<str>,
        _auth_header: Option<String>,
        _custom_headers: HashMap<HeaderName, HeaderValue>,
    ) -> Result<(), StreamableHttpError<Infallible>> {
        Err(StreamableHttpError::ServerDoesNotSupportDeleteSession)
    }
}

struct Harness {
    client: RunningService<RoleClient, ()>,
    session_ids: Arc<Mutex<Vec<Option<String>>>>,
}

async fn connect(ctx: Context, commands: &Arc<FakeCommands>, queries: &Arc<FakeQueries>) -> Harness {
    let handler = create_mcp_handler(McpDeps {
        commands: commands.clone(),
        queries: queries.clone(),
    });
    let session_ids = Arc::new(Mutex::new(Vec::new()));
    let transport = InProcess {
        handler,
        ctx,
        session_ids: Arc::clone(&session_ids),
    };
    let transport =
        StreamableHttpClientTransport::with_client(transport, StreamableHttpClientTransportConfig::with_uri(URL));
    let client = ().serve(transport).await.expect("initialize succeeds");
    Harness { client, session_ids }
}

fn call(name: &'static str, arguments: Value) -> CallToolRequestParams {
    let Value::Object(arguments) = arguments else {
        panic!("tool arguments must be a JSON object");
    };
    CallToolRequestParams::new(name).with_arguments(arguments)
}

fn is_error(result: &CallToolResult) -> bool {
    result.is_error == Some(true)
}

fn text_of(result: &CallToolResult) -> String {
    let content = serde_json::to_value(&result.content).expect("content serializes");
    content[0]["text"].as_str().unwrap_or_default().to_owned()
}

fn structured(result: &CallToolResult) -> Value {
    result
        .structured_content
        .clone()
        .expect("a success carries structured content")
}

/// Events the capture layer saw, one line per event: level, then every field. Installed once per test binary.
static CAPTURED_EVENTS: LazyLock<Arc<Mutex<Vec<String>>>> = LazyLock::new(|| {
    let events = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Capture(Arc::clone(&events)));
    tracing::subscriber::set_global_default(subscriber).expect("no other subscriber is installed");
    events
});

struct Capture(Arc<Mutex<Vec<String>>>);

impl<S: Subscriber> Layer<S> for Capture {
    fn on_event(&self, event: &Event<'_>, _ctx: LayerContext<'_, S>) {
        let mut line = format!("{} ", event.metadata().level());
        event.record(&mut Fields(&mut line));
        self.0.lock().unwrap().push(line);
    }
}

struct Fields<'a>(&'a mut String);

impl Visit for Fields<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let _ = write!(self.0, "{}={:?} ", field.name(), value);
    }
}

#[tokio::test]
async fn tools_list_exposes_exactly_the_four_tools_with_input_and_output_schemas() {
    let harness = connect(admin(), &accepting_commands(), &course_queries()).await;

    let listed = harness.client.list_tools(None).await.expect("tools/list succeeds");

    let mut names: Vec<&str> = listed.tools.iter().map(|tool| tool.name.as_ref()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["create_course", "get_course", "list_courses", "register_author"]
    );
    for tool in &listed.tools {
        assert!(tool.output_schema.is_some(), "{} has no output schema", tool.name);
    }
    let schema_of = |name: &str| {
        listed
            .tools
            .iter()
            .find(|tool| tool.name == name)
            .map(|tool| Value::Object((*tool.input_schema).clone()))
            .expect("tool is listed")
    };
    let mut create_properties: Vec<String> = schema_of("create_course")["properties"]
        .as_object()
        .expect("create_course declares properties")
        .keys()
        .cloned()
        .collect();
    create_properties.sort_unstable();
    assert_eq!(create_properties, ["author_id", "duration", "id", "name"]);
    assert_eq!(schema_of("get_course")["required"], json!(["id"]));
}

#[tokio::test]
async fn only_the_read_tools_are_marked_read_only() {
    let harness = connect(admin(), &accepting_commands(), &course_queries()).await;

    let listed = harness.client.list_tools(None).await.expect("tools/list succeeds");

    let mut read_only: Vec<&str> = listed
        .tools
        .iter()
        .filter(|tool| tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true))
        .map(|tool| tool.name.as_ref())
        .collect();
    read_only.sort_unstable();
    assert_eq!(read_only, ["get_course", "list_courses"]);
}

#[tokio::test]
async fn register_author_dispatches_the_command_with_the_callers_principal() {
    let commands = accepting_commands();
    let harness = connect(admin(), &commands, &course_queries()).await;

    let result = harness
        .client
        .call_tool(call("register_author", json!({ "id": AUTHOR_ID, "name": "Ada" })))
        .await
        .expect("a success is a tool result");

    assert!(!is_error(&result));
    assert_eq!(structured(&result), json!({ "id": AUTHOR_ID }));
    assert_eq!(
        commands.log.sent::<RegisterAuthorCommand>(),
        [RegisterAuthorCommand {
            id: AUTHOR_ID.into(),
            name: "Ada".into(),
        }]
    );
    assert_eq!(commands.log.seen(), [("command.registering.author", admin_principal())]);
}

#[tokio::test]
async fn create_course_maps_its_arguments_onto_the_creating_command() {
    let commands = accepting_commands();
    let harness = connect(admin(), &commands, &course_queries()).await;

    let result = harness
        .client
        .call_tool(call(
            "create_course",
            json!({ "id": COURSE_ID, "name": "Rust", "duration": "10 hours", "author_id": AUTHOR_ID }),
        ))
        .await
        .expect("a success is a tool result");

    assert!(!is_error(&result));
    assert_eq!(
        commands.log.sent::<CreateCourseCommand>(),
        [CreateCourseCommand {
            id: COURSE_ID.into(),
            name: "Rust".into(),
            duration: "10 hours".into(),
            author_id: AUTHOR_ID.into(),
        }]
    );
}

#[tokio::test]
async fn get_course_returns_the_read_model_for_the_caller() {
    let queries = course_queries();
    let harness = connect(author(), &accepting_commands(), &queries).await;

    let result = harness
        .client
        .call_tool(call("get_course", json!({ "id": COURSE_ID })))
        .await
        .expect("a success is a tool result");

    assert_eq!(
        structured(&result),
        json!({ "id": COURSE_ID, "name": "Rust", "duration": "10 hours", "author_id": AUTHOR_ID })
    );
    assert_eq!(queries.log.sent::<CourseById>(), [CourseById { id: COURSE_ID.into() }]);
    assert_eq!(
        queries.log.seen(),
        [(
            "query.finding.course_by_id",
            Some(Principal {
                subject: AUTHOR_ID.into(),
                roles: vec!["author".into()],
            })
        )]
    );
}

#[tokio::test]
async fn list_courses_defaults_to_a_page_of_20_and_forwards_the_cursor() {
    let page = CoursesPage {
        items: vec![course()],
        end_cursor: COURSE_ID.into(),
        has_next_page: true,
    };
    let queries = queries(move || Ok(Box::new(page.clone()) as Box<dyn Any + Send>));
    let harness = connect(admin(), &accepting_commands(), &queries).await;

    let first_page = harness
        .client
        .call_tool(call("list_courses", json!({})))
        .await
        .expect("a success is a tool result");
    harness
        .client
        .call_tool(call("list_courses", json!({ "first": 5, "after": COURSE_ID })))
        .await
        .expect("a success is a tool result");

    assert_eq!(
        queries.log.sent::<Courses>(),
        [
            Courses {
                first: 20,
                after: String::new(),
            },
            Courses {
                first: 5,
                after: COURSE_ID.into(),
            },
        ]
    );
    assert_eq!(
        structured(&first_page),
        json!({
            "courses": [{ "id": COURSE_ID, "name": "Rust", "duration": "10 hours", "author_id": AUTHOR_ID }],
            "end_cursor": COURSE_ID,
            "has_next_page": true,
        })
    );
}

#[tokio::test]
async fn register_author_business_failures_are_tool_errors_carrying_their_code() {
    let cases: [(&str, Failure); 4] = [
        ("FORBIDDEN: forbidden", || boxed(AppError::from(AuthError::Forbidden))),
        ("UNAUTHENTICATED: authentication required", || {
            boxed(AppError::from(AuthError::Unauthenticated))
        }),
        ("BAD_USER_INPUT: author name can not be empty", || {
            boxed(AppError::from(DomainError::EmptyAuthorName))
        }),
        ("CONFLICT: author already exists", || {
            boxed(AppError::from(DomainError::AuthorAlreadyExists))
        }),
    ];
    for (expected, fail) in cases {
        let commands = commands(move || Err(fail()));
        let harness = connect(admin(), &commands, &course_queries()).await;

        let result = harness
            .client
            .call_tool(call("register_author", json!({ "id": AUTHOR_ID, "name": "Ada" })))
            .await
            .expect("a business failure is a tool result, never a protocol error");

        assert!(is_error(&result), "{expected}: not flagged as an error");
        assert_eq!(text_of(&result), expected);
    }
}

#[tokio::test]
async fn not_found_is_a_tool_error_for_create_course_and_get_course() {
    let commands = commands(|| Err(boxed(AppError::from(DomainError::AuthorNotFound))));
    let harness = connect(admin(), &commands, &course_queries()).await;
    let result = harness
        .client
        .call_tool(call(
            "create_course",
            json!({ "id": COURSE_ID, "name": "Rust", "duration": "10 hours", "author_id": AUTHOR_ID }),
        ))
        .await
        .expect("a business failure is a tool result");
    assert!(is_error(&result));
    assert_eq!(text_of(&result), "NOT_FOUND: author not found");

    let queries = queries(|| Err(boxed(AppError::from(DomainError::CourseNotFound))));
    let harness = connect(admin(), &accepting_commands(), &queries).await;
    let result = harness
        .client
        .call_tool(call("get_course", json!({ "id": COURSE_ID })))
        .await
        .expect("a business failure is a tool result");
    assert!(is_error(&result));
    assert_eq!(text_of(&result), "NOT_FOUND: course not found");
}

#[tokio::test]
async fn internal_failures_are_hidden_from_the_caller_and_logged_once() {
    let events = &*CAPTURED_EVENTS;
    let commands = commands(|| Err(boxed(std::io::Error::other("connection to db-7 refused"))));
    let harness = connect(admin(), &commands, &course_queries()).await;

    let result = harness
        .client
        .call_tool(call(
            "create_course",
            json!({ "id": COURSE_ID, "name": "Rust", "duration": "10 hours", "author_id": AUTHOR_ID }),
        ))
        .await
        .expect("an internal failure is a tool result");

    assert!(is_error(&result));
    assert_eq!(text_of(&result), "INTERNAL: internal error");
    let logged: Vec<String> = events
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.contains("db-7"))
        .cloned()
        .collect();
    assert_eq!(logged.len(), 1, "logged lines: {logged:?}");
    assert!(logged[0].starts_with("ERROR "), "{}", logged[0]);
}

#[tokio::test]
async fn malformed_arguments_fail_before_any_command_or_query_runs() {
    let cases = [
        (
            "create_course",
            json!({ "id": COURSE_ID, "name": 42, "duration": "10 hours", "author_id": AUTHOR_ID }),
        ),
        ("get_course", json!({})),
        ("list_courses", json!({ "first": "twenty" })),
    ];
    for (name, arguments) in cases {
        let commands = accepting_commands();
        let queries = course_queries();
        let harness = connect(admin(), &commands, &queries).await;

        let result = harness
            .client
            .call_tool(call(name, arguments))
            .await
            .expect("malformed input is a tool result, not a protocol error");

        assert!(is_error(&result), "{name}: not flagged as an error");
        assert!(
            text_of(&result).starts_with("failed to deserialize parameters"),
            "{name}: {}",
            text_of(&result)
        );
        assert_eq!(commands.log.len(), 0, "{name} reached the command bus");
        assert_eq!(queries.log.len(), 0, "{name} reached the query bus");
    }
}

#[tokio::test]
async fn sequential_requests_share_no_state_and_carry_no_session() {
    let commands = accepting_commands();
    let queries = course_queries();
    let first = connect(admin(), &commands, &queries).await;
    let second = connect(Context::anonymous(), &commands, &queries).await;

    first
        .client
        .call_tool(call("register_author", json!({ "id": AUTHOR_ID, "name": "Ada" })))
        .await
        .expect("a success is a tool result");
    second
        .client
        .call_tool(call("register_author", json!({ "id": AUTHOR_ID, "name": "Grace" })))
        .await
        .expect("a success is a tool result");

    assert_eq!(
        commands.log.seen(),
        [
            ("command.registering.author", admin_principal()),
            ("command.registering.author", None),
        ]
    );
    for harness in [&first, &second] {
        let session_ids = harness.session_ids.lock().unwrap();
        assert!(!session_ids.is_empty());
        assert!(session_ids.iter().all(Option::is_none), "{session_ids:?}");
    }
}

#[tokio::test]
async fn a_tools_call_without_a_prior_initialize_is_answered_by_any_instance() {
    let commands = accepting_commands();
    let handler = create_mcp_handler(McpDeps {
        commands: commands.clone(),
        queries: course_queries(),
    });
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "register_author",
            "arguments": { "id": AUTHOR_ID, "name": "Ada" },
        },
    });
    let request = Request::post(URL)
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("request builds");

    let response = handler(request, admin()).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().get("mcp-session-id").is_none());
    let answer: Value = serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(answer["id"], json!(1));
    assert_eq!(answer["result"]["structuredContent"], json!({ "id": AUTHOR_ID }));
    assert_eq!(commands.log.len(), 1);
}
