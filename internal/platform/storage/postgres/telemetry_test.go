package postgres_test

import (
	"context"
	"io"
	"log/slog"
	"strings"
	"testing"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/platform/bus/inmemory"
	"github.com/example/hexagonal-api-skeleton/internal/platform/storage/postgres"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry/telemetrytest"
	"github.com/example/hexagonal-api-skeleton/kit/event"
)

func TestPool_TracesQueriesWithoutRecordingParameters(t *testing.T) {
	ctx := setup(t)
	rec := telemetrytest.New()
	traced, err := postgres.NewPool(ctx, dsn, rec.Telemetry)
	require.NoError(t, err)
	t.Cleanup(traced.Close)
	secretID := uuid.NewString()
	reader := postgres.NewCourseReader(traced, time.Second)

	// Without a parent span otelpgx records nothing: background work never creates orphan root traces.
	_, err = reader.ByID(ctx, secretID)
	require.ErrorIs(t, err, mooc.ErrCourseNotFound)
	require.Empty(t, rec.Spans())

	ctx, parent := rec.Telemetry.TracerProvider.Tracer("test").Start(ctx, "request")
	_, err = reader.ByID(ctx, secretID)
	parent.End()

	require.ErrorIs(t, err, mooc.ErrCourseNotFound)
	var sawSelect bool
	for _, s := range rec.Spans() {
		sawSelect = sawSelect || strings.Contains(s.Name(), "SELECT")
		for _, kv := range s.Attributes() {
			assert.NotContains(t, kv.Value.String(), secretID, "query parameters must not reach the telemetry backend")
		}
	}
	assert.True(t, sawSelect, "a SELECT span is expected, got %v", func() (n []string) {
		for _, s := range rec.Spans() {
			n = append(n, s.Name())
		}
		return
	}())
}

func newRelay(t *testing.T, rec *telemetrytest.Recorder, p *pgxpool.Pool, bus event.Publisher) *postgres.Relay {
	t.Helper()
	relay, err := postgres.NewRelay(p, bus, map[event.Type]postgres.Decoder{
		mooc.CourseCreatedEventType: postgres.JSONDecoder[mooc.CourseCreatedEvent](),
	}, time.Hour, rec.Telemetry, slog.New(slog.NewTextHandler(io.Discard, nil)))
	require.NoError(t, err)
	return relay
}

func TestRelay_SpanIsLinkedToTheProducerAndCountsDelivery(t *testing.T) {
	ctx := setup(t)
	producer := telemetrytest.New()
	relayRec := telemetrytest.New()
	author := newAuthor(t, ctx, "Ann")
	course := newCourse(t, author.ID())

	// The request that produces the event runs inside a span.
	reqCtx, reqSpan := producer.Telemetry.TracerProvider.Tracer("test").Start(ctx, "request")
	require.NoError(t, postgres.NewTxManager(pool).Do(reqCtx, func(ctx context.Context) error {
		if err := postgres.NewCourseRepository(pool, time.Second).Save(ctx, course); err != nil {
			return err
		}
		return postgres.NewOutbox(pool, time.Second, producer.Telemetry).Publish(ctx, course.PullEvents())
	}))
	reqSpan.End()

	// The relay uses a traced pool but polls untraced.
	tracedPool, err := postgres.NewPool(ctx, dsn, relayRec.Telemetry)
	require.NoError(t, err)
	t.Cleanup(tracedPool.Close)
	bus := inmemory.NewEventBus()
	rec := &recorder{}
	bus.Subscribe(mooc.CourseCreatedEventType, rec)
	relay := newRelay(t, relayRec, tracedPool, bus)

	n, err := relay.Drain(ctx)

	require.NoError(t, err)
	require.Equal(t, 1, n)
	span := relayRec.Span(t, "outbox publish events.course.created")
	require.Len(t, span.Links(), 1, "the relay span links to the producer instead of becoming its child")
	assert.Equal(t, reqSpan.SpanContext().TraceID(), span.Links()[0].SpanContext.TraceID())
	assert.False(t, span.Parent().IsValid(), "async work starts its own trace")
	assert.EqualValues(t, 1, relayRec.CounterValue(t, "outbox.events.published",
		attribute.String("event.type", string(mooc.CourseCreatedEventType))))

	// Polling an empty outbox must not create spans (otherwise every interval adds a root trace).
	before := len(relayRec.Spans())
	n, err = relay.Drain(ctx)
	require.NoError(t, err)
	assert.Zero(t, n)
	assert.Len(t, relayRec.Spans(), before, "idle polling is not traced")
}

func TestRelay_FailedDeliveryFailsTheSpanAndIsCounted(t *testing.T) {
	ctx := setup(t)
	rec := telemetrytest.New()
	author := newAuthor(t, ctx, "Ann")
	course := newCourse(t, author.ID())
	require.NoError(t, postgres.NewTxManager(pool).Do(ctx, func(ctx context.Context) error {
		if err := postgres.NewCourseRepository(pool, time.Second).Save(ctx, course); err != nil {
			return err
		}
		return postgres.NewOutbox(pool, time.Second, rec.Telemetry).Publish(ctx, course.PullEvents())
	}))
	bus := inmemory.NewEventBus()
	bus.Subscribe(mooc.CourseCreatedEventType, &recorder{err: assert.AnError})

	_, err := newRelay(t, rec, pool, bus).Drain(ctx)

	require.Error(t, err)
	assert.Equal(t, codes.Error, rec.Span(t, "outbox publish events.course.created").Status().Code)
	assert.EqualValues(t, 1, rec.CounterValue(t, "outbox.events.failed",
		attribute.String("event.type", string(mooc.CourseCreatedEventType))))
	assert.Zero(t, rec.CounterValue(t, "outbox.events.published", attribute.String("event.type", string(mooc.CourseCreatedEventType))))
}

func TestOutboxGauges_ReportBacklogAndAge(t *testing.T) {
	ctx := setup(t)
	rec := telemetrytest.New()
	require.NoError(t, postgres.RegisterOutboxMetrics(pool, rec.Telemetry))

	pending, ok := rec.GaugeValue(t, "outbox.pending")
	require.True(t, ok)
	assert.Zero(t, pending, "empty outbox")

	author := newAuthor(t, ctx, "Ann")
	for range 2 {
		c := newCourse(t, author.ID())
		require.NoError(t, postgres.NewOutbox(pool, time.Second, rec.Telemetry).Publish(ctx, c.PullEvents()))
	}
	time.Sleep(50 * time.Millisecond)

	pending, _ = rec.GaugeValue(t, "outbox.pending")
	age, _ := rec.GaugeValue(t, "outbox.oldest.age")
	assert.EqualValues(t, 2, pending)
	assert.Greater(t, age, 0.0, "the oldest pending event has an age")
}
