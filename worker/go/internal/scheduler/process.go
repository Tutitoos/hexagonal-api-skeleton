package scheduler

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"runtime/debug"
	"sync"
	"sync/atomic"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
	"github.com/example/worker-skeleton/internal/events"
	"github.com/example/worker-skeleton/internal/retry"
)

// errAbandon marks an outcome we must not report: the run may already be finished or owned by
// someone else, so the lease is left to expire.
var errAbandon = errors.New("abandon run")

type runFlags struct {
	cancelled atomic.Bool // the backend asked us to stop
	leaseLost atomic.Bool // the backend says the run is no longer ours
}

func (s *Scheduler) process(parent context.Context, job domain.Job) {
	job.RunID = runID(job)
	ctx, cancel := context.WithTimeout(parent, s.config.JobTimeout)
	var flags runFlags

	var guards sync.WaitGroup
	guards.Go(func() { s.watchCancellation(ctx, cancel, job.RunID, &flags) })
	guards.Go(func() { s.keepLease(ctx, cancel, job.RunID, &flags) })

	err := s.execute(ctx, job)
	cancel()
	guards.Wait() // no goroutine outlives its job

	s.settle(parent, job, err, &flags)
}

func (s *Scheduler) execute(ctx context.Context, job domain.Job) error {
	s.emit(ctx, events.New(job, domain.PhaseClaimed, domain.LevelInfo, "Job claimed", map[string]string{"workerId": s.config.WorkerID}))

	source, ok := s.sources[job.Source]
	if !ok {
		return domain.NewSourceError("source_unavailable", job.Source, "select_source", "configured source is unavailable", false, nil)
	}
	release, err := s.acquireSource(ctx, source.Name())
	if err != nil {
		return err
	}
	defer release()

	var result domain.Result
	err = retry.Do(ctx, s.config.Retry,
		func(attempt int, _ error) {
			s.emit(ctx, events.New(job, domain.PhaseRetrying, domain.LevelWarn, "Retrying job", map[string]string{"attempt": fmt.Sprint(attempt + 1)}))
		},
		func() (runErr error) {
			result, runErr = s.safeRun(ctx, source, job)
			return runErr
		})
	if err != nil {
		return err
	}
	if err := ctx.Err(); err != nil { // cancelled or timed out right as the source returned
		return err
	}
	if result.Source == "" {
		result.Source = source.Name()
	}

	s.emit(ctx, events.New(job, domain.PhaseSendingResult, domain.LevelInfo, "Sending normalized result", nil))
	if err := s.write(ctx, func() error { return s.backend.SendResult(ctx, job.RunID, result) }); err != nil {
		return s.deliveryError(job, "send_result", err)
	}
	if err := s.write(ctx, func() error {
		return s.backend.Complete(ctx, job.RunID, domain.CompleteRequest{ResultSource: result.Source})
	}); err != nil {
		if errors.Is(err, domain.ErrConflict) || errors.Is(err, domain.ErrLeaseLost) {
			return err
		}
		// The result is stored but we cannot confirm completion. Failing the run now would
		// contradict a stored result; abandoning lets the backend decide when the lease expires.
		s.logger.Error("backend complete failed", slog.String("runId", job.RunID), slog.Any("error", err))
		return errAbandon
	}
	s.emit(ctx, events.New(job, domain.PhaseCompleted, domain.LevelInfo, "Job completed", nil))
	return nil
}

// write retries an idempotent backend write while the backend says it may be retried.
func (s *Scheduler) write(ctx context.Context, operation func() error) error {
	return retry.Do(ctx, s.config.Retry, nil, operation)
}

// deliveryError decides what a failed result delivery means. A rejection (4xx) is a real failure
// of this run; anything else (backend down, network) says nothing about the run, so abandon it.
func (s *Scheduler) deliveryError(job domain.Job, step string, err error) error {
	var backendErr *domain.BackendError
	if errors.As(err, &backendErr) && backendErr.Status >= 400 && backendErr.Status < 500 && !backendErr.Retryable {
		return domain.NewSourceError("result_rejected", job.Source, step, "backend rejected the result", false, err)
	}
	if errors.Is(err, domain.ErrConflict) || errors.Is(err, domain.ErrLeaseLost) {
		return err
	}
	s.logger.Error("result delivery failed", slog.String("runId", job.RunID), slog.Any("error", err))
	return errAbandon
}

// safeRun turns a source panic into a non-retryable error. The panic value is logged with its
// stack, never reported to the backend: it may contain whatever the source was holding.
func (s *Scheduler) safeRun(ctx context.Context, source domain.Source, job domain.Job) (result domain.Result, err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			s.logger.Error("source panicked", slog.String("source", source.Name()), slog.String("runId", job.RunID),
				slog.String("type", fmt.Sprintf("%T", recovered)), slog.String("stack", string(debug.Stack())))
			err = domain.NewSourceError("source_panic", source.Name(), "run", "source crashed", false, nil)
		}
	}()
	return source.Run(ctx, job)
}

func (s *Scheduler) acquireSource(ctx context.Context, name string) (func(), error) {
	gate, limited := s.gates[name]
	if !limited {
		return func() {}, nil
	}
	select {
	case gate <- struct{}{}:
		return func() { <-gate }, nil
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

// settle reports the outcome of execute exactly once, or deliberately reports nothing.
func (s *Scheduler) settle(parent context.Context, job domain.Job, err error, flags *runFlags) {
	switch {
	case err == nil:
	case flags.leaseLost.Load() || errors.Is(err, domain.ErrLeaseLost) || errors.Is(err, errAbandon):
		s.logger.Warn("run abandoned; lease left to expire", slog.String("runId", job.RunID))
	case parent.Err() != nil:
		// shutdown: the job was interrupted, not failed
	case flags.cancelled.Load() || errors.Is(err, domain.ErrConflict):
		s.acknowledgeCancel(job)
	default:
		s.fail(job, err)
	}
}

func (s *Scheduler) fail(job domain.Job, cause error) {
	ctx, cancel := context.WithTimeout(context.Background(), s.config.AckTimeout)
	defer cancel()
	code, message, retryable := domain.Details(cause)
	level := domain.LevelError
	if code == "not_found" {
		level = domain.LevelInfo // an expected outcome, not an incident
	}
	s.emit(ctx, events.New(job, domain.PhaseFailed, level, message, map[string]string{"errorCode": code}))
	if err := s.backend.Fail(ctx, job.RunID, domain.RunFailure{Code: code, Message: message, Retryable: retryable}); err != nil {
		s.logger.Error("backend failure update failed", slog.String("runId", job.RunID), slog.Any("error", err))
	}
}

func (s *Scheduler) acknowledgeCancel(job domain.Job) {
	ctx, cancel := context.WithTimeout(context.Background(), s.config.AckTimeout)
	defer cancel()
	s.emit(ctx, events.New(job, domain.PhaseCancelled, domain.LevelWarn, "Job cancelled", nil))
	if err := s.backend.Cancel(ctx, job.RunID); err != nil && !errors.Is(err, domain.ErrConflict) {
		s.logger.Error("backend cancellation update failed", slog.String("runId", job.RunID), slog.Any("error", err))
	}
}

// watchCancellation polls the run status and cancels the job context when the backend asks.
func (s *Scheduler) watchCancellation(ctx context.Context, cancel context.CancelFunc, runID string, flags *runFlags) {
	check := func() bool {
		status, err := s.backend.Status(ctx, runID)
		switch {
		case err == nil && status.Cancelled():
			flags.cancelled.Store(true)
		case errors.Is(err, domain.ErrLeaseLost):
			flags.leaseLost.Store(true)
		case err != nil:
			s.logBackendError(ctx, "run status check failed", err)
			return false
		default:
			return false
		}
		cancel()
		return true
	}
	s.every(ctx, s.config.CancelPollInterval, check)
}

// keepLease renews the lease right away, then on every interval. The first renewal is not
// delayed so a freshly claimed run has a heartbeat before its first interval elapses.
func (s *Scheduler) keepLease(ctx context.Context, cancel context.CancelFunc, runID string, flags *runFlags) {
	renew := func() bool {
		err := s.backend.RenewLease(ctx, runID)
		if errors.Is(err, domain.ErrLeaseLost) {
			flags.leaseLost.Store(true)
			cancel()
			return true
		}
		if err != nil {
			s.logBackendError(ctx, "lease renewal failed", err)
		}
		return false
	}
	s.every(ctx, s.config.LeaseRenewInterval, renew)
}

// every runs fn immediately and then each interval until ctx ends or fn returns true.
func (s *Scheduler) every(ctx context.Context, interval time.Duration, fn func() bool) {
	if fn() {
		return
	}
	ticker := time.NewTicker(interval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			if fn() {
				return
			}
		}
	}
}
