//! Decorators that instrument the in-process buses: one span and one duration sample per command or query.

use std::any::Any;
use std::time::Instant;

use async_trait::async_trait;
use errcode::code_of;
use kit::{BoxError, CommandBus, Context, QueryBus};
use opentelemetry::Context as OtelContext;
use opentelemetry::KeyValue;
use opentelemetry::metrics::Histogram;
use opentelemetry::trace::{FutureExt as _, SpanKind, TraceContextExt as _, Tracer as _};
use opentelemetry_sdk::trace::SdkTracer;

use crate::observe::{OK, duration_histogram, finish, outcome_of};
use crate::setup::Telemetry;

/// Span name prefix, type attribute key and duration instrument of one kind of message.
#[derive(Clone)]
struct Scope {
    tracer: SdkTracer,
    duration: Histogram<f64>,
    span_prefix: &'static str,
    type_key: &'static str,
}

impl Scope {
    fn new(
        telemetry: &Telemetry,
        span_prefix: &'static str,
        type_key: &'static str,
        duration_name: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            tracer: telemetry.tracer().clone(),
            duration: duration_histogram(telemetry, duration_name, description),
            span_prefix,
            type_key,
        }
    }

    /// Runs `work` inside its span. The business outcome is recorded; only an internal error fails the span.
    async fn observe<T>(
        &self,
        type_name: &'static str,
        work: impl Future<Output = Result<T, BoxError>> + Send,
    ) -> Result<T, BoxError> {
        let parent = OtelContext::current();
        let span = self
            .tracer
            .span_builder(format!("{} {type_name}", self.span_prefix))
            .with_kind(SpanKind::Internal)
            .with_attributes([KeyValue::new(self.type_key, type_name)])
            .start_with_context(&self.tracer, &parent);
        let cx = parent.with_span(span);
        let started = Instant::now();
        let result = work.with_context(cx.clone()).await;
        let outcome = match &result {
            Ok(_) => OK,
            Err(error) => outcome_of(code_of(error.as_ref())),
        };
        finish(&cx.span(), outcome);
        self.duration.record(
            started.elapsed().as_secs_f64(),
            &[
                KeyValue::new(self.type_key, type_name),
                KeyValue::new("app.outcome", outcome),
            ],
        );
        result
    }
}

/// Decorates a command bus: span `app.command <type>`, histogram `app.command.duration` (s) labelled by type and outcome.
pub struct InstrumentedCommandBus<B> {
    inner: B,
    scope: Scope,
}

impl<B: CommandBus> InstrumentedCommandBus<B> {
    #[must_use]
    pub fn new(inner: B, telemetry: &Telemetry) -> Self {
        let scope = Scope::new(
            telemetry,
            "app.command",
            "app.command.type",
            "app.command.duration",
            "Duration of commands by type and outcome.",
        );
        Self { inner, scope }
    }
}

#[async_trait]
impl<B: CommandBus> CommandBus for InstrumentedCommandBus<B> {
    async fn dispatch_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        command: Box<dyn Any + Send>,
    ) -> Result<(), BoxError> {
        self.scope
            .observe(type_name, self.inner.dispatch_erased(ctx, type_name, command))
            .await
    }
}

/// Decorates a query bus: span `app.query <type>`, histogram `app.query.duration` (s) labelled by type and outcome.
pub struct InstrumentedQueryBus<B> {
    inner: B,
    scope: Scope,
}

impl<B: QueryBus> InstrumentedQueryBus<B> {
    #[must_use]
    pub fn new(inner: B, telemetry: &Telemetry) -> Self {
        let scope = Scope::new(
            telemetry,
            "app.query",
            "app.query.type",
            "app.query.duration",
            "Duration of queries by type and outcome.",
        );
        Self { inner, scope }
    }
}

#[async_trait]
impl<B: QueryBus> QueryBus for InstrumentedQueryBus<B> {
    async fn ask_erased(
        &self,
        ctx: &Context,
        type_name: &'static str,
        query: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, BoxError> {
        self.scope
            .observe(type_name, self.inner.ask_erased(ctx, type_name, query))
            .await
    }
}
