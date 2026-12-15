//! One trace per request: HTTP -> GraphQL -> bus, with the outcome, route and privacy rules checked on the recorded
//! spans and samples.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use async_graphql::{
    EmptySubscription, Error as GqlError, ErrorExtensions as _, Object, Request as GqlRequest, Schema,
};
use async_trait::async_trait;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use bus::{InMemoryCommandBus, InMemoryQueryBus};
use domain::DomainError;
use errcode::{code_of, public_message};
use kit::{BoxError, Command, CommandBusExt as _, CommandHandler, Context, Query, QueryBusExt as _, QueryHandler};
use opentelemetry::trace::{SpanId, SpanKind, Status, TraceId};
use opentelemetry_sdk::trace::SpanData;
use serde_json::json;
use telemetry::testing::TelemetryRecorder;
use telemetry::{GraphqlTelemetry, HttpTelemetryLayer, InstrumentedCommandBus, InstrumentedQueryBus, Telemetry};
use tower::ServiceExt as _;

const SECRET: &str = "SECRET-7f3c9a";
const TRACE_ID: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const PARENT_SPAN_ID: &str = "00f067aa0ba902b7";

struct FindCourse {
    id: String,
}

impl Query<String> for FindCourse {
    const TYPE: &'static str = "find_course";
}

struct CreateCourse {
    name: String,
}

impl Command for CreateCourse {
    const TYPE: &'static str = "create_course";
}

struct Courses;

#[async_trait]
impl QueryHandler<FindCourse, String> for Courses {
    async fn handle(&self, _ctx: &Context, query: FindCourse) -> Result<String, BoxError> {
        if query.id == "missing" {
            return Err(Box::new(DomainError::CourseNotFound));
        }
        Ok("Algebra".to_owned())
    }
}

#[async_trait]
impl CommandHandler<CreateCourse> for Courses {
    async fn handle(&self, _ctx: &Context, command: CreateCourse) -> Result<(), BoxError> {
        if command.name == "explode" {
            return Err(Box::new(std::io::Error::other("disk on fire")));
        }
        Ok(())
    }
}

/// The application buses as the GraphQL resolvers see them.
struct Buses {
    queries: InstrumentedQueryBus<InMemoryQueryBus>,
    commands: InstrumentedCommandBus<InMemoryCommandBus>,
}

struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn course(&self, ctx: &async_graphql::Context<'_>, id: String) -> async_graphql::Result<String> {
        let buses = ctx.data::<Arc<Buses>>()?;
        buses
            .queries
            .ask(&Context::anonymous(), FindCourse { id })
            .await
            .map_err(|error| presented(&error))
    }
}

struct MutationRoot;

#[Object]
impl MutationRoot {
    async fn create_course(&self, ctx: &async_graphql::Context<'_>, name: String) -> async_graphql::Result<bool> {
        let buses = ctx.data::<Arc<Buses>>()?;
        buses
            .commands
            .dispatch(&Context::anonymous(), CreateCourse { name })
            .await
            .map_err(|error| presented(&error))?;
        Ok(true)
    }
}

/// The presenter's mapping: a client sees a stable code and a safe message, never a raw error.
fn presented(error: &BoxError) -> GqlError {
    let code = code_of(error.as_ref());
    GqlError::new(public_message(error.as_ref())).extend_with(|_, values| values.set("code", code.as_str()))
}

type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

fn schema(telemetry: &Telemetry) -> AppSchema {
    let mut queries = InMemoryQueryBus::default();
    queries.register::<FindCourse, String, _>(Courses).expect("registered");
    let mut commands = InMemoryCommandBus::default();
    commands.register::<CreateCourse, _>(Courses).expect("registered");
    let buses = Buses {
        queries: InstrumentedQueryBus::new(queries, telemetry),
        commands: InstrumentedCommandBus::new(commands, telemetry),
    };
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .extension(GraphqlTelemetry::new(telemetry))
        .data(Arc::new(buses))
        .finish()
}

async fn graphql(State(schema): State<AppSchema>, Json(request): Json<GqlRequest>) -> Json<async_graphql::Response> {
    Json(schema.execute(request).await)
}

fn app(telemetry: &Telemetry) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/items/{id}", get(|| async { "item" }))
        .route("/boom", get(|| async { StatusCode::INTERNAL_SERVER_ERROR }))
        .route("/graphql", post(graphql))
        .layer(HttpTelemetryLayer::new(telemetry))
        .with_state(schema(telemetry))
}

async fn send(app: Router, request: Request<Body>) -> StatusCode {
    app.oneshot(request).await.expect("infallible").status()
}

fn graphql_request(query: &str, variables: serde_json::Value, traceparent: Option<&str>) -> Request<Body> {
    let mut body = serde_json::Map::new();
    body.insert("query".to_owned(), json!(query));
    body.insert("variables".to_owned(), variables);
    let mut builder = Request::builder()
        .method("POST")
        .uri("/graphql")
        .header("content-type", "application/json");
    if let Some(traceparent) = traceparent {
        builder = builder.header("traceparent", traceparent);
    }
    builder
        .body(Body::from(serde_json::Value::Object(body).to_string()))
        .expect("request")
}

fn named(recorder: &TelemetryRecorder, name: &str) -> SpanData {
    recorder
        .spans()
        .into_iter()
        .find(|span| span.name == name)
        .unwrap_or_else(|| panic!("no span named {name:?}"))
}

fn server_span(recorder: &TelemetryRecorder) -> SpanData {
    recorder
        .spans()
        .into_iter()
        .find(|span| span.span_kind == SpanKind::Server)
        .expect("an HTTP server span")
}

fn attribute(span: &SpanData, key: &str) -> Option<String> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key.as_str() == key)
        .map(|attribute| attribute.value.as_str().into_owned())
}

#[tokio::test]
async fn an_incoming_traceparent_is_continued_and_one_trace_covers_http_graphql_and_the_bus() {
    let recorder = TelemetryRecorder::new();
    let traceparent = format!("00-{TRACE_ID}-{PARENT_SPAN_ID}-01");

    let status = send(
        app(recorder.telemetry()),
        graphql_request(r#"{ course(id: "c-1") }"#, json!({}), Some(&traceparent)),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    let http = server_span(&recorder);
    let graphql = named(&recorder, "graphql query course");
    let bus = named(&recorder, "app.query find_course");
    let trace = TraceId::from_hex(TRACE_ID).expect("valid trace id");
    assert_eq!(http.span_context.trace_id(), trace);
    assert_eq!(graphql.span_context.trace_id(), trace);
    assert_eq!(bus.span_context.trace_id(), trace);
    assert_eq!(
        http.parent_span_id,
        SpanId::from_hex(PARENT_SPAN_ID).expect("valid span id")
    );
    assert_eq!(graphql.parent_span_id, http.span_context.span_id());
    assert_eq!(bus.parent_span_id, graphql.span_context.span_id());
}

#[tokio::test]
async fn a_request_without_traceparent_starts_its_own_trace() {
    let recorder = TelemetryRecorder::new();

    send(
        app(recorder.telemetry()),
        graphql_request(r#"{ course(id: "c-1") }"#, json!({}), None),
    )
    .await;

    let http = server_span(&recorder);
    assert_eq!(http.parent_span_id, SpanId::INVALID);
    assert_eq!(
        named(&recorder, "app.query find_course").span_context.trace_id(),
        http.span_context.trace_id()
    );
}

#[tokio::test]
async fn the_health_probe_is_not_traced() {
    let recorder = TelemetryRecorder::new();

    let status = send(
        app(recorder.telemetry()),
        Request::get("/health").body(Body::empty()).expect("request"),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert!(recorder.spans().is_empty());
}

#[tokio::test]
async fn the_http_span_is_labelled_with_the_route_pattern_never_the_raw_path() {
    let recorder = TelemetryRecorder::new();

    send(
        app(recorder.telemetry()),
        Request::get("/items/42").body(Body::empty()).expect("request"),
    )
    .await;

    let http = server_span(&recorder);
    assert_eq!(attribute(&http, "http.route").as_deref(), Some("/items/{id}"));
    assert!(!format!("{:?}", http.attributes).contains("42"));
}

#[tokio::test]
async fn a_business_error_is_the_graphql_outcome_and_fails_no_span() {
    let recorder = TelemetryRecorder::new();

    send(
        app(recorder.telemetry()),
        graphql_request(r#"{ course(id: "missing") }"#, json!({}), None),
    )
    .await;

    let graphql = named(&recorder, "graphql query course");
    assert_eq!(attribute(&graphql, "app.outcome").as_deref(), Some("not_found"));
    assert_eq!(graphql.status, Status::Unset);
    assert_eq!(named(&recorder, "app.query find_course").status, Status::Unset);
    assert_ne!(server_span(&recorder).status, Status::error("internal error"));
}

#[tokio::test]
async fn an_internal_error_fails_the_graphql_span() {
    let recorder = TelemetryRecorder::new();

    send(
        app(recorder.telemetry()),
        graphql_request(r#"mutation { createCourse(name: "explode") }"#, json!({}), None),
    )
    .await;

    let graphql = named(&recorder, "graphql mutation createCourse");
    assert_eq!(attribute(&graphql, "app.outcome").as_deref(), Some("internal"));
    assert_eq!(graphql.status, Status::error("internal error"));
    assert_eq!(
        named(&recorder, "app.command create_course").status,
        Status::error("internal error")
    );
}

#[tokio::test]
async fn a_server_error_response_fails_the_http_span() {
    let recorder = TelemetryRecorder::new();

    let status = send(
        app(recorder.telemetry()),
        Request::get("/boom").body(Body::empty()).expect("request"),
    )
    .await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(server_span(&recorder).status, Status::error(""));
}

#[tokio::test]
async fn no_secret_from_the_document_or_the_variables_reaches_a_span_attribute_or_a_metric_label() {
    let recorder = TelemetryRecorder::new();
    let router = app(recorder.telemetry());

    send(
        router.clone(),
        graphql_request(
            &format!(r#"mutation ClientChosenName {{ createCourse(name: "{SECRET}") }}"#),
            json!({}),
            None,
        ),
    )
    .await;
    send(
        router,
        graphql_request(
            "query Course($id: String!) { course(id: $id) }",
            json!({ "id": SECRET }),
            None,
        ),
    )
    .await;

    let span_text: String = recorder
        .spans()
        .iter()
        .map(|span| format!("{:?}", span.attributes))
        .collect();
    let metric_text = format!(
        "{:?}{:?}",
        recorder.histogram("graphql.server.operation.duration"),
        recorder.histogram("app.command.duration"),
    );
    assert!(!span_text.contains(SECRET));
    assert!(!metric_text.contains(SECRET));
}

#[tokio::test]
async fn metric_labels_are_only_type_root_field_and_outcome_and_never_the_client_operation_name() {
    let recorder = TelemetryRecorder::new();

    send(
        app(recorder.telemetry()),
        graphql_request(
            r#"mutation ClientChosenName { createCourse(name: "ok") }"#,
            json!({}),
            None,
        ),
    )
    .await;

    let [point] = recorder
        .histogram("graphql.server.operation.duration")
        .try_into()
        .expect("one series");
    let mut keys: Vec<String> = point
        .attributes
        .iter()
        .map(|attribute| attribute.key.as_str().to_owned())
        .collect();
    keys.sort();
    assert_eq!(keys, ["app.outcome", "graphql.operation.type", "graphql.root_field"]);
    assert!(!format!("{:?}", point.attributes).contains("ClientChosenName"));
    assert_eq!(
        attribute(
            &named(&recorder, "graphql mutation createCourse"),
            "graphql.operation.name"
        )
        .as_deref(),
        Some("ClientChosenName"),
    );
}
