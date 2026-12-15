package example

import (
	"context"
	"errors"
	"io"
	"net/http"
	"os"
	"strings"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

type doerFunc func(*http.Request) (*http.Response, error)

func (f doerFunc) Do(r *http.Request) (*http.Response, error) { return f(r) }

func respond(status int, body string) doerFunc {
	return func(*http.Request) (*http.Response, error) {
		return &http.Response{StatusCode: status, Body: io.NopCloser(strings.NewReader(body))}, nil
	}
}

func newSource(t *testing.T, doer Doer) *Source {
	t.Helper()
	source, err := New(Config{BaseURL: "https://provider.example/api"}, doer)
	require.NoError(t, err)
	return source
}

func runCode(source *Source, code string) (domain.Result, error) {
	return source.Run(context.Background(), domain.Job{Payload: map[string]string{"code": code}})
}

func TestParsesTheSavedProviderResponse(t *testing.T) {
	fixture, err := os.ReadFile("testdata/item.json")
	require.NoError(t, err)

	result, err := runCode(newSource(t, respond(200, string(fixture))), "AB-123")

	require.NoError(t, err)
	assert.Equal(t, map[string]string{"code": "AB-123", "title": "Sample item", "status": "active"}, result.Data)
}

func TestOutcomesMapToStableCodes(t *testing.T) {
	tests := []struct {
		name          string
		doer          Doer
		wantCode      string
		wantRetryable bool
	}{
		{"not found", respond(404, ""), "not_found", false},
		{"blocked", respond(403, ""), "blocked", true},
		{"rate limited", respond(429, ""), "blocked", true},
		{"provider failing", respond(503, ""), "unavailable", true},
		{"unexpected status", respond(418, ""), "unexpected_status", false},
		{"not json", respond(200, "<html>captcha</html>"), "parse_error", false},
		{"answer about another item", respond(200, `{"code":"ZZ-9","title":"Other"}`), "parse_error", false},
		{"transport failure", doerFunc(func(*http.Request) (*http.Response, error) {
			return nil, errors.New("dial tcp: https://provider.example/api/items/AB-123")
		}), "unavailable", true},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			_, err := runCode(newSource(t, tc.doer), "AB-123")

			var sourceErr *domain.SourceError
			require.ErrorAs(t, err, &sourceErr)
			assert.Equal(t, tc.wantCode, sourceErr.Code)
			assert.Equal(t, tc.wantRetryable, sourceErr.Retryable)
			assert.NotContains(t, sourceErr.Message, "provider.example", "messages never carry URLs")
		})
	}
}

func TestJobInputCannotChangeWhereTheSourceConnects(t *testing.T) {
	var requested []string
	source := newSource(t, doerFunc(func(r *http.Request) (*http.Response, error) {
		requested = append(requested, r.URL.String())
		return &http.Response{StatusCode: 404, Body: io.NopCloser(strings.NewReader(""))}, nil
	}))

	for _, code := range []string{"../admin", "a/b", "https://evil.example", "AB 1", "", strings.Repeat("A", 33)} {
		_, err := runCode(source, code)
		var sourceErr *domain.SourceError
		require.ErrorAs(t, err, &sourceErr, code)
		assert.Equal(t, "invalid_input", sourceErr.Code, code)
	}
	assert.Empty(t, requested, "an invalid job must not reach the network")
}

func TestRunStopsWhenTheContextIsCancelled(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	source := newSource(t, doerFunc(func(r *http.Request) (*http.Response, error) { return nil, r.Context().Err() }))

	_, err := source.Run(ctx, domain.Job{Payload: map[string]string{"code": "AB-1"}})

	require.ErrorIs(t, err, context.Canceled, "cancellation is not a provider outage and must not be retried")
}

func TestNewRequiresHTTPS(t *testing.T) {
	_, err := New(Config{BaseURL: "http://provider.example"}, nil)
	require.Error(t, err)
}

// TestLiveExample hits the real provider. Opt in with EXAMPLE_LIVE_CHECK=1 and EXAMPLE_LIVE_URL;
// it never runs in CI because a provider changing its page must not break an unrelated build.
func TestLiveExample(t *testing.T) {
	if os.Getenv("EXAMPLE_LIVE_CHECK") != "1" {
		t.Skip("set EXAMPLE_LIVE_CHECK=1, EXAMPLE_LIVE_URL and EXAMPLE_LIVE_CODE to run")
	}
	source, err := New(Config{BaseURL: os.Getenv("EXAMPLE_LIVE_URL")}, nil)
	require.NoError(t, err)
	result, err := runCode(source, os.Getenv("EXAMPLE_LIVE_CODE"))
	require.NoError(t, err)
	t.Logf("live result: %v", result.Data)
}
