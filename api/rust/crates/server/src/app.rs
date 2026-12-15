//! The HTTP surface: /health, /graphql, optional /mcp and, in the local env only, /playground. There are no REST business
//! routes.

use std::any::Any;
use std::sync::Arc;

use axum::extract::{Extension, Request};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::Html;
use axum::routing::{MethodRouter, any, get, post};
use axum::{Json, Router};
use graphql::GraphqlHandler;
use kit::Context as Caller;
use serde_json::json;
use tower_http::catch_panic::CatchPanicLayer;

use crate::auth::{TokenVerifier, authenticate};
use crate::mcp::McpHandler;
use crate::middleware::{logging, recovery};

/// A layer the composition root adds around the router, e.g. telemetry. It runs before logging.
pub type RouterLayer = Box<dyn FnOnce(Router) -> Router + Send>;

pub struct AppDeps {
    pub graphql: GraphqlHandler,
    pub tokens: Arc<dyn TokenVerifier>,
    /// Mounted at /mcp only when given.
    pub mcp: Option<McpHandler>,
    pub layers: Vec<RouterLayer>,
    /// Only the local env serves the playground.
    pub local: bool,
}

pub fn create_app(deps: AppDeps) -> Router {
    let AppDeps {
        graphql,
        tokens,
        mcp,
        layers,
        local,
    } = deps;

    let mut protected = Router::new().route("/graphql", post(graphql_route(graphql)));
    if let Some(mcp) = mcp {
        protected = protected.route("/mcp", any(mcp_route(mcp)));
    }
    let mut app = Router::new()
        .route("/health", get(health))
        .merge(protected.route_layer(from_fn_with_state(tokens, authenticate)));
    if local {
        let page = Arc::new(graphql::graphiql_page("/graphql"));
        app = app.route(
            "/playground",
            get(move || {
                let page = Arc::clone(&page);
                async move { Html(page.as_str().to_owned()) }
            }),
        );
    }

    let mut app = app.layer(from_fn(logging));
    for wrap in layers {
        app = wrap(app);
    }
    app.layer(CatchPanicLayer::custom(|panic: Box<dyn Any + Send>| {
        recovery(panic.as_ref())
    }))
}

fn graphql_route(graphql: GraphqlHandler) -> MethodRouter {
    post(move |Extension(caller): Extension<Caller>, request: Request| {
        let answer = Arc::clone(&graphql);
        async move { answer(request, caller).await }
    })
}

fn mcp_route(mcp: McpHandler) -> MethodRouter {
    any(move |Extension(caller): Extension<Caller>, request: Request| {
        let answer = Arc::clone(&mcp);
        async move { answer(request, caller).await }
    })
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({"status": "ok"}))
}
