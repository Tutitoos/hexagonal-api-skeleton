//! End to end through the real composition root: HTTP -> JWT -> GraphQL -> buses -> PostgreSQL -> outbox -> relay.
//! Needs Docker; skipped when `SHORT` is set.

#![allow(clippy::unwrap_used, clippy::expect_used)] // an integration test file is not `cfg(test)` code

use std::collections::HashMap;

use api::bootstrap::start;
use api::config::Config;
use serde_json::{Value, json};
use testcontainers::ImageExt;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;

const SECRET: &str = "0123456789abcdef0123456789abcdef";
const ADMIN: &str = "11111111-1111-4111-8111-111111111111";
const AUTHOR: &str = "22222222-2222-4222-8222-222222222222";
const COURSE: &str = "33333333-3333-4333-8333-333333333333";

async fn gql(client: &reqwest::Client, base: &str, query: &str, token: Option<&str>) -> Value {
    let mut request = client
        .post(format!("{base}/graphql"))
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let body = request
        .body(json!({ "query": query }).to_string())
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn the_real_application_serves_graphql_over_postgres() {
    if std::env::var_os("SHORT").is_some() {
        return;
    }
    let container = Postgres::default().with_tag("17-alpine").start().await.unwrap();
    let url = format!(
        "postgres://postgres:postgres@{}:{}/postgres",
        container.get_host().await.unwrap(),
        container.get_host_port_ipv4(5432).await.unwrap()
    );
    let vars: HashMap<String, String> = [
        ("APP_ENV", "production"),
        ("APP_HOST", "127.0.0.1"),
        ("APP_PORT", "0"),
        ("APP_DBURL", url.as_str()),
        ("APP_DBMIGRATE", "true"),
        (
            "APP_MIGRATIONSDIR",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../sql/migrations"),
        ),
        ("APP_JWTSECRET", SECRET),
        ("APP_MCPENABLED", "true"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    let config = Config::from_map(&vars).unwrap();
    let running = start(&config).await.unwrap();
    let base = running.url.clone();
    let client = reqwest::Client::new();

    let admin = auth::JwtService::new(SECRET.as_bytes(), &config.jwt_issuer, &config.jwt_audience)
        .unwrap()
        .sign(ADMIN, &["admin"], 3600)
        .unwrap();

    let registered = gql(
        &client,
        &base,
        &format!(r#"mutation {{ registerAuthor(input: {{id: "{AUTHOR}", name: "Ada"}}) {{ id }} }}"#),
        Some(&admin),
    )
    .await;
    assert!(registered.get("errors").is_none(), "{registered}");
    let created = gql(
        &client,
        &base,
        &format!(r#"mutation {{ createCourse(input: {{id: "{COURSE}", name: "Hexagonal", duration: "2h", authorId: "{AUTHOR}"}}) {{ id }} }}"#),
        Some(&admin),
    )
    .await;
    assert!(created.get("errors").is_none(), "{created}");
    let read = gql(
        &client,
        &base,
        &format!(r#"{{ course(id: "{COURSE}") {{ id name author {{ name }} }} }}"#),
        Some(&admin),
    )
    .await;
    assert_eq!(
        read["data"]["course"],
        json!({"id": COURSE, "name": "Hexagonal", "author": {"name": "Ada"}})
    );

    let anonymous = gql(&client, &base, "{ courses { nodes { id } } }", None).await;
    assert_eq!(anonymous["errors"][0]["extensions"]["code"], "UNAUTHENTICATED");
    let bad = client
        .post(format!("{base}/graphql"))
        .bearer_auth("nope")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 401);

    // Production by default: no introspection data, no playground.
    let introspection = gql(&client, &base, "{ __schema { types { name } } }", Some(&admin)).await;
    assert!(introspection["data"]["__schema"].is_null(), "{introspection}");
    assert_eq!(
        client.get(format!("{base}/playground")).send().await.unwrap().status(),
        404
    );

    // MCP exists only because it was enabled, behind the same JWT; no REST business routes.
    let mcp = client
        .post(format!("{base}/mcp"))
        .bearer_auth("nope")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(mcp.status(), 401);
    assert_eq!(
        client.get(format!("{base}/api/courses")).send().await.unwrap().status(),
        404
    );

    running.shutdown().await;
}
