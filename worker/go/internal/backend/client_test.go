package backend

import (
	"context"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

const token = "service-token-123456"

func newClient(t *testing.T, handler http.HandlerFunc) *Client {
	t.Helper()
	server := httptest.NewServer(handler)
	t.Cleanup(server.Close)
	client, err := New(Config{BaseURL: server.URL, Token: token})
	require.NoError(t, err)
	return client
}

func TestRequestsCarryTheTokenInTheHeaderOnly(t *testing.T) {
	var gotAuth, gotQuery, gotPath string
	client := newClient(t, func(w http.ResponseWriter, r *http.Request) {
		gotAuth, gotQuery, gotPath = r.Header.Get("Authorization"), r.URL.RawQuery, r.URL.EscapedPath()
		w.WriteHeader(http.StatusNoContent)
	})

	require.NoError(t, client.RenewLease(context.Background(), "run/with slash"))

	assert.Equal(t, "Bearer "+token, gotAuth)
	assert.Empty(t, gotQuery)
	assert.Equal(t, "/internal/runs/run%2Fwith%20slash/heartbeat", gotPath, "run ids are path-escaped")
}

func TestStatusCodesMapToTheErrorsTheSchedulerBranchesOn(t *testing.T) {
	tests := []struct {
		name   string
		status int
		call   func(*Client) error
		is     error
		retry  bool
	}{
		{"heartbeat 409 is a lost lease", 409, func(c *Client) error { return c.RenewLease(context.Background(), "r") }, domain.ErrLeaseLost, false},
		{"heartbeat 404 is a lost lease", 404, func(c *Client) error { return c.RenewLease(context.Background(), "r") }, domain.ErrLeaseLost, false},
		{"complete 409 is a conflict", 409, func(c *Client) error { return c.Complete(context.Background(), "r", domain.CompleteRequest{}) }, domain.ErrConflict, false},
		{"claim 204 is no job", 204, func(c *Client) error { _, err := c.Claim(context.Background(), domain.ClaimRequest{}); return err }, domain.ErrNoJob, false},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			client := newClient(t, func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(tc.status) })
			require.ErrorIs(t, tc.call(client), tc.is)
		})
	}
}

func TestServerAndRateLimitErrorsAreRetryableClientErrorsAreNot(t *testing.T) {
	for status, wantRetryable := range map[int]bool{500: true, 503: true, 429: true, 400: false, 422: false} {
		client := newClient(t, func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(status) })

		err := client.Fail(context.Background(), "r", domain.RunFailure{})

		var backendErr *domain.BackendError
		require.ErrorAs(t, err, &backendErr)
		assert.Equal(t, wantRetryable, backendErr.IsRetryable(), "status %d", status)
		assert.Equal(t, status, backendErr.Status)
	}
}

func TestErrorsNeverContainTheURLOrTheToken(t *testing.T) {
	server := httptest.NewServer(http.NotFoundHandler())
	url := server.URL
	server.Close() // nothing listens: a transport error
	client, err := New(Config{BaseURL: url, Token: token})
	require.NoError(t, err)

	err = client.Reconcile(context.Background())

	require.Error(t, err)
	assert.NotContains(t, err.Error(), url)
	assert.NotContains(t, err.Error(), token)
	var backendErr *domain.BackendError
	require.ErrorAs(t, err, &backendErr)
	assert.True(t, backendErr.IsRetryable(), "a transport failure is worth retrying")
}

func TestRedirectsAreNotFollowed(t *testing.T) {
	var followed bool
	other := httptest.NewServer(http.HandlerFunc(func(http.ResponseWriter, *http.Request) { followed = true }))
	defer other.Close()
	client := newClient(t, func(w http.ResponseWriter, r *http.Request) { http.Redirect(w, r, other.URL, http.StatusFound) })

	err := client.Reconcile(context.Background())

	require.Error(t, err)
	assert.False(t, followed, "the service token must not be sent anywhere a redirect points")
}

func TestClaimRejectsJobsWithoutIdentity(t *testing.T) {
	client := newClient(t, func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write([]byte(`{"jobs":[{"id":"","source":"x"}]}`))
	})

	_, err := client.Claim(context.Background(), domain.ClaimRequest{})

	require.Error(t, err)
}

func TestClaimDecodesJobs(t *testing.T) {
	client := newClient(t, func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write([]byte(`{"jobs":[{"id":"7","runId":"r7","source":"example","trigger":"manual","payload":{"code":"AB-1"}}]}`))
	})

	jobs, err := client.Claim(context.Background(), domain.ClaimRequest{Limit: 1})

	require.NoError(t, err)
	require.Len(t, jobs, 1)
	assert.Equal(t, "AB-1", jobs[0].Payload["code"])
	assert.Equal(t, domain.TriggerManual, jobs[0].Trigger)
}

func TestNewValidatesItsInputs(t *testing.T) {
	for name, cfg := range map[string]Config{
		"no token":       {BaseURL: "https://b.example", Token: ""},
		"relative url":   {BaseURL: "/internal", Token: token},
		"unsupported":    {BaseURL: "ftp://b.example", Token: token},
		"missing scheme": {BaseURL: "b.example", Token: token},
	} {
		_, err := New(cfg)
		assert.Error(t, err, name)
	}
}
