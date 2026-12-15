//! The MCP entry point. The composition root injects it, so the server does not depend on the MCP crate.

use std::sync::Arc;

use axum::extract::Request;
use axum::response::Response;
use futures_util::future::BoxFuture;
use kit::Context;

pub type McpHandler = Arc<dyn Fn(Request, Context) -> BoxFuture<'static, Response> + Send + Sync>;
