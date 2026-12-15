//! JSON log lines. A line written inside a span carries that span's `trace_id` and `span_id`; a line outside one carries
//! neither. Spans themselves go to the exporter, not to the log.

use std::fmt::{Debug, Result as FmtResult};

use opentelemetry::Context;
use opentelemetry::trace::TraceContextExt as _;
use serde_json::{Map, Value};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_opentelemetry::OpenTelemetrySpanExt as _;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields, MakeWriter};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, fmt};

use crate::setup::{SetupError, Telemetry};

/// Installs the JSON logger on stdout as the global `tracing` subscriber. `RUST_LOG` overrides the `info` default.
///
/// # Errors
/// `SetupError::Logging` when a global subscriber is already installed.
pub fn init_logging(telemetry: &Telemetry) -> Result<(), SetupError> {
    logging(telemetry, std::io::stdout).try_init()?;
    Ok(())
}

/// The subscriber `init_logging` installs, with the writer chosen by the caller. Exposed so tests and embedders can
/// install it locally with `tracing::subscriber::with_default`.
pub fn logging<W>(telemetry: &Telemetry, writer: W) -> impl Subscriber + Send + Sync + 'static
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let filter = EnvFilter::builder()
        .with_default_directive(Level::INFO.into())
        .from_env_lossy();
    tracing_subscriber::registry()
        .with(filter)
        // Lets `tracing` spans from dependencies join the same trace as ours.
        .with(tracing_opentelemetry::layer().with_tracer(telemetry.tracer().clone()))
        .with(fmt::layer().event_format(JsonLine).with_writer(writer))
}

/// One JSON object per event: the timestamp, level, target and fields, plus the active trace ids when there are any.
struct JsonLine;

impl<S, N> FormatEvent<S, N> for JsonLine
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    fn format_event(&self, _ctx: &FmtContext<'_, S, N>, mut writer: Writer<'_>, event: &Event<'_>) -> FmtResult {
        let mut fields = Map::new();
        event.record(&mut JsonFields(&mut fields));

        let mut timestamp = String::new();
        SystemTime.format_time(&mut Writer::new(&mut timestamp))?;
        let metadata = event.metadata();
        let mut record = Map::new();
        record.insert("timestamp".to_owned(), Value::from(timestamp));
        record.insert("level".to_owned(), Value::from(metadata.level().as_str()));
        record.insert("target".to_owned(), Value::from(metadata.target()));
        if let Some((trace_id, span_id)) = active_ids() {
            record.insert("trace_id".to_owned(), Value::from(trace_id));
            record.insert("span_id".to_owned(), Value::from(span_id));
        }
        record.insert("fields".to_owned(), Value::Object(fields));
        writeln!(writer, "{}", Value::Object(record))
    }
}

/// The ids of the span the event was written in: first an OpenTelemetry context attached by this crate's
/// instrumentation, then a `tracing` span bridged by `tracing-opentelemetry`.
fn active_ids() -> Option<(String, String)> {
    let context = Context::current();
    let mut span_context = context.span().span_context().clone();
    if !span_context.is_valid() {
        span_context = tracing::Span::current().context().span().span_context().clone();
    }
    span_context
        .is_valid()
        .then(|| (span_context.trace_id().to_string(), span_context.span_id().to_string()))
}

struct JsonFields<'record>(&'record mut Map<String, Value>);

impl JsonFields<'_> {
    fn put(&mut self, field: &Field, value: Value) {
        self.0.insert(field.name().to_owned(), value);
    }
}

impl Visit for JsonFields<'_> {
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, Value::from(value));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, Value::from(value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, Value::from(value));
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.put(field, Value::from(value));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, Value::from(value));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.put(field, Value::from(format!("{value:?}")));
    }
}
