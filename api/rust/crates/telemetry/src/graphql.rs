//! async-graphql extension: one span and one duration sample per query or mutation.
//!
//! Metric labels are the operation type, the root field and the outcome only. The document, the variables and the
//! client-chosen operation name never become labels; the operation name is a span attribute, nothing more.
//! shortcut: subscriptions are not timed and documents rejected by parse or validation never reach execute, so they are
//! not counted; upgrade when rejected documents need their own signal.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use async_graphql::extensions::{Extension, ExtensionContext, ExtensionFactory, NextExecute, NextParseQuery};
use async_graphql::parser::types::{ExecutableDocument, OperationType, Selection};
use async_graphql::{Response, ServerError, ServerResult, Value, Variables};
use async_trait::async_trait;
use opentelemetry::Context;
use opentelemetry::KeyValue;
use opentelemetry::metrics::Histogram;
use opentelemetry::trace::{FutureExt as _, SpanKind, TraceContextExt as _, Tracer as _};
use opentelemetry_sdk::trace::SdkTracer;

use crate::observe::{INTERNAL, OK, duration_histogram, finish, outcome_of_wire};
use crate::setup::Telemetry;

#[derive(Clone)]
pub struct GraphqlTelemetry {
    tracer: SdkTracer,
    duration: Histogram<f64>,
}

impl GraphqlTelemetry {
    #[must_use]
    pub fn new(telemetry: &Telemetry) -> Self {
        Self {
            tracer: telemetry.tracer().clone(),
            duration: duration_histogram(
                telemetry,
                "graphql.server.operation.duration",
                "Duration of GraphQL operations by type, root field and outcome.",
            ),
        }
    }
}

impl ExtensionFactory for GraphqlTelemetry {
    fn create(&self) -> Arc<dyn Extension> {
        Arc::new(RequestTelemetry {
            tracer: self.tracer.clone(),
            duration: self.duration.clone(),
            operations: OnceLock::new(),
        })
    }
}

/// The per-request state: the operations of the parsed document, filled in by `parse_query` and read by `execute`.
struct RequestTelemetry {
    tracer: SdkTracer,
    duration: Histogram<f64>,
    operations: OnceLock<Vec<Operation>>,
}

struct Operation {
    /// The client-chosen name; a span attribute only.
    name: Option<String>,
    kind: &'static str,
    root_field: String,
}

impl RequestTelemetry {
    fn operation(&self, operation_name: Option<&str>) -> Option<&Operation> {
        let operations = self.operations.get()?;
        match operation_name {
            Some(name) => operations
                .iter()
                .find(|operation| operation.name.as_deref() == Some(name)),
            None => match operations.as_slice() {
                [only] => Some(only),
                _ => None,
            },
        }
    }
}

#[async_trait]
impl Extension for RequestTelemetry {
    async fn parse_query(
        &self,
        ctx: &ExtensionContext<'_>,
        query: &str,
        variables: &Variables,
        next: NextParseQuery<'_>,
    ) -> ServerResult<ExecutableDocument> {
        let document = next.run(ctx, query, variables).await?;
        let operations = document
            .operations
            .iter()
            .filter_map(|(name, operation)| {
                let kind = match operation.node.ty {
                    OperationType::Query => "query",
                    OperationType::Mutation => "mutation",
                    OperationType::Subscription => return None,
                };
                let root_field =
                    operation
                        .node
                        .selection_set
                        .node
                        .items
                        .iter()
                        .find_map(|selection| match &selection.node {
                            Selection::Field(field) => Some(field.node.name.node.to_string()),
                            _ => None,
                        })?;
                Some(Operation {
                    name: name.map(ToString::to_string),
                    kind,
                    root_field,
                })
            })
            .collect();
        // The factory builds a fresh state per request, so the cell is empty here; a second parse cannot happen.
        let _ = self.operations.set(operations);
        Ok(document)
    }

    async fn execute(
        &self,
        ctx: &ExtensionContext<'_>,
        operation_name: Option<&str>,
        next: NextExecute<'_>,
    ) -> Response {
        let Some(operation) = self.operation(operation_name) else {
            return next.run(ctx, operation_name).await;
        };
        let mut attributes = vec![
            KeyValue::new("graphql.operation.type", operation.kind),
            KeyValue::new("graphql.root_field", operation.root_field.clone()),
        ];
        if let Some(name) = &operation.name {
            attributes.push(KeyValue::new("graphql.operation.name", name.clone()));
        }
        let parent = Context::current();
        let span = self
            .tracer
            .span_builder(format!("graphql {} {}", operation.kind, operation.root_field))
            .with_kind(SpanKind::Internal)
            .with_attributes(attributes)
            .start_with_context(&self.tracer, &parent);
        let cx = parent.with_span(span);

        let started = Instant::now();
        let response = next.run(ctx, operation_name).with_context(cx.clone()).await;
        let outcome = response.errors.first().map_or(OK, outcome_of_error);
        finish(&cx.span(), outcome);
        self.duration.record(
            started.elapsed().as_secs_f64(),
            &[
                KeyValue::new("graphql.operation.type", operation.kind),
                KeyValue::new("graphql.root_field", operation.root_field.clone()),
                KeyValue::new("app.outcome", outcome),
            ],
        );
        response
    }
}

/// The presenter sets `extensions.code` from the shared error taxonomy; anything without it is internal.
fn outcome_of_error(error: &ServerError) -> &'static str {
    match error.extensions.as_ref().and_then(|extensions| extensions.get("code")) {
        Some(Value::String(code)) => outcome_of_wire(code),
        _ => INTERNAL,
    }
}
