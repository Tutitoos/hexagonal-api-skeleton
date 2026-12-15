package server_test

import (
	"context"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"
	oteltrace "go.opentelemetry.io/otel/trace"

	"github.com/example/hexagonal-api-skeleton/internal/creating"
	"github.com/example/hexagonal-api-skeleton/internal/platform/auth/jwt"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql"
	"github.com/example/hexagonal-api-skeleton/internal/platform/server"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry/telemetrytest"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/command/commandmocks"
	"github.com/example/hexagonal-api-skeleton/kit/query/querymocks"
)

var (
	log    = slog.New(slog.NewTextHandler(io.Discard, nil))
	jwtCfg = jwt.Config{Secret: []byte("0123456789abcdef0123456789abcdef"), Issuer: "i", Audience: "a"}
)

func verifier(t *testing.T) *jwt.Verifier {
	t.Helper()
	v, err := jwt.NewVerifier(jwtCfg)
	require.NoError(t, err)
	return v
}

func newServer(t *testing.T, local bool) http.Handler {
	gql := http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(http.StatusTeapot) })
	return server.New(server.Config{Local: local}, gql, verifier(t), telemetry.Noop(), log).Handler()
}

func do(h http.Handler, method, path, body string, headers ...string) *httptest.ResponseRecorder {
	rec := httptest.NewRecorder()
	req := httptest.NewRequest(method, path, strings.NewReader(body))
	req.Header.Set("Content-Type", "application/json")
	for i := 0; i+1 < len(headers); i += 2 {
		req.Header.Set(headers[i], headers[i+1])
	}
	h.ServeHTTP(rec, req)
	return rec
}

func TestRoutes(t *testing.T) {
	tests := []struct {
		name         string
		local        bool
		method, path string
		wantStatus   int
	}{
		{"health is public", false, http.MethodGet, "/health", http.StatusOK},
		{"graphql", false, http.MethodPost, "/graphql", http.StatusTeapot},
		{"playground off in production", false, http.MethodGet, "/playground", http.StatusNotFound},
		{"playground on locally", true, http.MethodGet, "/playground", http.StatusOK},
		{"no REST business endpoints", false, http.MethodPost, "/courses", http.StatusNotFound},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			assert.Equal(t, tt.wantStatus, do(newServer(t, tt.local), tt.method, tt.path, "").Code)
		})
	}
}

func TestBadTokensAreRejectedBeforeGraphQL(t *testing.T) {
	expired, err := jwt.Issue(jwtCfg, auth.Principal{Subject: "u1"}, -time.Hour)
	require.NoError(t, err)

	for name, header := range map[string]string{
		"expired token": "Bearer " + expired,
		"garbage token": "Bearer nope",
		"wrong scheme":  "Basic dTpw",
		"empty bearer":  "Bearer ",
	} {
		t.Run(name, func(t *testing.T) {
			rec := do(newServer(t, false), http.MethodPost, "/graphql", "{}", "Authorization", header)

			assert.Equal(t, http.StatusUnauthorized, rec.Code)
			assert.Contains(t, rec.Body.String(), "UNAUTHENTICATED")
			assert.NotEmpty(t, rec.Header().Get("WWW-Authenticate"))
		})
	}
}

// End to end through Gin + JWT + GraphQL + application handler (buses mocked below the resolver).
func TestPrincipalTravelsFromTokenToTheCommandBus(t *testing.T) {
	token, err := jwt.Issue(jwtCfg, auth.Principal{Subject: "author-1", Roles: []string{auth.RoleAuthor}}, time.Minute)
	require.NoError(t, err)

	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
	cb.On("Dispatch", mock.MatchedBy(func(ctx context.Context) bool {
		p, ok := auth.FromContext(ctx)
		return ok && p.Subject == "author-1" && p.HasRole(auth.RoleAuthor)
	}), creating.NewCourseCommand("c1", "Go", "10h", "author-1")).Return(nil)
	gql, err := graphql.NewHandler(cb, qb, graphql.Config{ComplexityLimit: 100, RequestTimeout: time.Second}, telemetry.Noop(), log)
	require.NoError(t, err)
	h := server.New(server.Config{}, gql, verifier(t), telemetry.Noop(), log).Handler()

	rec := do(h, http.MethodPost, "/graphql",
		`{"query":"mutation { createCourse(input:{id:\"c1\",name:\"Go\",duration:\"10h\",authorId:\"author-1\"}) { id } }"}`,
		"Authorization", "Bearer "+token)

	assert.Equal(t, http.StatusOK, rec.Code)
	assert.Contains(t, rec.Body.String(), `"id":"c1"`)
}

// One trace across Gin, GraphQL and the command bus, continuing the caller's W3C traceparent.
func TestTraceContinuesAcrossTheLayers(t *testing.T) {
	const traceID, callerSpanID = "4bf92f3577b34da6a3ce929d0e0e4736", "00f067aa0ba902b7"
	rec := telemetrytest.New()
	token, err := jwt.Issue(jwtCfg, auth.Principal{Subject: "root", Roles: []string{auth.RoleAdmin}}, time.Minute)
	require.NoError(t, err)

	rawCommands, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
	rawCommands.On("Dispatch", mock.Anything, mock.Anything).Return(nil)
	commands, err := telemetry.InstrumentCommandBus(rawCommands, rec.Telemetry)
	require.NoError(t, err)
	gql, err := graphql.NewHandler(commands, qb, graphql.Config{ComplexityLimit: 100, RequestTimeout: time.Second}, rec.Telemetry, log)
	require.NoError(t, err)
	h := server.New(server.Config{}, gql, verifier(t), rec.Telemetry, log).Handler()

	rec1 := do(h, http.MethodPost, "/graphql",
		`{"query":"mutation { registerAuthor(input:{id:\"a1\",name:\"Ann\"}) { id } }"}`,
		"Authorization", "Bearer "+token, "traceparent", "00-"+traceID+"-"+callerSpanID+"-01")
	require.Equal(t, http.StatusOK, rec1.Code)

	httpSpan := rec.Span(t, "POST /graphql")
	gqlSpan := rec.Span(t, "graphql mutation registerAuthor")
	cmdSpan := rec.Span(t, "command command.registering.author")
	for _, s := range []interface{ SpanContext() oteltrace.SpanContext }{httpSpan, gqlSpan, cmdSpan} {
		assert.Equal(t, traceID, s.SpanContext().TraceID().String(), "all spans share the caller's trace")
	}
	assert.Equal(t, callerSpanID, httpSpan.Parent().SpanID().String(), "server span is a child of the caller's span")
	assert.Equal(t, httpSpan.SpanContext().SpanID(), gqlSpan.Parent().SpanID())
	assert.Equal(t, gqlSpan.SpanContext().SpanID(), cmdSpan.Parent().SpanID())
}

func TestHealthProbesAreNotTraced(t *testing.T) {
	rec := telemetrytest.New()
	gql := http.HandlerFunc(func(http.ResponseWriter, *http.Request) {})
	h := server.New(server.Config{}, gql, verifier(t), rec.Telemetry, log).Handler()

	require.Equal(t, http.StatusOK, do(h, http.MethodGet, "/health", "").Code)

	assert.Empty(t, rec.Spans())
}
