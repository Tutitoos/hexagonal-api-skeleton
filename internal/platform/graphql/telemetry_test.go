package graphql_test

import (
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry/telemetrytest"
	"github.com/example/hexagonal-api-skeleton/kit/command/commandmocks"
	"github.com/example/hexagonal-api-skeleton/kit/query/querymocks"
)

const durationMetric = "graphql.server.operation.duration"

func instrumented(t *testing.T, cb *commandmocks.Bus, qb *querymocks.Bus, rec *telemetrytest.Recorder) func(string, any) error {
	t.Helper()
	c := newClientWith(t, cb, qb, graphql.Config{ComplexityLimit: 100, RequestTimeout: time.Second}, rec.Telemetry)
	return func(q string, resp any) error { return c.Post(q, resp) }
}

func TestOperationSpanAndMetric(t *testing.T) {
	rec := telemetrytest.New()
	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
	cb.On("Dispatch", mock.Anything, mock.Anything).Return(nil)
	post := instrumented(t, cb, qb, rec)

	var resp any
	require.NoError(t, post(`mutation Create { createCourse(input:{id:"c1", name:"Go", duration:"1h", authorId:"a1"}) { id } }`, &resp))

	span := rec.Span(t, "graphql mutation createCourse")
	assert.Equal(t, "mutation", telemetrytest.Attr(span, "graphql.operation.type"))
	assert.Equal(t, "Create", telemetrytest.Attr(span, "graphql.operation.name"), "client operation name goes on the span")
	assert.Equal(t, "ok", telemetrytest.Attr(span, "app.outcome"))
	assert.Equal(t, codes.Unset, span.Status().Code)

	assert.EqualValues(t, 1, rec.HistogramCount(t, durationMetric,
		attribute.String("graphql.operation.type", "mutation"),
		attribute.String("graphql.root_field", "createCourse"),
		attribute.String("app.outcome", "ok")))
}

func TestOperationOutcomeFollowsTheErrorCode(t *testing.T) {
	tests := []struct {
		name       string
		err        error
		wantCode   string
		wantStatus codes.Code
	}{
		{"business error is not a span failure", mooc.ErrAuthorNotFound, "NOT_FOUND", codes.Unset},
		{"internal error fails the span", assert.AnError, "INTERNAL", codes.Error},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			rec := telemetrytest.New()
			cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
			cb.On("Dispatch", mock.Anything, mock.Anything).Return(tt.err)

			var resp any
			_ = instrumented(t, cb, qb, rec)(`mutation { createCourse(input:{id:"c1", name:"Go", duration:"1h", authorId:"a1"}) { id } }`, &resp)

			span := rec.Span(t, "graphql mutation createCourse")
			assert.Equal(t, tt.wantCode, telemetrytest.Attr(span, "app.outcome"))
			assert.Equal(t, tt.wantStatus, span.Status().Code)
			assert.EqualValues(t, 1, rec.HistogramCount(t, durationMetric,
				attribute.String("graphql.operation.type", "mutation"),
				attribute.String("graphql.root_field", "createCourse"),
				attribute.String("app.outcome", tt.wantCode)))
		})
	}
}

func TestInvalidDocumentsDoNotCreateNewMetricSeries(t *testing.T) {
	rec := telemetrytest.New()
	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)

	var resp any
	err := instrumented(t, cb, qb, rec)(`{ totallyMadeUpField(secret: "s3cr3t") }`, &resp)

	require.Error(t, err)
	span := rec.Span(t, "graphql unknown unknown")
	for _, kv := range span.Attributes() {
		assert.NotContains(t, kv.Value.String(), "s3cr3t", "document and variables must not be recorded")
		assert.NotContains(t, kv.Value.String(), "totallyMadeUpField", "client-controlled names must not become labels")
	}
}
