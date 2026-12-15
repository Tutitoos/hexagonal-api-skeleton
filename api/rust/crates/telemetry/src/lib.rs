//! OpenTelemetry for the platform adapters: traces and metrics export, the JSON logger that correlates with traces, and
//! the instrumentation of the buses, HTTP and GraphQL. Application, domain and kit never depend on it; the composition
//! root injects the [`Telemetry`] into the adapters.
//!
//! Public surface:
//! - `TelemetryConfig { enabled, exporter: Exporter, sample_ratio, service_name, service_version }`, `Exporter::{Otlp, Stdout}`
//!   (`FromStr`), `setup(&config) -> Result<Telemetry, SetupError>`
//! - `Telemetry::{noop, tracer, meter, propagator, shutdown}`: `shutdown` flushes traces, then metrics
//! - `init_logging(&Telemetry)`, `logging(&Telemetry, writer)`: JSON lines with `trace_id` and `span_id` inside a span
//! - `InstrumentedCommandBus::new(bus, &Telemetry)`, `InstrumentedQueryBus::new(bus, &Telemetry)`
//! - `HttpTelemetryLayer::new(&Telemetry)`: a tower layer; apply it with `Router::layer`
//! - `GraphqlTelemetry::new(&Telemetry)`: an async-graphql extension
//! - `testing::TelemetryRecorder`: in-memory spans and metrics for assertions

mod bus;
mod graphql;
mod http_server;
mod logging;
mod observe;
mod setup;
pub mod testing;

pub use bus::{InstrumentedCommandBus, InstrumentedQueryBus};
pub use graphql::GraphqlTelemetry;
pub use http_server::{HttpTelemetry, HttpTelemetryLayer};
pub use logging::{init_logging, logging};
pub use setup::{Exporter, SetupError, ShutdownError, Telemetry, TelemetryConfig, UnknownExporter, setup};
