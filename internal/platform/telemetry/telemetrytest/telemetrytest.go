// Package telemetrytest gives tests in-memory OpenTelemetry providers and helpers to read what was recorded.
package telemetrytest

import (
	"context"
	"testing"

	"github.com/stretchr/testify/require"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/propagation"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/metric/metricdata"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/sdk/trace/tracetest"

	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
)

// Recorder holds in-memory providers and exposes what they recorded.
type Recorder struct {
	Telemetry telemetry.Telemetry
	spans     *tracetest.SpanRecorder
	reader    *sdkmetric.ManualReader
}

// New builds a Recorder that samples everything.
func New() *Recorder {
	spans := tracetest.NewSpanRecorder()
	reader := sdkmetric.NewManualReader()
	return &Recorder{
		spans:  spans,
		reader: reader,
		Telemetry: telemetry.Telemetry{
			TracerProvider: sdktrace.NewTracerProvider(sdktrace.WithSpanProcessor(spans)),
			MeterProvider:  sdkmetric.NewMeterProvider(sdkmetric.WithReader(reader)),
			Propagator:     propagation.NewCompositeTextMapPropagator(propagation.TraceContext{}, propagation.Baggage{}),
			ServiceName:    "test",
		},
	}
}

// Spans returns every span ended so far.
func (r *Recorder) Spans() []sdktrace.ReadOnlySpan { return r.spans.Ended() }

// Span returns the single ended span with the given name; it fails the test if there is not exactly one.
func (r *Recorder) Span(t testing.TB, name string) sdktrace.ReadOnlySpan {
	t.Helper()
	var found []sdktrace.ReadOnlySpan
	for _, s := range r.Spans() {
		if s.Name() == name {
			found = append(found, s)
		}
	}
	require.Len(t, found, 1, "spans named %q (all: %v)", name, r.spanNames())
	return found[0]
}

func (r *Recorder) spanNames() []string {
	var names []string
	for _, s := range r.Spans() {
		names = append(names, s.Name())
	}
	return names
}

// Attr returns the string value of a span attribute ("" when absent).
func Attr(s sdktrace.ReadOnlySpan, key string) string {
	for _, kv := range s.Attributes() {
		if string(kv.Key) == key {
			return kv.Value.String()
		}
	}
	return ""
}

func (r *Recorder) collect(t testing.TB) metricdata.ResourceMetrics {
	t.Helper()
	var rm metricdata.ResourceMetrics
	require.NoError(t, r.reader.Collect(context.Background(), &rm))
	return rm
}

func (r *Recorder) metric(t testing.TB, name string) (metricdata.Metrics, bool) {
	t.Helper()
	rm := r.collect(t)
	for _, sm := range rm.ScopeMetrics {
		for _, m := range sm.Metrics {
			if m.Name == name {
				return m, true
			}
		}
	}
	return metricdata.Metrics{}, false
}

// HistogramCount returns how many samples the histogram recorded for the exact attribute set; 0 if none.
func (r *Recorder) HistogramCount(t testing.TB, name string, attrs ...attribute.KeyValue) uint64 {
	t.Helper()
	m, ok := r.metric(t, name)
	if !ok {
		return 0
	}
	h, ok := m.Data.(metricdata.Histogram[float64])
	require.True(t, ok, "%s is not a float64 histogram", name)
	want := attribute.NewSet(attrs...)
	for _, dp := range h.DataPoints {
		if dp.Attributes.Equals(&want) {
			return dp.Count
		}
	}
	return 0
}

// CounterValue returns the sum recorded for the exact attribute set; 0 if none.
func (r *Recorder) CounterValue(t testing.TB, name string, attrs ...attribute.KeyValue) int64 {
	t.Helper()
	m, ok := r.metric(t, name)
	if !ok {
		return 0
	}
	s, ok := m.Data.(metricdata.Sum[int64])
	require.True(t, ok, "%s is not an int64 sum", name)
	want := attribute.NewSet(attrs...)
	for _, dp := range s.DataPoints {
		if dp.Attributes.Equals(&want) {
			return dp.Value
		}
	}
	return 0
}

// GaugeValue returns the last value of an int64 or float64 gauge as float64; ok is false if never observed.
func (r *Recorder) GaugeValue(t testing.TB, name string) (value float64, ok bool) {
	t.Helper()
	m, found := r.metric(t, name)
	if !found {
		return 0, false
	}
	switch g := m.Data.(type) {
	case metricdata.Gauge[int64]:
		if len(g.DataPoints) > 0 {
			return float64(g.DataPoints[0].Value), true
		}
	case metricdata.Gauge[float64]:
		if len(g.DataPoints) > 0 {
			return g.DataPoints[0].Value, true
		}
	}
	return 0, false
}

// HasMetric reports whether any data was recorded under name.
func (r *Recorder) HasMetric(t testing.TB, name string) bool {
	t.Helper()
	_, ok := r.metric(t, name)
	return ok
}
