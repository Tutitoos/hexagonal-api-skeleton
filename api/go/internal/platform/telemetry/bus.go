package telemetry

import (
	"context"
	"fmt"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/hexagonal-api-skeleton/internal/platform/errcode"
	"github.com/example/hexagonal-api-skeleton/kit/command"
	"github.com/example/hexagonal-api-skeleton/kit/query"
)

const instrumentationName = "github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"

// observer records one span and one duration sample per command or query.
type observer struct {
	kind     string // "command" or "query"
	tracer   trace.Tracer
	duration metric.Float64Histogram
}

func newObserver(t Telemetry, kind string) (observer, error) {
	h, err := t.MeterProvider.Meter(instrumentationName).Float64Histogram(
		"app."+kind+".duration",
		metric.WithUnit("s"),
		metric.WithDescription("Duration of application "+kind+"s by type and outcome."),
		metric.WithExplicitBucketBoundaries(0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10),
	)
	if err != nil {
		return observer{}, fmt.Errorf("create %s duration histogram: %w", kind, err)
	}
	return observer{kind: kind, tracer: t.TracerProvider.Tracer(instrumentationName), duration: h}, nil
}

// observe runs fn inside a span. Business errors (not found, forbidden...) are recorded but do not mark
// the span as failed: only INTERNAL errors do. The metric outcome is "ok" or the error code (low cardinality).
func (o observer) observe(ctx context.Context, typ string, fn func(context.Context) error) error {
	typeAttr := attribute.String("app."+o.kind+".type", typ)
	ctx, span := o.tracer.Start(ctx, o.kind+" "+typ, trace.WithAttributes(typeAttr))
	defer span.End()

	start := time.Now()
	err := fn(ctx)

	outcome := "ok"
	if err != nil {
		code := errcode.Of(err)
		outcome = string(code)
		span.RecordError(err)
		if code == errcode.Internal {
			span.SetStatus(codes.Error, "internal error")
		}
	}
	outcomeAttr := attribute.String("app.outcome", outcome)
	span.SetAttributes(outcomeAttr)
	o.duration.Record(ctx, time.Since(start).Seconds(), metric.WithAttributes(typeAttr, outcomeAttr))
	return err
}

type commandBus struct {
	next command.Bus
	obs  observer
}

// InstrumentCommandBus decorates next with a span and a duration metric per dispatched command.
func InstrumentCommandBus(next command.Bus, t Telemetry) (command.Bus, error) {
	obs, err := newObserver(t, "command")
	if err != nil {
		return nil, err
	}
	return commandBus{next: next, obs: obs}, nil
}

// Dispatch implements command.Bus.
func (b commandBus) Dispatch(ctx context.Context, cmd command.Command) error {
	return b.obs.observe(ctx, string(cmd.Type()), func(ctx context.Context) error { return b.next.Dispatch(ctx, cmd) })
}

// Register implements command.Bus.
func (b commandBus) Register(t command.Type, h command.Handler) { b.next.Register(t, h) }

type queryBus struct {
	next query.Bus
	obs  observer
}

// InstrumentQueryBus decorates next with a span and a duration metric per asked query.
func InstrumentQueryBus(next query.Bus, t Telemetry) (query.Bus, error) {
	obs, err := newObserver(t, "query")
	if err != nil {
		return nil, err
	}
	return queryBus{next: next, obs: obs}, nil
}

// Ask implements query.Bus.
func (b queryBus) Ask(ctx context.Context, q query.Query) (query.Response, error) {
	var res query.Response
	err := b.obs.observe(ctx, string(q.Type()), func(ctx context.Context) error {
		var err error
		res, err = b.next.Ask(ctx, q)
		return err
	})
	return res, err
}

// Register implements query.Bus.
func (b queryBus) Register(t query.Type, h query.Handler) { b.next.Register(t, h) }
