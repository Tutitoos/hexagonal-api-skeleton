//! In-memory recorder: spans and metrics can be asserted on synchronously. Production never builds one.

use opentelemetry::KeyValue;
use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData, ResourceMetrics};
use opentelemetry_sdk::metrics::{InMemoryMetricExporter, InMemoryMetricExporterBuilder, PeriodicReader, Temporality};
use opentelemetry_sdk::trace::{InMemorySpanExporter, SimpleSpanProcessor, SpanData};
use std::time::Duration;

use crate::setup::{Exporter, Telemetry, TelemetryConfig, assemble};

/// One histogram series: the samples recorded with the same attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramPoint {
    pub attributes: Vec<KeyValue>,
    pub count: u64,
    pub sum: f64,
}

pub struct TelemetryRecorder {
    telemetry: Telemetry,
    spans: InMemorySpanExporter,
    metrics: InMemoryMetricExporter,
}

impl TelemetryRecorder {
    /// Every span is kept and every sample is exported on demand, so assertions never race the SDK.
    #[must_use]
    pub fn new() -> Self {
        let spans = InMemorySpanExporter::default();
        // Delta temporality: after `reset`, a collection holds only what was recorded since.
        let metrics = InMemoryMetricExporterBuilder::new()
            .with_temporality(Temporality::Delta)
            .build();
        let config = TelemetryConfig {
            enabled: true,
            exporter: Exporter::Stdout,
            sample_ratio: 1.0,
            service_name: "telemetry-test".to_owned(),
            service_version: "0.0.0".to_owned(),
        };
        let telemetry = assemble(
            &config,
            SimpleSpanProcessor::new(spans.clone()),
            PeriodicReader::builder(metrics.clone())
                .with_interval(Duration::from_secs(3600))
                .build(),
        );
        Self {
            telemetry,
            spans,
            metrics,
        }
    }

    #[must_use]
    pub fn telemetry(&self) -> &Telemetry {
        &self.telemetry
    }

    /// The spans that ended since the last `reset`, in end order.
    #[must_use]
    pub fn spans(&self) -> Vec<SpanData> {
        self.spans.get_finished_spans().unwrap_or_default()
    }

    /// The metrics collected since the last `reset`; flushes the meter provider first.
    #[must_use]
    pub fn metrics(&self) -> Vec<ResourceMetrics> {
        // A failed flush leaves the list short; the assertion that follows then fails with a clear count.
        let _ = self.telemetry.meter_provider().force_flush();
        self.metrics.get_finished_metrics().unwrap_or_default()
    }

    /// The histogram `name` as one point per attribute set, summed over every collection since the last `reset`.
    #[must_use]
    pub fn histogram(&self, name: &str) -> Vec<HistogramPoint> {
        let mut points: Vec<HistogramPoint> = Vec::new();
        for resource in self.metrics() {
            for scope in resource.scope_metrics() {
                for metric in scope.metrics().filter(|metric| metric.name() == name) {
                    let AggregatedMetrics::F64(MetricData::Histogram(histogram)) = metric.data() else {
                        continue;
                    };
                    for point in histogram.data_points() {
                        let attributes: Vec<KeyValue> = point.attributes().cloned().collect();
                        match points.iter_mut().find(|known| known.attributes == attributes) {
                            Some(known) => {
                                known.count += point.count();
                                known.sum += point.sum();
                            }
                            None => points.push(HistogramPoint {
                                attributes,
                                count: point.count(),
                                sum: point.sum(),
                            }),
                        }
                    }
                }
            }
        }
        points
    }

    /// Forgets the spans and the metrics recorded so far.
    pub fn reset(&self) {
        // Pending samples are drained first so they cannot reappear in the next collection.
        let _ = self.telemetry.meter_provider().force_flush();
        self.spans.reset();
        self.metrics.reset();
    }
}

impl Default for TelemetryRecorder {
    fn default() -> Self {
        Self::new()
    }
}
