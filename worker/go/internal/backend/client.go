// Package backend is the HTTP adapter for the system of record that owns jobs, leases and results.
// Every call is authenticated with a service token in the Authorization header, never in the URL.
package backend

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
)

const maxResponseBytes = 1 << 20

type Config struct {
	BaseURL    string
	Token      string
	Timeout    time.Duration
	HTTPClient *http.Client // optional; tests inject one
}

type Client struct {
	base  *url.URL
	token string
	http  *http.Client
}

func New(cfg Config) (*Client, error) {
	base, err := url.Parse(strings.TrimSpace(cfg.BaseURL))
	if err != nil || (base.Scheme != "http" && base.Scheme != "https") || base.Host == "" {
		return nil, errors.New("backend URL must be an absolute http(s) URL")
	}
	if cfg.Token == "" {
		return nil, errors.New("backend service token is required")
	}
	client := cfg.HTTPClient
	if client == nil {
		client = &http.Client{
			Timeout: cmpOr(cfg.Timeout, 15*time.Second),
			// The token must never follow a redirect to another place.
			CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse },
		}
	}
	return &Client{base: base, token: cfg.Token, http: client}, nil
}

func cmpOr(value, fallback time.Duration) time.Duration {
	if value <= 0 {
		return fallback
	}
	return value
}

func runPath(runID, action string) string {
	return "/internal/runs/" + url.PathEscape(runID) + "/" + action
}

func (c *Client) Reconcile(ctx context.Context) error {
	return c.do(ctx, "reconcile", http.MethodPost, "/internal/jobs/reconcile", nil, nil, nil)
}

func (c *Client) Claim(ctx context.Context, request domain.ClaimRequest) ([]domain.Job, error) {
	var response struct {
		Jobs []domain.Job `json:"jobs"`
	}
	err := c.do(ctx, "claim", http.MethodPost, "/internal/jobs/claim", request, &response, map[int]error{http.StatusNoContent: domain.ErrNoJob})
	if err != nil {
		return nil, err
	}
	for _, job := range response.Jobs {
		if job.ID == "" || job.Source == "" {
			return nil, &domain.BackendError{Operation: "claim", Status: http.StatusOK, Err: errors.New("claimed job without id or source")}
		}
	}
	return response.Jobs, nil
}

// A run the backend no longer knows or has handed to someone else is a lost lease.
var lost = map[int]error{http.StatusNotFound: domain.ErrLeaseLost, http.StatusConflict: domain.ErrLeaseLost, http.StatusGone: domain.ErrLeaseLost}

func (c *Client) RenewLease(ctx context.Context, runID string) error {
	return c.do(ctx, "heartbeat", http.MethodPost, runPath(runID, "heartbeat"), nil, nil, lost)
}

func (c *Client) Status(ctx context.Context, runID string) (domain.RunStatus, error) {
	var status domain.RunStatus
	err := c.do(ctx, "status", http.MethodGet, runPath(runID, "status"), nil, &status, lost)
	return status, err
}

var writeMapping = map[int]error{http.StatusNotFound: domain.ErrLeaseLost, http.StatusConflict: domain.ErrConflict}

func (c *Client) SendEvent(ctx context.Context, runID string, event domain.Event) error {
	return c.do(ctx, "event", http.MethodPost, runPath(runID, "events"), event, nil, writeMapping)
}

func (c *Client) SendResult(ctx context.Context, runID string, result domain.Result) error {
	return c.do(ctx, "result", http.MethodPost, runPath(runID, "result"), result, nil, writeMapping)
}

func (c *Client) Complete(ctx context.Context, runID string, request domain.CompleteRequest) error {
	return c.do(ctx, "complete", http.MethodPost, runPath(runID, "complete"), request, nil, writeMapping)
}

func (c *Client) Fail(ctx context.Context, runID string, failure domain.RunFailure) error {
	return c.do(ctx, "fail", http.MethodPost, runPath(runID, "fail"), failure, nil, writeMapping)
}

func (c *Client) Cancel(ctx context.Context, runID string) error {
	return c.do(ctx, "cancel", http.MethodPost, runPath(runID, "cancel"), nil, nil, writeMapping)
}

// do performs one request. `mapped` turns specific statuses into the domain errors callers branch
// on; every other non-2xx becomes a *domain.BackendError that says only operation and status.
func (c *Client) do(ctx context.Context, operation, method, path string, in, out any, mapped map[int]error) error {
	var body io.Reader
	if in != nil {
		payload, err := json.Marshal(in)
		if err != nil {
			return fmt.Errorf("encode %s request: %w", operation, err)
		}
		body = bytes.NewReader(payload)
	}
	request, err := http.NewRequestWithContext(ctx, method, c.base.JoinPath(path).String(), body)
	if err != nil {
		return fmt.Errorf("build %s request: %w", operation, err)
	}
	request.Header.Set("Authorization", "Bearer "+c.token)
	request.Header.Set("Accept", "application/json")
	if in != nil {
		request.Header.Set("Content-Type", "application/json")
	}

	response, err := c.http.Do(request)
	if err != nil {
		// err is a *url.Error holding the URL: keep the cause for errors.Is, drop the text.
		return &domain.BackendError{Operation: operation, Retryable: ctx.Err() == nil, Err: errors.Unwrap(err)}
	}
	defer func() { _ = response.Body.Close() }()

	if mappedErr, ok := mapped[response.StatusCode]; ok {
		return mappedErr
	}
	if response.StatusCode < 200 || response.StatusCode > 299 {
		retryable := response.StatusCode == http.StatusTooManyRequests || response.StatusCode >= 500
		return &domain.BackendError{Operation: operation, Status: response.StatusCode, Retryable: retryable}
	}
	if out == nil {
		return nil
	}
	if err := json.NewDecoder(io.LimitReader(response.Body, maxResponseBytes)).Decode(out); err != nil {
		return &domain.BackendError{Operation: operation, Status: response.StatusCode, Err: errors.New("invalid response body")}
	}
	return nil
}
