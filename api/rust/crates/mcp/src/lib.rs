//! The MCP primary adapter: four tools, each one command or query sent through the buses with the request `Context`.
//!
//! Public surface:
//! - `McpDeps { commands: Arc<dyn CommandBus>, queries: Arc<dyn QueryBus> }`
//! - `McpHandler`: the function the server mounts at `/mcp`; it takes the HTTP request and the request `Context`
//! - `create_mcp_handler(McpDeps) -> McpHandler`
//!
//! Stateless: a rmcp service is built per request, so no session id exists and any instance answers any POST. A
//! business failure is a tool result with `isError`, never a protocol error. Malformed arguments are refused by rmcp
//! before a bus is touched.

mod tools;

use std::sync::Arc;

use axum::body::Body;
use futures_util::future::BoxFuture;
use http::{Request, Response};
use kit::{CommandBus, Context, QueryBus};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

use tools::McpTools;

/// Serves one MCP request for the authenticated principal carried by `Context`.
pub type McpHandler = Arc<dyn Fn(Request<Body>, Context) -> BoxFuture<'static, Response<Body>> + Send + Sync>;

pub struct McpDeps {
    pub commands: Arc<dyn CommandBus>,
    pub queries: Arc<dyn QueryBus>,
}

#[must_use]
pub fn create_mcp_handler(deps: McpDeps) -> McpHandler {
    let McpDeps { commands, queries } = deps;
    Arc::new(
        move |request: Request<Body>, ctx: Context| -> BoxFuture<'static, Response<Body>> {
            let service = service(Arc::clone(&commands), Arc::clone(&queries), ctx);
            Box::pin(async move {
                let (parts, body) = service.handle(request).await.into_parts();
                Response::from_parts(parts, Body::new(body))
            })
        },
    )
}

/// A service whose tools see `ctx`. Built per request: nothing outlives the request.
fn service(
    commands: Arc<dyn CommandBus>,
    queries: Arc<dyn QueryBus>,
    ctx: Context,
) -> StreamableHttpService<McpTools, NeverSessionManager> {
    StreamableHttpService::new(
        move || Ok(McpTools::new(commands.clone(), queries.clone(), ctx.clone())),
        Arc::new(NeverSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            // shortcut: Host and Origin checks are off as in the TS adapter; the bearer JWT is the gate. Enable an
            // allow-list when browsers can reach the endpoint directly.
            .disable_allowed_hosts()
            .disable_allowed_origins(),
    )
}
