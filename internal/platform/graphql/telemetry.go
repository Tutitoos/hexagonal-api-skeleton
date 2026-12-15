package graphql

import (
	"context"
	"fmt"
	"time"

	"github.com/99designs/gqlgen/graphql"
	"github.com/vektah/gqlparser/v2/ast"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/hexagonal-api-skeleton/internal/platform/errcode"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
)

const instrumentationName = "github.com/example/hexagonal-api-skeleton/internal/platform/graphql"

// telemetryExtension creates one span and one duration sample per GraphQL operation.
//
// Cardinality: metrics are labelled with the operation type, the schema's root field (bounded by the schema)
// and the outcome. The client-chosen operation name goes only on the span. The query document and
// variables are never recorded: they may carry personal data.
type telemetryExtension struct {
	tracer   trace.Tracer
	duration metric.Float64Histogram
}

func newTelemetryExtension(t telemetry.Telemetry) (telemetryExtension, error) {
	h, err := t.MeterProvider.Meter(instrumentationName).Float64Histogram(
		"graphql.server.operation.duration",
		metric.WithUnit("s"),
		metric.WithDescription("Duration of GraphQL operations by type, root field and outcome."),
		metric.WithExplicitBucketBoundaries(0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10),
	)
	if err != nil {
		return telemetryExtension{}, fmt.Errorf("create graphql duration histogram: %w", err)
	}
	return telemetryExtension{tracer: t.TracerProvider.Tracer(instrumentationName), duration: h}, nil
}

// ExtensionName implements graphql.HandlerExtension.
func (telemetryExtension) ExtensionName() string { return "OpenTelemetry" }

// Validate implements graphql.HandlerExtension.
func (telemetryExtension) Validate(graphql.ExecutableSchema) error { return nil }

// InterceptResponse implements graphql.ResponseInterceptor.
func (e telemetryExtension) InterceptResponse(ctx context.Context, next graphql.ResponseHandler) *graphql.Response {
	opType, opName, rootField := operationInfo(ctx)
	ctx, span := e.tracer.Start(ctx, "graphql "+opType+" "+rootField, trace.WithAttributes(
		attribute.String("graphql.operation.type", opType),
		attribute.String("graphql.operation.name", opName),
		attribute.String("graphql.root_field", rootField),
	))
	defer span.End()

	start := time.Now()
	resp := next(ctx)

	outcome := "ok"
	if resp != nil {
		for i, gerr := range resp.Errors {
			code, _ := gerr.Extensions["code"].(string)
			if code == "" {
				code = string(errcode.Internal)
			}
			if i == 0 {
				outcome = code
			}
			span.AddEvent("graphql.error", trace.WithAttributes(attribute.String("graphql.error.code", code)))
			if code == string(errcode.Internal) {
				span.SetStatus(codes.Error, "internal error")
			}
		}
	}
	span.SetAttributes(attribute.String("app.outcome", outcome))
	e.duration.Record(ctx, time.Since(start).Seconds(), metric.WithAttributes(
		attribute.String("graphql.operation.type", opType),
		attribute.String("graphql.root_field", rootField),
		attribute.String("app.outcome", outcome),
	))
	return resp
}

// operationInfo extracts the operation type, name and first root field. Documents that failed to parse or
// validate yield "unknown" so metric labels stay bounded.
func operationInfo(ctx context.Context) (opType, opName, rootField string) {
	opType, rootField = "unknown", "unknown"
	if !graphql.HasOperationContext(ctx) {
		return
	}
	op := graphql.GetOperationContext(ctx).Operation
	if op == nil {
		return
	}
	opType, opName = string(op.Operation), op.Name
	if len(op.SelectionSet) > 0 {
		if f, ok := op.SelectionSet[0].(*ast.Field); ok && f.Definition != nil {
			rootField = f.Name
		}
	}
	return
}
