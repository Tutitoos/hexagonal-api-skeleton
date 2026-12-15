// Package scheduler is the worker's core: it claims jobs from the backend, keeps their leases
// alive, runs them through sources with retries, and reports the outcome.
//
// The backend owns job state. The worker only holds a lease on a run: if it dies, the lease
// expires and the backend re-queues the run. So the rule everywhere is "when in doubt, report
// nothing and let the lease expire" rather than "report a guess".
package scheduler

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"sync"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
	"github.com/example/worker-skeleton/internal/events"
	"github.com/example/worker-skeleton/internal/queue"
	"github.com/example/worker-skeleton/internal/retry"
)

// Backend is the part of the system of record the scheduler needs. It is declared here, by the
// consumer; internal/backend implements it over HTTP and tests implement it in memory.
type Backend interface {
	Reconcile(ctx context.Context) error
	Claim(ctx context.Context, request domain.ClaimRequest) ([]domain.Job, error)
	SendResult(ctx context.Context, runID string, result domain.Result) error
	Complete(ctx context.Context, runID string, request domain.CompleteRequest) error
	Fail(ctx context.Context, runID string, failure domain.RunFailure) error
	Cancel(ctx context.Context, runID string) error
	Status(ctx context.Context, runID string) (domain.RunStatus, error)
	RenewLease(ctx context.Context, runID string) error
}

type Config struct {
	WorkerID           string
	Workers            int
	QueueCapacity      int
	PollInterval       time.Duration
	JobTimeout         time.Duration
	AutomaticLimit     int
	QuotaWindow        time.Duration
	CancelPollInterval time.Duration
	// AckTimeout bounds the terminal writes (fail/cancel). They use a fresh context because
	// the job's own deadline or cancellation is usually why we are reporting.
	AckTimeout         time.Duration
	LeaseRenewInterval time.Duration
	SourceConcurrency  map[string]int
	Retry              retry.Policy
}

func (c Config) withDefaults() Config {
	c.Workers = max(c.Workers, 1)
	if c.QueueCapacity < 1 {
		c.QueueCapacity = c.Workers * 4
	}
	c.PollInterval = orDuration(c.PollInterval, 5*time.Second)
	c.JobTimeout = orDuration(c.JobTimeout, 3*time.Minute)
	c.AutomaticLimit = max(c.AutomaticLimit, 1)
	c.QuotaWindow = orDuration(c.QuotaWindow, time.Hour)
	c.CancelPollInterval = orDuration(c.CancelPollInterval, time.Second)
	c.AckTimeout = orDuration(c.AckTimeout, 5*time.Second)
	c.LeaseRenewInterval = orDuration(c.LeaseRenewInterval, 30*time.Second)
	if c.Retry.MaxAttempts == 0 {
		c.Retry = retry.DefaultPolicy()
	}
	return c
}

func orDuration(value, fallback time.Duration) time.Duration {
	if value <= 0 {
		return fallback
	}
	return value
}

const maxManualClaim = 20

type Scheduler struct {
	config  Config
	backend Backend
	queue   *queue.PriorityQueue
	quota   *WindowQuota
	sink    events.Sink
	logger  *slog.Logger
	sources map[string]domain.Source
	gates   map[string]chan struct{}
}

// New wires a scheduler. sink and logger may be nil.
func New(config Config, backend Backend, sink events.Sink, logger *slog.Logger) *Scheduler {
	config = config.withDefaults()
	if logger == nil {
		logger = slog.New(slog.DiscardHandler)
	}
	gates := make(map[string]chan struct{}, len(config.SourceConcurrency))
	for source, limit := range config.SourceConcurrency {
		gates[source] = make(chan struct{}, max(limit, 1))
	}
	return &Scheduler{
		config:  config,
		backend: backend,
		queue:   queue.New(config.QueueCapacity),
		quota:   NewWindowQuota(config.AutomaticLimit, config.QuotaWindow),
		sink:    sink,
		logger:  logger,
		sources: make(map[string]domain.Source),
		gates:   gates,
	}
}

// Register adds a source. A nil interface is rejected here; a typed nil (a nil *T stored in the
// interface) cannot be detected, so callers register only sources they actually built.
func (s *Scheduler) Register(source domain.Source) error {
	if source == nil {
		return errors.New("source is nil")
	}
	name := source.Name()
	if _, exists := s.sources[name]; exists {
		return fmt.Errorf("source %q already registered", name)
	}
	s.sources[name] = source
	return nil
}

// Run blocks until ctx is cancelled. Jobs still running at that moment are abandoned, not
// failed: their leases expire and the backend re-queues them.
func (s *Scheduler) Run(ctx context.Context) error {
	var wg sync.WaitGroup
	for range s.config.Workers {
		wg.Go(func() { s.worker(ctx) })
	}
	wg.Go(func() { s.poller(ctx) })

	<-ctx.Done()
	s.queue.Close()
	wg.Wait()
	return nil
}

func (s *Scheduler) worker(ctx context.Context) {
	for {
		job, err := s.queue.Pop(ctx)
		if err != nil {
			return
		}
		s.process(ctx, job)
	}
}

func (s *Scheduler) emit(ctx context.Context, event domain.Event) {
	if s.sink == nil {
		return
	}
	if err := s.sink.Emit(ctx, event); err != nil && !errors.Is(err, context.Canceled) {
		s.logger.Warn("event emission failed", slog.String("runId", event.RunID), slog.Any("error", err))
	}
}
