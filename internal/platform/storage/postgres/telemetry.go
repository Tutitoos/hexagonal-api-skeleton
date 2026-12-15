package postgres

import (
	"context"
	"fmt"
	"time"

	"github.com/exaring/otelpgx"
	"github.com/jackc/pgx/v5/pgxpool"
	"go.opentelemetry.io/otel/metric"

	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
)

// NewPool opens the connection pool with pgx query tracing, query metrics and pool statistics.
// otelpgx only records a query span when the context already carries a recording span, so background work
// (outbox polling, metric callbacks) never creates orphan root traces.
// Query parameters are never recorded in spans (they may carry personal data).
func NewPool(ctx context.Context, dsn string, tel telemetry.Telemetry) (*pgxpool.Pool, error) {
	cfg, err := pgxpool.ParseConfig(dsn)
	if err != nil {
		return nil, fmt.Errorf("parse postgres dsn: %w", err)
	}
	cfg.ConnConfig.Tracer = otelpgx.NewTracer(
		otelpgx.WithTracerProvider(tel.TracerProvider),
		otelpgx.WithMeterProvider(tel.MeterProvider),
	)
	pool, err := pgxpool.NewWithConfig(ctx, cfg)
	if err != nil {
		return nil, fmt.Errorf("postgres pool: %w", err)
	}
	if err := otelpgx.RecordStats(pool, otelpgx.WithStatsMeterProvider(tel.MeterProvider)); err != nil {
		pool.Close()
		return nil, fmt.Errorf("record pool stats: %w", err)
	}
	return pool, nil
}

// RegisterOutboxMetrics exposes how many events wait in the outbox and how old the oldest one is.
// Alert on outbox.oldest.age: a growing value means the relay is stuck (for example a poison event).
func RegisterOutboxMetrics(pool *pgxpool.Pool, tel telemetry.Telemetry) error {
	meter := tel.MeterProvider.Meter(instrumentationName)
	pending, err := meter.Int64ObservableGauge("outbox.pending", metric.WithDescription("Events waiting in the outbox."))
	if err != nil {
		return err
	}
	oldest, err := meter.Float64ObservableGauge("outbox.oldest.age", metric.WithUnit("s"),
		metric.WithDescription("Age of the oldest event waiting in the outbox."))
	if err != nil {
		return err
	}
	_, err = meter.RegisterCallback(func(ctx context.Context, o metric.Observer) error {
		ctx, cancel := context.WithTimeout(ctx, 2*time.Second)
		defer cancel()
		var n int64
		var age float64
		if err := pool.QueryRow(ctx,
			`SELECT count(*), coalesce(extract(epoch FROM now() - min(occurred_on)), 0)::float8
			   FROM outbox WHERE published_at IS NULL`).Scan(&n, &age); err != nil {
			return err
		}
		o.ObserveInt64(pending, n)
		o.ObserveFloat64(oldest, age)
		return nil
	}, pending, oldest)
	return err
}
