package scheduler

import (
	"context"
	"errors"
	"log/slog"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
)

func (s *Scheduler) poller(ctx context.Context) {
	ticker := time.NewTicker(s.config.PollInterval)
	defer ticker.Stop()
	for {
		s.reconcile(ctx)
		s.renewQueued(ctx)
		s.claim(ctx)
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
		}
	}
}

// Errors from internal/backend carry a status and an operation, never a body, so they are safe to log.
func (s *Scheduler) logBackendError(ctx context.Context, message string, err error) {
	if ctx.Err() != nil || errors.Is(err, domain.ErrNoJob) {
		return
	}
	s.logger.Error(message, slog.Any("error", err))
}

func (s *Scheduler) reconcile(ctx context.Context) {
	if err := s.backend.Reconcile(ctx); err != nil {
		s.logBackendError(ctx, "backend reconcile failed", err)
	}
}

// renewQueued keeps the leases of claimed jobs that are still waiting for a free worker. A lease
// is only renewed by a running job, so without this a job queued longer than the backend's lease
// TTL would be re-queued elsewhere while this worker still holds it.
func (s *Scheduler) renewQueued(ctx context.Context) {
	for _, job := range s.queue.Snapshot() {
		if err := s.backend.RenewLease(ctx, runID(job)); err != nil {
			s.logBackendError(ctx, "queued lease renewal failed", err)
		}
	}
}

func (s *Scheduler) free() int { return s.queue.Capacity() - s.queue.Len() }

func (s *Scheduler) claim(ctx context.Context) {
	for s.free() > 0 && s.claimAutomatic(ctx) {
	}
	if free := s.free(); free > 0 {
		s.claimManual(ctx, min(free, maxManualClaim))
	}
}

// claimAutomatic reserves a quota slot, claims one job, and gives the slot back unless a
// quota-counting job really started. It reports whether a job was queued.
func (s *Scheduler) claimAutomatic(ctx context.Context) bool {
	if !s.quota.TryAcquire(time.Now()) {
		return false
	}
	jobs, err := s.backend.Claim(ctx, domain.ClaimRequest{WorkerID: s.config.WorkerID, Limit: 1, Mode: domain.ClaimAutomatic})
	if err != nil || len(jobs) == 0 {
		s.quota.Release(time.Now())
		s.logBackendError(ctx, "automatic claim failed", err)
		return false
	}
	job := jobs[0]
	if !job.Trigger.CountsAgainstQuota() {
		s.quota.Release(time.Now())
	}
	if err := s.queue.Enqueue(ctx, job); err != nil {
		s.quota.Release(time.Now())
		return false
	}
	return true
}

func (s *Scheduler) claimManual(ctx context.Context, limit int) {
	jobs, err := s.backend.Claim(ctx, domain.ClaimRequest{WorkerID: s.config.WorkerID, Limit: limit, Mode: domain.ClaimManual})
	if err != nil {
		s.logBackendError(ctx, "manual claim failed", err)
		return
	}
	for _, job := range jobs {
		if err := s.queue.Enqueue(ctx, job); err != nil {
			return
		}
	}
}

func runID(job domain.Job) string {
	if job.RunID != "" {
		return job.RunID
	}
	return job.ID
}
