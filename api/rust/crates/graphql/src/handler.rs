//! The GraphQL HTTP handler: body limit, parse, execution under a timeout, and the response envelope.

use std::sync::Arc;
use std::time::Duration;

use async_graphql::dataloader::DataLoader;
use async_graphql::extensions::{Extension, ExtensionFactory};
use async_graphql::{Request as GraphqlRequest, Schema, ServerError};
use axum::Json;
use axum::body::to_bytes;
use axum::extract::Request as HttpRequest;
use axum::http::header::CONTENT_LENGTH;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use errcode::Code;
use futures_util::future::BoxFuture;
use kit::{CommandBus, Context as Caller, QueryBus};
use tracing::warn;

use crate::loader::AuthorLoader;
use crate::presenter::{Presenter, with_code};
use crate::schema::{Buses, GraphqlSchema, MutationRoot, QueryRoot};

/// Answers one GraphQL HTTP request for a caller the server already authenticated.
pub type GraphqlHandler = Arc<dyn Fn(HttpRequest, Caller) -> BoxFuture<'static, Response> + Send + Sync>;

/// Everything the handler is built from. `GraphqlConfig::new` carries the defaults.
pub struct GraphqlConfig {
    pub commands: Arc<dyn CommandBus>,
    pub queries: Arc<dyn QueryBus>,
    /// Only the local env serves introspection and field suggestions.
    pub local: bool,
    /// Deepest field nesting a query may reach.
    pub max_depth: usize,
    /// Most fields a query may execute.
    pub max_complexity: usize,
    /// Largest accepted request body, in bytes.
    pub max_body_bytes: usize,
    pub request_timeout: Duration,
    /// Extra async-graphql extensions, e.g. telemetry, added by the composition root.
    pub extensions: Vec<Arc<dyn ExtensionFactory>>,
}

impl GraphqlConfig {
    #[must_use]
    pub fn new(commands: Arc<dyn CommandBus>, queries: Arc<dyn QueryBus>, local: bool) -> Self {
        Self {
            commands,
            queries,
            local,
            max_depth: 8,
            max_complexity: 300,
            max_body_bytes: 1024 * 1024,
            request_timeout: Duration::from_secs(10),
            extensions: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct Limits {
    body_bytes: usize,
    timeout: Duration,
}

/// Lets the config keep shared factories while async-graphql takes its own.
struct Shared(Arc<dyn ExtensionFactory>);

impl ExtensionFactory for Shared {
    fn create(&self) -> Arc<dyn Extension> {
        self.0.create()
    }
}

#[must_use]
pub fn create_handler(config: GraphqlConfig) -> GraphqlHandler {
    let buses = Buses {
        commands: Arc::clone(&config.commands),
        queries: Arc::clone(&config.queries),
    };
    let schema = build_schema(&config, buses);
    let queries = config.queries;
    let limits = Limits {
        body_bytes: config.max_body_bytes,
        timeout: config.request_timeout,
    };
    Arc::new(
        move |request: HttpRequest, caller: Caller| -> BoxFuture<'static, Response> {
            let schema = schema.clone();
            let queries = Arc::clone(&queries);
            Box::pin(async move { answer(schema, queries, limits, request, caller).await })
        },
    )
}

/// The `GraphiQL` page for `endpoint`. The composition root serves it only in the local env.
#[must_use]
pub fn graphiql_page(endpoint: &str) -> String {
    async_graphql::http::graphiql_source(endpoint, None)
}

fn build_schema(config: &GraphqlConfig, buses: Buses) -> GraphqlSchema {
    let mut builder = Schema::build(QueryRoot, MutationRoot, async_graphql::EmptySubscription)
        .data(buses)
        .limit_depth(config.max_depth)
        .limit_complexity(config.max_complexity);
    if !config.local {
        builder = builder.disable_introspection().disable_suggestions();
    }
    for factory in &config.extensions {
        builder = builder.extension(Shared(Arc::clone(factory)));
    }
    builder.extension(Presenter).finish()
}

async fn answer(
    schema: GraphqlSchema,
    queries: Arc<dyn QueryBus>,
    limits: Limits,
    request: HttpRequest,
    caller: Caller,
) -> Response {
    if declared_length(request.headers()).is_some_and(|length| length > limits.body_bytes) {
        return failure(
            StatusCode::PAYLOAD_TOO_LARGE,
            Code::BadUserInput,
            "request body is too large",
        );
    }
    // Any read failure here is past the limit or a client that went away mid-body: nothing is parsed.
    let Ok(body) = to_bytes(request.into_body(), limits.body_bytes).await else {
        return failure(
            StatusCode::PAYLOAD_TOO_LARGE,
            Code::BadUserInput,
            "request body is too large",
        );
    };
    let Ok(graphql_request) = serde_json::from_slice::<GraphqlRequest>(&body) else {
        return failure(
            StatusCode::BAD_REQUEST,
            Code::BadUserInput,
            "request body is not a GraphQL request",
        );
    };
    let graphql_request =
        graphql_request
            .data(caller.clone())
            .data(DataLoader::new(AuthorLoader::new(queries, caller), |batch| {
                tokio::spawn(batch);
            }));
    let Ok(response) = tokio::time::timeout(limits.timeout, schema.execute(graphql_request)).await else {
        warn!(timeout_ms = limits.timeout.as_millis(), "graphql request timed out");
        return failure(StatusCode::GATEWAY_TIMEOUT, Code::Internal, "internal error");
    };
    (StatusCode::OK, Json(response)).into_response()
}

fn declared_length(headers: &HeaderMap) -> Option<usize> {
    headers.get(CONTENT_LENGTH)?.to_str().ok()?.parse().ok()
}

fn failure(status: StatusCode, code: Code, message: &str) -> Response {
    let mut error = ServerError::new(message, None);
    with_code(&mut error, code);
    (status, Json(async_graphql::Response::from_errors(vec![error]))).into_response()
}
