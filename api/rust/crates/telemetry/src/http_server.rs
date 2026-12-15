//! Tower layer for the HTTP server: one server span per request, continuing the caller's W3C trace. Everything the request
//! runs (GraphQL, buses, storage) becomes a child of this span through the context attached to the request future.

use std::pin::Pin;
use std::task::{Context as TaskContext, Poll};

use axum::extract::MatchedPath;
use http::{HeaderMap, HeaderName, Request, Response};
use opentelemetry::KeyValue;
use opentelemetry::propagation::{Extractor, TextMapPropagator as _};
use opentelemetry::trace::{FutureExt as _, SpanKind, Status, TraceContextExt as _, Tracer as _};
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::SdkTracer;
use tower::{Layer, Service};

use crate::setup::Telemetry;

/// Requests to this path are not traced: probes would otherwise dominate the trace store.
const HEALTH_PATH: &str = "/health";

#[derive(Clone)]
pub struct HttpTelemetryLayer {
    tracer: SdkTracer,
    propagator: TraceContextPropagator,
}

impl HttpTelemetryLayer {
    /// Apply it with `Router::layer` so the matched route pattern is known when the span starts.
    #[must_use]
    pub fn new(telemetry: &Telemetry) -> Self {
        Self {
            tracer: telemetry.tracer().clone(),
            propagator: telemetry.propagator().clone(),
        }
    }
}

impl<S> Layer<S> for HttpTelemetryLayer {
    type Service = HttpTelemetry<S>;

    fn layer(&self, inner: S) -> Self::Service {
        HttpTelemetry {
            inner,
            tracer: self.tracer.clone(),
            propagator: self.propagator.clone(),
        }
    }
}

#[derive(Clone)]
pub struct HttpTelemetry<S> {
    inner: S,
    tracer: SdkTracer,
    propagator: TraceContextPropagator,
}

impl<S, B, ResBody> Service<Request<B>> for HttpTelemetry<S>
where
    S: Service<Request<B>, Response = Response<ResBody>> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Send + 'static,
    B: Send + 'static,
    ResBody: Send + 'static,
{
    type Response = Response<ResBody>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Response<ResBody>, S::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut TaskContext<'_>) -> Poll<Result<(), S::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<B>) -> Self::Future {
        // Swap in a fresh clone so the future owns the service that was ready.
        let clone = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, clone);
        if request.uri().path() == HEALTH_PATH {
            return Box::pin(inner.call(request));
        }

        let parent = self.propagator.extract(&HeaderExtractor(request.headers()));
        let method = request.method().as_str().to_owned();
        let route = request
            .extensions()
            .get::<MatchedPath>()
            .map(|matched| matched.as_str().to_owned());
        let name = route
            .as_ref()
            .map_or_else(|| method.clone(), |route| format!("{method} {route}"));
        let mut attributes = vec![KeyValue::new("http.request.method", method)];
        if let Some(route) = route {
            attributes.push(KeyValue::new("http.route", route));
        }
        let span = self
            .tracer
            .span_builder(name)
            .with_kind(SpanKind::Server)
            .with_attributes(attributes)
            .start_with_context(&self.tracer, &parent);
        let cx = parent.with_span(span);

        let response = inner.call(request);
        Box::pin(async move {
            let result = response.with_context(cx.clone()).await;
            let span = cx.span();
            match &result {
                Ok(response) => {
                    let status = response.status();
                    span.set_attribute(KeyValue::new("http.response.status_code", i64::from(status.as_u16())));
                    if status.is_server_error() {
                        span.set_status(Status::error(""));
                    }
                }
                Err(_) => span.set_status(Status::error("")),
            }
            span.end();
            result
        })
    }
}

/// Reads the W3C context from the request headers.
struct HeaderExtractor<'headers>(&'headers HeaderMap);

impl Extractor for HeaderExtractor<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.to_str().ok()
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(HeaderName::as_str).collect()
    }
}
