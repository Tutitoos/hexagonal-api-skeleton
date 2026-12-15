//! Builds the OpenTelemetry providers and hands them to the adapters inside [`Telemetry`]. No OpenTelemetry global is
//! set: every instrument and span receives its tracer explicitly, so several telemetries can coexist in one process.

use std::str::FromStr;

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Meter, MeterProvider as _};
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::{ExporterBuildError, MetricExporter, SpanExporter as OtlpSpanExporter};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkError;
use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{
    BatchSpanProcessor, Sampler, SdkTracer, SdkTracerProvider, ShouldSample, SpanProcessor,
};
use thiserror::Error;
use tokio::task::JoinError;
use tracing_subscriber::util::TryInitError;

/// Where the signals go. `Otlp` reads the standard `OTEL_EXPORTER_OTLP_*` variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exporter {
    Otlp,
    Stdout,
}

#[derive(Debug, Error)]
#[error("unknown exporter {0:?}: expected otlp or stdout")]
pub struct UnknownExporter(pub String);

impl FromStr for Exporter {
    type Err = UnknownExporter;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "otlp" => Ok(Self::Otlp),
            "stdout" => Ok(Self::Stdout),
            other => Err(UnknownExporter(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TelemetryConfig {
    pub enabled: bool,
    pub exporter: Exporter,
    /// Parent-based head sampling: a root span is kept with this probability.
    pub sample_ratio: f64,
    pub service_name: String,
    pub service_version: String,
}

#[derive(Debug, Error)]
pub enum SetupError {
    #[error("sample ratio must be between 0 and 1, got {0}")]
    SampleRatio(f64),
    #[error("exporter could not be built: {0}")]
    Exporter(#[from] ExporterBuildError),
    #[error("logging is already initialised: {0}")]
    Logging(#[from] TryInitError),
}

#[derive(Debug, Error)]
pub enum ShutdownError {
    #[error("traces did not flush: {0}")]
    Traces(OTelSdkError),
    #[error("metrics did not flush: {0}")]
    Metrics(OTelSdkError),
    #[error("shutdown task did not finish: {0}")]
    Task(#[from] JoinError),
}

/// What the adapters receive from the composition root. Clones share the same providers.
#[derive(Clone)]
pub struct Telemetry {
    tracer: SdkTracer,
    meter: Meter,
    propagator: TraceContextPropagator,
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
}

impl Telemetry {
    /// Records and exports nothing. What a disabled deployment gets, and what tests use unless they assert on signals.
    #[must_use]
    pub fn noop() -> Self {
        let tracer_provider = SdkTracerProvider::builder().with_sampler(Sampler::AlwaysOff).build();
        let meter_provider = SdkMeterProvider::builder().build();
        let mut telemetry = Self::from_providers(tracer_provider, meter_provider);
        // A provider without a reader logs an error for every observable gauge; the API's default meter is a true no-op.
        telemetry.meter = opentelemetry::global::meter(SCOPE);
        telemetry
    }

    #[must_use]
    pub fn tracer(&self) -> &SdkTracer {
        &self.tracer
    }

    #[must_use]
    pub fn meter(&self) -> &Meter {
        &self.meter
    }

    /// The W3C `traceparent` propagator used to continue the caller's trace.
    #[must_use]
    pub fn propagator(&self) -> &TraceContextPropagator {
        &self.propagator
    }

    pub(crate) fn meter_provider(&self) -> &SdkMeterProvider {
        &self.meter_provider
    }

    /// Flushes traces, then metrics, and stops both providers. Call it before closing the database pool: gauge
    /// callbacks query it.
    ///
    /// # Errors
    /// Returns the first exporter failure; the other signal is still flushed.
    pub async fn shutdown(&self) -> Result<(), ShutdownError> {
        let tracer_provider = self.tracer_provider.clone();
        let meter_provider = self.meter_provider.clone();
        // The SDK flushes by blocking the calling thread, so it runs off the async workers.
        tokio::task::spawn_blocking(move || {
            tracer_provider.shutdown().map_err(ShutdownError::Traces)?;
            meter_provider.shutdown().map_err(ShutdownError::Metrics)
        })
        .await?
    }

    fn from_providers(tracer_provider: SdkTracerProvider, meter_provider: SdkMeterProvider) -> Self {
        Self {
            tracer: tracer_provider.tracer(SCOPE),
            meter: meter_provider.meter(SCOPE),
            propagator: TraceContextPropagator::new(),
            tracer_provider,
            meter_provider,
        }
    }
}

/// Builds the telemetry for `config`. A disabled config yields [`Telemetry::noop`] and builds no exporter.
///
/// # Errors
/// `SetupError::SampleRatio` when the ratio is outside `0..=1`, `SetupError::Exporter` when the OTLP exporter cannot
/// be built from the environment.
pub fn setup(config: &TelemetryConfig) -> Result<Telemetry, SetupError> {
    if !config.enabled {
        return Ok(Telemetry::noop());
    }
    if !(0.0..=1.0).contains(&config.sample_ratio) {
        return Err(SetupError::SampleRatio(config.sample_ratio));
    }
    Ok(match config.exporter {
        Exporter::Otlp => assemble(
            config,
            BatchSpanProcessor::builder(OtlpSpanExporter::builder().with_http().build()?).build(),
            PeriodicReader::builder(MetricExporter::builder().with_http().build()?).build(),
        ),
        Exporter::Stdout => assemble(
            config,
            BatchSpanProcessor::builder(opentelemetry_stdout::SpanExporter::default()).build(),
            PeriodicReader::builder(opentelemetry_stdout::MetricExporter::default()).build(),
        ),
    })
}

const SCOPE: &str = env!("CARGO_PKG_NAME");

/// Wires the processors and readers the caller chose. Shared by `setup` and the in-memory recorder.
pub(crate) fn assemble(
    config: &TelemetryConfig,
    spans: impl SpanProcessor + 'static,
    reader: PeriodicReader<impl PushMetricExporter>,
) -> Telemetry {
    let resource = Resource::builder()
        .with_service_name(config.service_name.clone())
        .with_attribute(KeyValue::new("service.version", config.service_version.clone()))
        .build();
    let sampler: Box<dyn ShouldSample> = Box::new(Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(
        config.sample_ratio,
    ))));
    let tracer_provider = SdkTracerProvider::builder()
        .with_resource(resource.clone())
        .with_sampler(sampler)
        .with_span_processor(spans)
        .build();
    let meter_provider = SdkMeterProvider::builder()
        .with_resource(resource)
        .with_reader(reader)
        .build();
    Telemetry::from_providers(tracer_provider, meter_provider)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, PoisonError};

    use opentelemetry::trace::{Span as _, Tracer as _};
    use opentelemetry_sdk::error::OTelSdkResult;
    use opentelemetry_sdk::trace::{BatchSpanProcessor, SpanData, SpanExporter};

    use super::*;

    #[derive(Debug, Clone, Default)]
    struct Sink(Arc<Mutex<Vec<String>>>);

    impl SpanExporter for Sink {
        fn export(&self, batch: Vec<SpanData>) -> impl Future<Output = OTelSdkResult> + Send {
            let names: Vec<String> = batch.into_iter().map(|span| span.name.into_owned()).collect();
            let sink = self.0.clone();
            async move {
                sink.lock().unwrap_or_else(PoisonError::into_inner).extend(names);
                Ok(())
            }
        }
    }

    fn config() -> TelemetryConfig {
        TelemetryConfig {
            enabled: true,
            exporter: Exporter::Stdout,
            sample_ratio: 1.0,
            service_name: "api-test".to_owned(),
            service_version: "0.0.0".to_owned(),
        }
    }

    fn assembled(config: &TelemetryConfig, sink: &Sink) -> Telemetry {
        let reader = PeriodicReader::builder(opentelemetry_stdout::MetricExporter::default()).build();
        assemble(config, BatchSpanProcessor::builder(sink.clone()).build(), reader)
    }

    #[test]
    fn disabled_setup_records_nothing() {
        let telemetry = setup(&TelemetryConfig {
            enabled: false,
            ..config()
        })
        .expect("disabled setup never fails");

        let span = telemetry.tracer().start("request");

        assert!(!span.is_recording());
    }

    #[test]
    fn an_unknown_exporter_name_is_refused() {
        assert!("zipkin".parse::<Exporter>().is_err());
        assert_eq!("otlp".parse::<Exporter>().ok(), Some(Exporter::Otlp));
    }

    #[test]
    fn a_sample_ratio_outside_zero_to_one_is_refused() {
        let error = setup(&TelemetryConfig {
            sample_ratio: 1.5,
            ..config()
        })
        .err();

        assert!(matches!(error, Some(SetupError::SampleRatio(ratio)) if ratio == 1.5));
    }

    #[test]
    fn a_zero_sample_ratio_keeps_no_root_span() {
        let sink = Sink::default();
        let telemetry = assembled(
            &TelemetryConfig {
                sample_ratio: 0.0,
                ..config()
            },
            &sink,
        );

        let span = telemetry.tracer().start("root");

        assert!(!span.is_recording());
    }

    #[tokio::test]
    async fn shutdown_exports_the_spans_still_buffered() {
        let sink = Sink::default();
        let telemetry = assembled(&config(), &sink);
        telemetry.tracer().start("buffered").end();
        assert!(sink.0.lock().unwrap_or_else(PoisonError::into_inner).is_empty());

        telemetry.shutdown().await.expect("flushed");

        assert_eq!(
            *sink.0.lock().unwrap_or_else(PoisonError::into_inner),
            vec!["buffered".to_owned()]
        );
    }
}
