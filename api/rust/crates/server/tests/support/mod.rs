//! Fakes and helpers shared by the server tests. The command handler records the principal it was dispatched with.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use application::creating::CreateCourseCommand;
use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use bus::{InMemoryCommandBus, InMemoryQueryBus};
use graphql::{GraphqlConfig, create_handler};
use kit::{BoxError, CommandHandler, Context, Principal};
use server::{AppDeps, InvalidToken, McpHandler, RouterLayer, TokenVerifier, create_app};
use tower::ServiceExt;
use tracing_subscriber::fmt::MakeWriter;

pub const AUTHOR_ID: &str = "11111111-1111-4111-8111-111111111111";
pub const COURSE_ID: &str = "33333333-3333-4333-8333-333333333333";
pub const GOOD_TOKEN: &str = "good";

/// Accepts exactly one token, for the author. Every other token is invalid or expired.
pub struct Tokens;

impl TokenVerifier for Tokens {
    fn verify(&self, token: &str) -> Result<Principal, InvalidToken> {
        match token {
            GOOD_TOKEN => Ok(Principal {
                subject: AUTHOR_ID.to_owned(),
                roles: vec!["author".to_owned()],
            }),
            _ => Err(InvalidToken),
        }
    }
}

/// The principal each dispatched command arrived with; `None` for an anonymous caller.
pub type Seen = Arc<Mutex<Vec<Option<Principal>>>>;

struct Recorder(Seen);

#[async_trait]
impl CommandHandler<CreateCourseCommand> for Recorder {
    async fn handle(&self, ctx: &Context, _command: CreateCourseCommand) -> Result<(), BoxError> {
        self.0.lock().unwrap().push(ctx.principal.clone());
        Ok(())
    }
}

pub struct TestApp {
    pub router: Router,
    pub seen: Seen,
}

/// The real app over the real GraphQL handler, with a recording command bus.
pub fn app(local: bool, mcp: Option<McpHandler>, layers: Vec<RouterLayer>) -> TestApp {
    let seen: Seen = Arc::default();
    let mut commands = InMemoryCommandBus::default();
    commands
        .register::<CreateCourseCommand, _>(Recorder(Arc::clone(&seen)))
        .unwrap();
    let graphql = create_handler(GraphqlConfig::new(
        Arc::new(commands),
        Arc::new(InMemoryQueryBus::default()),
        local,
    ));
    let router = create_app(AppDeps {
        graphql,
        tokens: Arc::new(Tokens),
        mcp,
        layers,
        local,
    });
    TestApp { router, seen }
}

pub fn create_course_body() -> String {
    serde_json::json!({
        "query": "mutation($input: CreateCourseInput!) { createCourse(input: $input) { id } }",
        "variables": {"input": {"id": COURSE_ID, "name": "Intro", "duration": "10h", "authorId": AUTHOR_ID}},
    })
    .to_string()
}

/// A POST /graphql, optionally carrying an `Authorization` header.
pub fn post_graphql(authorization: Option<&str>, body: String) -> Request {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/graphql")
        .header("content-type", "application/json");
    if let Some(value) = authorization {
        builder = builder.header("authorization", value);
    }
    builder.body(Body::from(body)).unwrap()
}

pub fn get(path: &str) -> Request {
    Request::builder().uri(path).body(Body::empty()).unwrap()
}

/// Sends one request through the router, as the server would, and reads the whole response.
pub async fn call(router: &Router, request: Request) -> (StatusCode, HeaderMap, String) {
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, String::from_utf8(bytes.to_vec()).unwrap())
}

/// Collects the tracing output written while the subscriber is in scope.
#[derive(Clone, Default)]
pub struct Captured(pub Arc<Mutex<Vec<u8>>>);

impl Captured {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    pub fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + use<> {
        tracing_subscriber::fmt()
            .with_writer(self.clone())
            .with_ansi(false)
            .finish()
    }
}

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Captured {
        self.clone()
    }
}
