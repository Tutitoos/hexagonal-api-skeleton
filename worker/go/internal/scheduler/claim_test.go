package scheduler

import (
	"context"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

func TestQuotaLimitsAutomaticClaimsAndEmptyClaimsGiveTheSlotBack(t *testing.T) {
	var next atomic.Int32
	backend := &fakeBackend{claimFn: func(request domain.ClaimRequest) ([]domain.Job, error) {
		if request.Mode != domain.ClaimAutomatic {
			return nil, domain.ErrNoJob
		}
		id := next.Add(1)
		return []domain.Job{{ID: string(rune('a' + id)), Source: "example", Trigger: domain.TriggerAutomatic}}, nil
	}}
	config := fastConfig()
	config.AutomaticLimit = 3
	config.QueueCapacity = 10
	s := newScheduler(t, config, backend, okSource("example"))

	s.claim(context.Background())

	assert.Equal(t, 3, s.queue.Len(), "no more than AutomaticLimit automatic jobs per window")
	assert.Equal(t, 3, s.quota.Used(time.Now()))
}

func TestAutomaticClaimThatReturnsNothingDoesNotConsumeQuota(t *testing.T) {
	backend := &fakeBackend{claimFn: func(domain.ClaimRequest) ([]domain.Job, error) { return nil, nil }}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))

	s.claim(context.Background())

	assert.Zero(t, s.quota.Used(time.Now()))
}

func TestManualJobsDoNotConsumeQuota(t *testing.T) {
	var served atomic.Bool
	backend := &fakeBackend{claimFn: func(request domain.ClaimRequest) ([]domain.Job, error) {
		if served.Swap(true) {
			return nil, domain.ErrNoJob
		}
		return []domain.Job{{ID: "m1", Source: "example", Trigger: domain.TriggerManual}}, nil
	}}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))

	s.claim(context.Background())

	assert.Equal(t, 1, s.queue.Len())
	assert.Zero(t, s.quota.Used(time.Now()), "a manual job claimed through the automatic path gives its slot back")
}

func TestQueuedJobsKeepTheirLeaseWhileWaitingForAWorker(t *testing.T) {
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))
	require.NoError(t, s.queue.Enqueue(context.Background(), job("example")))
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()

	go s.poller(ctx) // no worker is running: the job only waits in the queue

	require.Eventually(t, func() bool { return backend.renewals.Load() >= 3 }, 2*time.Second, 5*time.Millisecond,
		"a claimed job that has not started must still be heartbeated by the poll loop")
}

func TestRunProcessesClaimedJobsEndToEndAndStopsOnCancel(t *testing.T) {
	var once sync.Once
	backend := &fakeBackend{claimFn: func(request domain.ClaimRequest) ([]domain.Job, error) {
		if request.Mode == domain.ClaimManual {
			var out []domain.Job
			once.Do(func() { out = []domain.Job{job("example")} })
			return out, nil
		}
		return nil, domain.ErrNoJob
	}}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan error)
	go func() { done <- s.Run(ctx) }()

	require.Eventually(t, func() bool { _, _, complete, _ := backend.snapshot(); return complete == 1 }, 2*time.Second, 5*time.Millisecond)
	cancel()

	select {
	case err := <-done:
		require.NoError(t, err)
	case <-time.After(2 * time.Second):
		t.Fatal("Run did not return after cancellation")
	}
}
