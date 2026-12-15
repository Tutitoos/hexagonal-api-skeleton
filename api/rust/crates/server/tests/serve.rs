//! The serve loop over a real socket on port 0: it answers, binds IPv6 literals, and drains in-flight requests on shutdown.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use axum::response::Response;
use futures_util::future::BoxFuture;
use kit::Context;
use server::{McpHandler, ServeOptions, serve};
use support::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Notify;

async fn raw_get(address: &str, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8(raw).unwrap();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = text.split("\r\n\r\n").nth(1).unwrap_or_default().to_owned();
    (status, body)
}

fn options(host: &str) -> ServeOptions {
    ServeOptions {
        host: host.to_owned(),
        port: 0,
        shutdown_timeout: Duration::from_secs(5),
    }
}

#[tokio::test]
async fn serve_binds_answers_health_and_shuts_down() {
    let app = app(false, None, Vec::new());
    let server = serve(app.router, options("127.0.0.1")).await.unwrap();
    let address = server.url.trim_start_matches("http://").to_owned();

    let (status, body) = raw_get(&address, "/health").await;
    server.shutdown().await;

    assert_eq!(status, 200);
    assert_eq!(body, r#"{"status":"ok"}"#);
    assert!(TcpStream::connect(&address).await.is_err());
}

#[tokio::test]
async fn serve_brackets_an_ipv6_address_in_the_url() {
    let app = app(false, None, Vec::new());
    let server = serve(app.router, options("::1")).await.unwrap();
    let address = server.url.trim_start_matches("http://").to_owned();

    let (status, _) = raw_get(&address, "/health").await;
    let url = server.url.clone();
    server.shutdown().await;

    assert!(url.starts_with("http://[::1]:"), "{url}");
    assert_eq!(status, 200);
}

#[tokio::test]
async fn shutdown_lets_an_in_flight_request_finish() {
    let started = Arc::new(Notify::new());
    let entered = Arc::clone(&started);
    let slow: McpHandler = Arc::new(
        move |_request: Request, _ctx: Context| -> BoxFuture<'static, Response> {
            let entered = Arc::clone(&entered);
            Box::pin(async move {
                entered.notify_one();
                tokio::time::sleep(Duration::from_millis(200)).await;
                Response::new(axum::body::Body::from("done"))
            })
        },
    );
    let app = app(false, Some(slow), Vec::new());
    let server = serve(app.router, options("127.0.0.1")).await.unwrap();
    let address = server.url.trim_start_matches("http://").to_owned();

    let in_flight = tokio::spawn(async move { raw_get(&address, "/mcp").await });
    started.notified().await;
    server.shutdown().await;
    let (status, body) = in_flight.await.unwrap();

    assert_eq!(status, 200);
    assert_eq!(body, "done");
}
