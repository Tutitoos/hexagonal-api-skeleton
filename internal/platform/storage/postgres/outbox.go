package postgres

import (
	"context"
	"encoding/json"
	"fmt"
	"log/slog"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/propagation"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/kit/event"
)

const instrumentationName = "github.com/example/hexagonal-api-skeleton/internal/platform/storage/postgres"

// Outbox is an event.Publisher that stores events in the caller's transaction.
// Used inside transaction.Transactor.Do, events commit or roll back together with the aggregate.
// It also stores the W3C trace context so the relay can link its span to the request that produced the event.
type Outbox struct {
	pool       *pgxpool.Pool
	dbTimeout  time.Duration
	propagator propagation.TextMapPropagator
}

// NewOutbox builds an Outbox.
func NewOutbox(pool *pgxpool.Pool, dbTimeout time.Duration, tel telemetry.Telemetry) *Outbox {
	return &Outbox{pool: pool, dbTimeout: dbTimeout, propagator: tel.Propagator}
}

// Publish implements event.Publisher.
func (o *Outbox) Publish(ctx context.Context, events []event.Event) error {
	carrier := propagation.MapCarrier{}
	o.propagator.Inject(ctx, carrier)
	traceContext, err := json.Marshal(carrier)
	if err != nil {
		return fmt.Errorf("marshal trace context: %w", err)
	}

	ctx, cancel := context.WithTimeout(ctx, o.dbTimeout)
	defer cancel()

	for _, evt := range events {
		payload, err := json.Marshal(evt)
		if err != nil {
			return fmt.Errorf("marshal event %s: %w", evt.Type(), err)
		}
		if _, err := exec(ctx, o.pool).Exec(ctx,
			`INSERT INTO outbox (event_id, event_type, payload, occurred_on, trace_context) VALUES ($1, $2, $3, $4, $5)`,
			evt.ID(), string(evt.Type()), payload, evt.OccurredOn(), traceContext); err != nil {
			return fmt.Errorf("store event %s: %w", evt.Type(), err)
		}
	}
	return nil
}

// Decoder rebuilds a concrete event from its stored JSON payload.
type Decoder func(payload []byte) (event.Event, error)

// JSONDecoder returns a Decoder for the event type T.
func JSONDecoder[T event.Event]() Decoder {
	return func(payload []byte) (event.Event, error) {
		var e T
		if err := json.Unmarshal(payload, &e); err != nil {
			return nil, err
		}
		return e, nil
	}
}

// Relay drains the outbox and publishes the events to a bus (at-least-once delivery).
type Relay struct {
	pool       *pgxpool.Pool
	publisher  event.Publisher
	decoders   map[event.Type]Decoder
	interval   time.Duration
	batch      int
	log        *slog.Logger
	tracer     trace.Tracer
	propagator propagation.TextMapPropagator
	published  metric.Int64Counter
	failures   metric.Int64Counter
}

// NewRelay builds a Relay.
func NewRelay(pool *pgxpool.Pool, publisher event.Publisher, decoders map[event.Type]Decoder, interval time.Duration, tel telemetry.Telemetry, log *slog.Logger) (*Relay, error) {
	meter := tel.MeterProvider.Meter(instrumentationName)
	published, err := meter.Int64Counter("outbox.events.published", metric.WithDescription("Outbox events delivered to the bus."))
	if err != nil {
		return nil, fmt.Errorf("create outbox published counter: %w", err)
	}
	failures, err := meter.Int64Counter("outbox.events.failed", metric.WithDescription("Outbox events whose delivery failed (they stay pending and are retried)."))
	if err != nil {
		return nil, fmt.Errorf("create outbox failed counter: %w", err)
	}
	return &Relay{
		pool: pool, publisher: publisher, decoders: decoders, interval: interval, batch: 100, log: log,
		tracer: tel.TracerProvider.Tracer(instrumentationName), propagator: tel.Propagator,
		published: published, failures: failures,
	}, nil
}

// Run polls the outbox until ctx is cancelled.
func (r *Relay) Run(ctx context.Context) error {
	ticker := time.NewTicker(r.interval)
	defer ticker.Stop()
	for {
		for {
			n, err := r.Drain(ctx)
			if err != nil {
				r.log.ErrorContext(ctx, "outbox relay", "error", err)
				break
			}
			if n < r.batch {
				break
			}
		}
		select {
		case <-ctx.Done():
			return nil
		case <-ticker.C:
		}
	}
}

// Drain publishes one batch of pending events and returns how many it handled.
// Rows are locked with SKIP LOCKED, so several relays can run without double publishing.
// Polling is not traced (the context has no span, so pgx records nothing); each delivered event gets its own
// span, linked to the trace of the request that produced it.
// shortcut: a poison event blocks the queue, add an attempts column and a dead-letter table when needed.
func (r *Relay) Drain(ctx context.Context) (int, error) {
	tx, err := r.pool.Begin(ctx)
	if err != nil {
		return 0, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	rows, err := tx.Query(ctx,
		`SELECT id, event_type, payload, trace_context FROM outbox
		  WHERE published_at IS NULL ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED`, r.batch)
	if err != nil {
		return 0, err
	}
	type pending struct {
		id           int64
		typ          string
		payload      []byte
		traceContext map[string]string
	}
	batch, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (pending, error) {
		var p pending
		return p, row.Scan(&p.id, &p.typ, &p.payload, &p.traceContext)
	})
	if err != nil {
		return 0, err
	}

	var published []int64
	var publishErr error
	for _, p := range batch {
		if publishErr = r.deliver(ctx, p.typ, p.payload, p.traceContext); publishErr != nil {
			break
		}
		published = append(published, p.id)
	}

	if len(published) > 0 {
		if _, err := tx.Exec(ctx, `UPDATE outbox SET published_at = now() WHERE id = ANY($1)`, published); err != nil {
			return 0, err
		}
	}
	if err := tx.Commit(ctx); err != nil {
		return 0, err
	}
	return len(published), publishErr
}

// deliver decodes one stored event and publishes it inside a span linked to the producer's trace.
func (r *Relay) deliver(ctx context.Context, typ string, payload []byte, traceContext map[string]string) (err error) {
	producer := r.propagator.Extract(context.Background(), propagation.MapCarrier(traceContext))
	ctx, span := r.tracer.Start(
		ctx, "outbox publish "+typ,
		trace.WithNewRoot(),
		trace.WithSpanKind(trace.SpanKindProducer),
		trace.WithLinks(trace.LinkFromContext(producer)),
		trace.WithAttributes(attribute.String("event.type", typ)),
	)
	defer span.End()
	typeAttr := metric.WithAttributes(attribute.String("event.type", typ))
	defer func() {
		if err != nil {
			span.RecordError(err)
			span.SetStatus(codes.Error, "delivery failed")
			r.failures.Add(ctx, 1, typeAttr)
			return
		}
		r.published.Add(ctx, 1, typeAttr)
	}()

	decode, ok := r.decoders[event.Type(typ)]
	if !ok {
		return fmt.Errorf("no decoder for event type %q", typ)
	}
	evt, err := decode(payload)
	if err != nil {
		return fmt.Errorf("decode %q: %w", typ, err)
	}
	if err := r.publisher.Publish(ctx, []event.Event{evt}); err != nil {
		return fmt.Errorf("publish %q: %w", typ, err)
	}
	return nil
}
