// Package telemetry sets up OpenTelemetry (traces + metrics) and holds the decorators that instrument the
// application without the domain or application layers importing OpenTelemetry.
//
// Providers are injected (Telemetry), never read from globals, so tests can use in-memory ones.
package telemetry

import (
	"context"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"os"

	"go.opentelemetry.io/otel"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/exporters/otlp/otlpmetric/otlpmetricgrpc"
	"go.opentelemetry.io/otel/exporters/otlp/otlptrace/otlptracegrpc"
	"go.opentelemetry.io/otel/exporters/stdout/stdoutmetric"
	"go.opentelemetry.io/otel/exporters/stdout/stdouttrace"
	"go.opentelemetry.io/otel/metric"
	metricnoop "go.opentelemetry.io/otel/metric/noop"
	"go.opentelemetry.io/otel/propagation"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/resource"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/trace"
	tracenoop "go.opentelemetry.io/otel/trace/noop"
)

// Telemetry bundles the providers every instrumented component receives.
type Telemetry struct {
	TracerProvider trace.TracerProvider
	MeterProvider  metric.MeterProvider
	Propagator     propagation.TextMapPropagator
	ServiceName    string
}

// Noop returns a Telemetry that records nothing but still propagates W3C trace context.
func Noop() Telemetry {
	return Telemetry{
		TracerProvider: tracenoop.NewTracerProvider(),
		MeterProvider:  metricnoop.NewMeterProvider(),
		Propagator:     propagation.NewCompositeTextMapPropagator(propagation.TraceContext{}, propagation.Baggage{}),
		ServiceName:    "noop",
	}
}

// Config configures Setup. OTLP endpoint, headers, TLS and metric interval come from the standard
// OTEL_EXPORTER_OTLP_* and OTEL_METRIC_EXPORT_INTERVAL environment variables.
type Config struct {
	Enabled        bool
	Exporter       string // "otlp" (gRPC) or "stdout"
	ServiceName    string
	ServiceVersion string
	Environment    string
	SampleRatio    float64   // 0..1, parent-based
	Stdout         io.Writer // destination of the stdout exporter; nil means os.Stdout
}

// Setup builds the providers and returns a shutdown function that must run before exit to flush data.
// When disabled it returns Noop and a no-op shutdown.
func Setup(ctx context.Context, cfg Config, log *slog.Logger) (Telemetry, func(context.Context) error, error) {
	if !cfg.Enabled {
		t := Noop()
		t.ServiceName = cfg.ServiceName
		return t, func(context.Context) error { return nil }, nil
	}
	if cfg.SampleRatio < 0 || cfg.SampleRatio > 1 {
		return Telemetry{}, nil, fmt.Errorf("sample ratio must be between 0 and 1, got %v", cfg.SampleRatio)
	}

	res, err := resource.New(
		ctx,
		resource.WithAttributes(
			attribute.String("service.name", cfg.ServiceName),
			attribute.String("service.version", cfg.ServiceVersion),
			attribute.String("deployment.environment.name", cfg.Environment),
		),
		resource.WithFromEnv(), // OTEL_RESOURCE_ATTRIBUTES override the defaults above
		resource.WithTelemetrySDK(),
	)
	if err != nil {
		return Telemetry{}, nil, fmt.Errorf("telemetry resource: %w", err)
	}

	spanExp, metricExp, err := exporters(ctx, cfg)
	if err != nil {
		return Telemetry{}, nil, err
	}

	tp := sdktrace.NewTracerProvider(
		sdktrace.WithResource(res),
		sdktrace.WithBatcher(spanExp),
		sdktrace.WithSampler(sdktrace.ParentBased(sdktrace.TraceIDRatioBased(cfg.SampleRatio))),
	)
	mp := sdkmetric.NewMeterProvider(
		sdkmetric.WithResource(res),
		sdkmetric.WithReader(sdkmetric.NewPeriodicReader(metricExp)),
	)
	prop := propagation.NewCompositeTextMapPropagator(propagation.TraceContext{}, propagation.Baggage{})

	// Globals only for third-party libraries; our code uses the injected providers.
	otel.SetTracerProvider(tp)
	otel.SetMeterProvider(mp)
	otel.SetTextMapPropagator(prop)
	otel.SetErrorHandler(otel.ErrorHandlerFunc(func(err error) { log.Error("opentelemetry", "error", err) }))

	shutdown := func(ctx context.Context) error {
		return errors.Join(tp.Shutdown(ctx), mp.Shutdown(ctx))
	}
	return Telemetry{TracerProvider: tp, MeterProvider: mp, Propagator: prop, ServiceName: cfg.ServiceName}, shutdown, nil
}

func exporters(ctx context.Context, cfg Config) (sdktrace.SpanExporter, sdkmetric.Exporter, error) {
	switch cfg.Exporter {
	case "otlp":
		s, err := otlptracegrpc.New(ctx)
		if err != nil {
			return nil, nil, fmt.Errorf("otlp trace exporter: %w", err)
		}
		m, err := otlpmetricgrpc.New(ctx)
		if err != nil {
			return nil, nil, fmt.Errorf("otlp metric exporter: %w", err)
		}
		return s, m, nil
	case "stdout":
		var w io.Writer = os.Stdout
		if cfg.Stdout != nil {
			w = cfg.Stdout
		}
		s, err := stdouttrace.New(stdouttrace.WithWriter(w))
		if err != nil {
			return nil, nil, err
		}
		m, err := stdoutmetric.New(stdoutmetric.WithWriter(w))
		if err != nil {
			return nil, nil, err
		}
		return s, m, nil
	default:
		return nil, nil, fmt.Errorf("unknown telemetry exporter %q (use otlp or stdout)", cfg.Exporter)
	}
}
