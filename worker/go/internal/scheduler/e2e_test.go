package scheduler_test

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/backend"
	"github.com/example/worker-skeleton/internal/events"
	"github.com/example/worker-skeleton/internal/retry"
	"github.com/example/worker-skeleton/internal/scheduler"
	"github.com/example/worker-skeleton/internal/sources/example"
)

// fakeBackendServer speaks the backend protocol in memory: it hands out one job, records every
// write, and checks the service token on each request.
type fakeBackendServer struct {
	mu       sync.Mutex
	served   bool
	writes   map[string]json.RawMessage
	badToken int
}

func (f *fakeBackendServer) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if r.Header.Get("Authorization") != "Bearer e2e-service-token-1" {
		f.badToken++
		w.WriteHeader(http.StatusUnauthorized)
		return
	}
	switch r.URL.Path {
	case "/internal/jobs/claim":
		var request struct{ Mode string }
		_ = json.NewDecoder(r.Body).Decode(&request)
		if request.Mode == "manual" && !f.served {
			f.served = true
			_, _ = w.Write([]byte(`{"jobs":[{"id":"7","runId":"r7","source":"example","trigger":"manual","payload":{"code":"ab-123"}}]}`))
			return
		}
		w.WriteHeader(http.StatusNoContent)
	case "/internal/runs/r7/status":
		_, _ = w.Write([]byte(`{"status":"running"}`))
	case "/internal/runs/r7/result", "/internal/runs/r7/complete", "/internal/runs/r7/fail":
		var body json.RawMessage
		_ = json.NewDecoder(r.Body).Decode(&body)
		f.writes[r.URL.Path] = body
		w.WriteHeader(http.StatusNoContent)
	default:
		w.WriteHeader(http.StatusNoContent)
	}
}

func (f *fakeBackendServer) wrote(path string) (json.RawMessage, bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	body, ok := f.writes[path]
	return body, ok
}

// Runs the real HTTP backend client, scheduler, event sink and example source against fakes of the
// two network edges (backend and provider), so wiring mistakes show up here and not in production.
func TestJobFlowsFromClaimToResultOverHTTP(t *testing.T) {
	server := &fakeBackendServer{writes: map[string]json.RawMessage{}}
	backendHTTP := httptest.NewServer(server)
	defer backendHTTP.Close()
	provider := httptest.NewTLSServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		assert.Equal(t, "/api/items/ab-123", r.URL.Path)
		_, _ = w.Write([]byte(`{"code":"AB-123","title":"Sample","status":"ACTIVE"}`))
	}))
	defer provider.Close()

	client, err := backend.New(backend.Config{BaseURL: backendHTTP.URL, Token: "e2e-service-token-1"})
	require.NoError(t, err)
	source, err := example.New(example.Config{BaseURL: provider.URL + "/api"}, provider.Client())
	require.NoError(t, err)
	worker := scheduler.New(scheduler.Config{
		WorkerID: "e2e", Workers: 1, PollInterval: 10 * time.Millisecond, CancelPollInterval: 10 * time.Millisecond,
		LeaseRenewInterval: 10 * time.Millisecond, Retry: retry.Policy{MaxAttempts: 1},
	}, client, events.NewBackendSink(client, nil), nil)
	require.NoError(t, worker.Register(source))

	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan struct{})
	go func() { _ = worker.Run(ctx); close(done) }()
	defer func() { cancel(); <-done }()

	require.Eventually(t, func() bool { _, ok := server.wrote("/internal/runs/r7/complete"); return ok }, 3*time.Second, 10*time.Millisecond)

	result, _ := server.wrote("/internal/runs/r7/result")
	assert.JSONEq(t, `{"source":"example","data":{"code":"AB-123","title":"Sample","status":"active"}}`, string(result))
	_, failed := server.wrote("/internal/runs/r7/fail")
	assert.False(t, failed)
	server.mu.Lock()
	defer server.mu.Unlock()
	assert.Zero(t, server.badToken, "every request must carry the service token")
}
