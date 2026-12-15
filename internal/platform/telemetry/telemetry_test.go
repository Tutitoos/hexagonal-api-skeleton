package telemetry_test

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/platform/bus/inmemory"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry/telemetrytest"
	"github.com/example/hexagonal-api-skeleton/kit/command"
	"github.com/example/hexagonal-api-skeleton/kit/query"
)

var discard = slog.New(slog.NewTextHandler(io.Discard, nil))

type cmd struct{}

func (cmd) Type() command.Type { return "command.test.do" }

type qry struct{}

func (qry) Type() query.Type { return "query.test.get" }

type commandFunc func(context.Context, command.Command) error

func (f commandFunc) Handle(ctx context.Context, c command.Command) error { return f(ctx, c) }

type queryFunc func(context.Context, query.Query) (query.Response, error)

func (f queryFunc) Handle(ctx context.Context, q query.Query) (query.Response, error) {
	return f(ctx, q)
}

func TestCommandBus_SpanAndMetricPerOutcome(t *testing.T) {
	tests := []struct {
		name       string
		err        error
		wantOut    string
		wantStatus codes.Code
	}{
		{"success", nil, "ok", codes.Unset},
		{"business error keeps the span healthy", mooc.ErrCourseNotFound, "NOT_FOUND", codes.Unset},
		{"internal error fails the span", assert.AnError, "INTERNAL", codes.Error},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			rec := telemetrytest.New()
			bus, err := telemetry.InstrumentCommandBus(inmemory.NewCommandBus(), rec.Telemetry)
			require.NoError(t, err)
			bus.Register("command.test.do", commandFunc(func(context.Context, command.Command) error { return tt.err }))

			got := bus.Dispatch(context.Background(), cmd{})

			assert.ErrorIs(t, got, tt.err, "the decorator must not change the result")
			span := rec.Span(t, "command command.test.do")
			assert.Equal(t, tt.wantOut, telemetrytest.Attr(span, "app.outcome"))
			assert.Equal(t, tt.wantStatus, span.Status().Code)
			assert.EqualValues(t, 1, rec.HistogramCount(t, "app.command.duration",
				attribute.String("app.command.type", "command.test.do"), attribute.String("app.outcome", tt.wantOut)))
		})
	}
}

func TestQueryBus_ReturnsTheResponseAndRecordsIt(t *testing.T) {
	rec := telemetrytest.New()
	bus, err := telemetry.InstrumentQueryBus(inmemory.NewQueryBus(), rec.Telemetry)
	require.NoError(t, err)
	bus.Register("query.test.get", queryFunc(func(context.Context, query.Query) (query.Response, error) { return "answer", nil }))

	res, err := bus.Ask(context.Background(), qry{})

	require.NoError(t, err)
	assert.Equal(t, "answer", res)
	rec.Span(t, "query query.test.get")
	assert.EqualValues(t, 1, rec.HistogramCount(t, "app.query.duration",
		attribute.String("app.query.type", "query.test.get"), attribute.String("app.outcome", "ok")))
}

func TestBuses_ChildSpansJoinTheCallersTrace(t *testing.T) {
	rec := telemetrytest.New()
	bus, err := telemetry.InstrumentCommandBus(inmemory.NewCommandBus(), rec.Telemetry)
	require.NoError(t, err)
	bus.Register("command.test.do", commandFunc(func(context.Context, command.Command) error { return nil }))
	ctx, parent := rec.Telemetry.TracerProvider.Tracer("test").Start(context.Background(), "parent")

	require.NoError(t, bus.Dispatch(ctx, cmd{}))
	parent.End()

	child := rec.Span(t, "command command.test.do")
	assert.Equal(t, parent.SpanContext().TraceID(), child.SpanContext().TraceID())
	assert.Equal(t, parent.SpanContext().SpanID(), child.Parent().SpanID())
}

func TestSlogHandler_AddsTraceIDsOnlyWithinASpan(t *testing.T) {
	var buf bytes.Buffer
	log := slog.New(telemetry.NewSlogHandler(slog.NewJSONHandler(&buf, nil)))
	rec := telemetrytest.New()
	ctx, span := rec.Telemetry.TracerProvider.Tracer("test").Start(context.Background(), "op")
	defer span.End()

	log.InfoContext(ctx, "inside")
	log.Info("outside")

	lines := bytes.Split(bytes.TrimSpace(buf.Bytes()), []byte("\n"))
	require.Len(t, lines, 2)
	var inside, outside map[string]any
	require.NoError(t, json.Unmarshal(lines[0], &inside))
	require.NoError(t, json.Unmarshal(lines[1], &outside))
	assert.Equal(t, span.SpanContext().TraceID().String(), inside["trace_id"])
	assert.Equal(t, span.SpanContext().SpanID().String(), inside["span_id"])
	assert.NotContains(t, outside, "trace_id")
}

func TestSetup(t *testing.T) {
	t.Run("disabled records nothing and shuts down cleanly", func(t *testing.T) {
		tel, shutdown, err := telemetry.Setup(context.Background(), telemetry.Config{Enabled: false, ServiceName: "svc"}, discard)
		require.NoError(t, err)
		assert.Equal(t, "svc", tel.ServiceName)
		_, span := tel.TracerProvider.Tracer("t").Start(context.Background(), "x")
		assert.False(t, span.IsRecording())
		assert.NoError(t, shutdown(context.Background()))
	})

	t.Run("stdout exporter flushes spans and metrics on shutdown", func(t *testing.T) {
		var buf bytes.Buffer
		tel, shutdown, err := telemetry.Setup(context.Background(), telemetry.Config{
			Enabled: true, Exporter: "stdout", ServiceName: "svc", ServiceVersion: "1.2.3", Environment: "test",
			SampleRatio: 1, Stdout: &buf,
		}, discard)
		require.NoError(t, err)
		_, span := tel.TracerProvider.Tracer("t").Start(context.Background(), "flushed-span")
		assert.True(t, span.IsRecording())
		span.End()

		require.NoError(t, shutdown(context.Background()))

		out := buf.String()
		assert.Contains(t, out, "flushed-span")
		assert.Contains(t, out, `"service.name"`)
		assert.Contains(t, out, "1.2.3")
	})

	t.Run("sample ratio zero records no new traces", func(t *testing.T) {
		tel, shutdown, err := telemetry.Setup(context.Background(), telemetry.Config{
			Enabled: true, Exporter: "stdout", ServiceName: "svc", SampleRatio: 0, Stdout: io.Discard,
		}, discard)
		require.NoError(t, err)
		defer func() { _ = shutdown(context.Background()) }()

		_, span := tel.TracerProvider.Tracer("t").Start(context.Background(), "x")

		assert.False(t, span.SpanContext().IsSampled())
	})

	t.Run("bad config is rejected", func(t *testing.T) {
		_, _, err := telemetry.Setup(context.Background(), telemetry.Config{Enabled: true, Exporter: "jaeger", SampleRatio: 1}, discard)
		assert.Error(t, err, "unknown exporter")
		_, _, err = telemetry.Setup(context.Background(), telemetry.Config{Enabled: true, Exporter: "stdout", SampleRatio: 1.5}, discard)
		assert.Error(t, err, "ratio above 1")
	})
}
