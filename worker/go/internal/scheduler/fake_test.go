package scheduler

import (
	"context"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
	"github.com/example/worker-skeleton/internal/retry"
)

// fakeBackend records what the scheduler reports and lets each test script the backend's answers.
type fakeBackend struct {
	mu       sync.Mutex
	results  []domain.Result
	failures []domain.RunFailure
	cancels  int
	complete int
	// ackCtxErrs is ctx.Err() at the moment of each terminal write: a terminal write made on the
	// job's own (already dead) context would show up here.
	ackCtxErrs []error
	renewals   atomic.Int32

	statusFn     func() (domain.RunStatus, error)
	renewFn      func() error
	sendResultFn func() error
	completeFn   func() error
	claimFn      func(domain.ClaimRequest) ([]domain.Job, error)
	claimed      []domain.ClaimRequest
}

func (b *fakeBackend) Reconcile(context.Context) error { return nil }

func (b *fakeBackend) Claim(_ context.Context, request domain.ClaimRequest) ([]domain.Job, error) {
	b.mu.Lock()
	b.claimed = append(b.claimed, request)
	fn := b.claimFn
	b.mu.Unlock()
	if fn == nil {
		return nil, domain.ErrNoJob
	}
	return fn(request)
}

func (b *fakeBackend) SendResult(_ context.Context, _ string, result domain.Result) error {
	if b.sendResultFn != nil {
		if err := b.sendResultFn(); err != nil {
			return err
		}
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	b.results = append(b.results, result)
	return nil
}

func (b *fakeBackend) Complete(context.Context, string, domain.CompleteRequest) error {
	if b.completeFn != nil {
		if err := b.completeFn(); err != nil {
			return err
		}
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	b.complete++
	return nil
}

func (b *fakeBackend) Fail(ctx context.Context, _ string, failure domain.RunFailure) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.failures = append(b.failures, failure)
	b.ackCtxErrs = append(b.ackCtxErrs, ctx.Err())
	return nil
}

func (b *fakeBackend) Cancel(ctx context.Context, _ string) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.cancels++
	b.ackCtxErrs = append(b.ackCtxErrs, ctx.Err())
	return nil
}

func (b *fakeBackend) Status(context.Context, string) (domain.RunStatus, error) {
	if b.statusFn != nil {
		return b.statusFn()
	}
	return domain.RunStatus{Status: "running"}, nil
}

func (b *fakeBackend) RenewLease(context.Context, string) error {
	b.renewals.Add(1)
	if b.renewFn != nil {
		return b.renewFn()
	}
	return nil
}

func (b *fakeBackend) snapshot() (failures []domain.RunFailure, cancels, complete, results int) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return append([]domain.RunFailure(nil), b.failures...), b.cancels, b.complete, len(b.results)
}

type sourceFunc struct {
	name string
	run  func(context.Context, domain.Job) (domain.Result, error)
}

func (s sourceFunc) Name() string { return s.name }
func (s sourceFunc) Run(ctx context.Context, job domain.Job) (domain.Result, error) {
	return s.run(ctx, job)
}

func okSource(name string) sourceFunc {
	return sourceFunc{name: name, run: func(context.Context, domain.Job) (domain.Result, error) {
		return domain.Result{Source: name, Data: map[string]string{"k": "v"}}, nil
	}}
}

func fastConfig() Config {
	return Config{
		Workers:            2,
		PollInterval:       10 * time.Millisecond,
		JobTimeout:         2 * time.Second,
		CancelPollInterval: 5 * time.Millisecond,
		LeaseRenewInterval: 5 * time.Millisecond,
		AckTimeout:         time.Second,
		Retry:              retry.Policy{MaxAttempts: 3, Initial: time.Millisecond, MaxDelay: 2 * time.Millisecond, Multiplier: 2},
	}
}

func newScheduler(t *testing.T, config Config, backend Backend, sources ...domain.Source) *Scheduler {
	t.Helper()
	s := New(config, backend, nil, nil)
	for _, source := range sources {
		if err := s.Register(source); err != nil {
			t.Fatal(err)
		}
	}
	return s
}

func job(source string) domain.Job {
	return domain.Job{ID: "1", RunID: "run-1", Source: source, Trigger: domain.TriggerManual}
}
