//! The HTTP adapter: routes, authentication, request logging, panic recovery, and a serve loop with graceful shutdown.
//!
//! Public surface:
//! - `create_app(AppDeps) -> axum::Router`: `GET /health` (public), `POST /graphql`, `/mcp` only when `AppDeps::mcp` is
//!   set, and `GET /playground` only when `AppDeps::local` is set. There are no REST business routes.
//! - `AppDeps { graphql, tokens, mcp, layers, local }`; `RouterLayer` wraps the router, before logging
//! - `TokenVerifier::verify(&str) -> Result<kit::Principal, InvalidToken>`, `InvalidToken`
//! - `McpHandler = Arc<dyn Fn(axum::extract::Request, kit::Context) -> BoxFuture<'static, Response> + Send + Sync>`
//! - `serve(Router, ServeOptions { host, port, shutdown_timeout }) -> io::Result<RunningServer>`;
//!   `RunningServer { url }` and `RunningServer::shutdown(self)`

mod app;
mod auth;
mod mcp;
mod middleware;
mod serve;

pub use app::{AppDeps, RouterLayer, create_app};
pub use auth::{InvalidToken, TokenVerifier};
pub use mcp::McpHandler;
pub use serve::{RunningServer, ServeOptions, serve};
