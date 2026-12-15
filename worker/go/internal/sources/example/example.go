// Package example is the reference source: it looks one item up on an external HTTP API.
//
// It shows the shape every source follows: a fixed base URL from configuration (never a URL taken
// from a job), validated input, a bounded response, a pure parser tested against a saved fixture,
// and outcomes mapped to stable codes: found, not_found, blocked, unavailable.
package example

import (
	"context"
	"errors"
	"io"
	"net/http"
	"net/url"
	"regexp"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
)

const (
	SourceName       = "example"
	maxResponseBytes = 1 << 20
)

// Doer is the part of *http.Client the source uses, so tests can replace the network.
type Doer interface {
	Do(request *http.Request) (*http.Response, error)
}

type Config struct {
	BaseURL string
	Timeout time.Duration
}

type Source struct {
	base *url.URL
	http Doer
}

var codePattern = regexp.MustCompile(`^[A-Za-z0-9-]{1,32}$`)

// New returns a source. doer may be nil to use a client with the configured timeout.
func New(cfg Config, doer Doer) (*Source, error) {
	base, err := url.Parse(cfg.BaseURL)
	if err != nil || base.Scheme != "https" || base.Host == "" {
		return nil, errors.New("example source requires an absolute https base URL")
	}
	if doer == nil {
		timeout := cfg.Timeout
		if timeout <= 0 {
			timeout = 20 * time.Second
		}
		doer = &http.Client{Timeout: timeout, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	}
	return &Source{base: base, http: doer}, nil
}

func (s *Source) Name() string { return SourceName }

func (s *Source) Run(ctx context.Context, job domain.Job) (domain.Result, error) {
	code := job.Payload["code"]
	if !codePattern.MatchString(code) {
		return domain.Result{}, domain.NewSourceError("invalid_input", SourceName, "validate", "job has no valid code", false, nil)
	}
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, s.base.JoinPath("items", code).String(), nil)
	if err != nil {
		return domain.Result{}, domain.NewSourceError("internal", SourceName, "build_request", "could not build the request", false, nil)
	}
	response, err := s.http.Do(request)
	if err != nil {
		if ctx.Err() != nil {
			return domain.Result{}, ctx.Err()
		}
		// Drop the transport error text: it holds the URL. Keep nothing but the category.
		return domain.Result{}, domain.NewSourceError("unavailable", SourceName, "fetch", "source request failed", true, nil)
	}
	defer func() { _ = response.Body.Close() }()

	switch {
	case response.StatusCode == http.StatusNotFound:
		return domain.Result{}, domain.NewSourceError("not_found", SourceName, "fetch", "item not found", false, nil)
	case response.StatusCode == http.StatusForbidden || response.StatusCode == http.StatusTooManyRequests:
		return domain.Result{}, domain.NewSourceError("blocked", SourceName, "fetch", "source refused the request", true, nil)
	case response.StatusCode >= 500:
		return domain.Result{}, domain.NewSourceError("unavailable", SourceName, "fetch", "source is failing", true, nil)
	case response.StatusCode != http.StatusOK:
		return domain.Result{}, domain.NewSourceError("unexpected_status", SourceName, "fetch", "unexpected source response", false, nil)
	}

	body, err := io.ReadAll(io.LimitReader(response.Body, maxResponseBytes))
	if err != nil {
		return domain.Result{}, domain.NewSourceError("unavailable", SourceName, "read_body", "could not read the response", true, nil)
	}
	data, err := parseItem(body, code)
	if err != nil {
		return domain.Result{}, domain.NewSourceError("parse_error", SourceName, "parse", "source response did not match the expected shape", false, err)
	}
	return domain.Result{Source: SourceName, Data: data}, nil
}
