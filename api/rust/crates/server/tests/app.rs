//! The HTTP surface over the real GraphQL handler: routes, authentication, the principal, logging and recovery.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::{Next, from_fn};
use axum::response::Response;
use futures_util::future::BoxFuture;
use kit::{Context, Principal};
use server::{McpHandler, RouterLayer};
use support::*;
use tracing::instrument::WithSubscriber;

fn mcp_echo() -> McpHandler {
    Arc::new(|_request: Request, ctx: Context| -> BoxFuture<'static, Response> {
        let subject = ctx
            .principal
            .map_or_else(|| "anonymous".to_owned(), |principal| principal.subject);
        Box::pin(async move { Response::new(axum::body::Body::from(subject)) })
    })
}

async fn explode(_request: Request, _next: Next) -> Response {
    panic!("database password hunter2")
}

async fn tag(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert("x-layer", HeaderValue::from_static("on"));
    response
}

#[tokio::test]
async fn health_is_public_and_answers_ok_even_with_a_bad_token() {
    let app = app(false, None, Vec::new());
    let request = Request::builder()
        .uri("/health")
        .header("authorization", "Bearer not-a-token")
        .body(axum::body::Body::empty())
        .unwrap();

    let (status, _, body) = call(&app.router, request).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, r#"{"status":"ok"}"#);
}

#[tokio::test]
async fn an_unknown_route_is_404() {
    let app = app(false, None, Vec::new());

    let (status, _, _) = call(&app.router, get("/nope")).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn plausible_rest_paths_are_404() {
    let cases = [
        ("/courses", "GET"),
        ("/courses", "POST"),
        ("/courses/1", "GET"),
        ("/courses/1", "PUT"),
        ("/courses/1", "DELETE"),
        ("/api/courses", "GET"),
        ("/api/v1/courses", "GET"),
        ("/authors", "GET"),
        ("/authors", "POST"),
    ];
    let app = app(false, None, Vec::new());
    for (path, method) in cases {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(axum::body::Body::empty())
            .unwrap();
        let (status, _, _) = call(&app.router, request).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
}

#[tokio::test]
async fn mcp_is_404_without_a_handler() {
    let app = app(false, None, Vec::new());

    let (status, _, _) = call(&app.router, get("/mcp")).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn mcp_is_routed_to_the_handler_with_the_callers_context() {
    let app = app(false, Some(mcp_echo()), Vec::new());

    let (_, _, anonymous) = call(&app.router, get("/mcp")).await;
    let (status, _, authenticated) = call(
        &app.router,
        Request::builder()
            .uri("/mcp")
            .header("authorization", format!("Bearer {GOOD_TOKEN}"))
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(anonymous, "anonymous");
    assert_eq!(authenticated, AUTHOR_ID);
}

#[tokio::test]
async fn the_playground_is_served_only_in_the_local_env() {
    let local = app(true, None, Vec::new());
    let production = app(false, None, Vec::new());

    let (status, _, html) = call(&local.router, get("/playground")).await;
    let (missing, _, _) = call(&production.router, get("/playground")).await;

    assert_eq!(status, StatusCode::OK);
    assert!(html.to_lowercase().contains("graphiql"));
    assert_eq!(missing, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_bad_token_is_401_with_the_challenge_and_no_body_and_never_reaches_graphql() {
    let cases = ["Bearer not-a-token", "Bearer expired", "Basic dXNlcjpwYXNz", "Bearer "];
    for authorization in cases {
        let app = app(false, None, Vec::new());

        let (status, headers, body) = call(&app.router, post_graphql(Some(authorization), create_course_body())).await;

        assert_eq!(status, StatusCode::UNAUTHORIZED, "{authorization}");
        assert_eq!(
            headers["www-authenticate"], r#"Bearer error="invalid_token""#,
            "{authorization}"
        );
        assert_eq!(body, "", "{authorization}");
        assert!(app.seen.lock().unwrap().is_empty(), "{authorization}");
    }
}

#[tokio::test]
async fn a_request_without_a_token_reaches_graphql_as_an_anonymous_caller() {
    let app = app(false, None, Vec::new());

    let (status, _, _) = call(&app.router, post_graphql(None, create_course_body())).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(*app.seen.lock().unwrap(), vec![None]);
}

#[tokio::test]
async fn the_verified_principal_reaches_the_command_bus() {
    let app = app(false, None, Vec::new());
    let authorization = format!("Bearer {GOOD_TOKEN}");

    let (status, _, _) = call(&app.router, post_graphql(Some(&authorization), create_course_body())).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        *app.seen.lock().unwrap(),
        vec![Some(Principal {
            subject: AUTHOR_ID.to_owned(),
            roles: vec!["author".to_owned()],
        })]
    );
}

#[tokio::test]
async fn a_body_over_one_mebibyte_is_refused_with_413() {
    let app = app(false, None, Vec::new());
    let padding = "x".repeat(1024 * 1024);
    let body = format!("{{\"query\":\"{{ __typename }}\",\"padding\":\"{padding}\"}}");

    let (status, _, _) = call(&app.router, post_graphql(None, body)).await;

    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(app.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_panic_answers_a_generic_500_and_logs_its_cause_once() {
    let layers: Vec<RouterLayer> = vec![Box::new(|router: Router| router.layer(from_fn(explode)))];
    let app = app(false, None, layers);
    let logs = Captured::default();

    let (status, _, body) = call(&app.router, get("/health"))
        .with_subscriber(logs.subscriber())
        .await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body, r#"{"error":"internal error"}"#);
    assert_eq!(logs.text().matches("request panicked").count(), 1);
}

#[tokio::test]
async fn one_log_line_per_request_carries_method_path_status_and_duration_but_no_headers() {
    let app = app(false, None, Vec::new());
    let logs = Captured::default();
    let request = Request::builder()
        .uri("/health")
        .header("x-secret", "abc-secret")
        .body(axum::body::Body::empty())
        .unwrap();

    call(&app.router, request).with_subscriber(logs.subscriber()).await;

    let text = logs.text();
    assert_eq!(text.matches("http request").count(), 1, "{text}");
    for expected in ["method=GET", "path=\"/health\"", "status=200", "duration_ms="] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
    assert!(!text.contains("abc-secret"));
}

#[tokio::test]
async fn the_caller_layers_wrap_the_router() {
    let layers: Vec<RouterLayer> = vec![Box::new(|router: Router| router.layer(from_fn(tag)))];
    let app = app(false, None, layers);

    let (_, headers, _) = call(&app.router, get("/health")).await;

    assert_eq!(headers["x-layer"], "on");
}
