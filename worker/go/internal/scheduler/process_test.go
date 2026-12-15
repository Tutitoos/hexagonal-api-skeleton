package scheduler

import (
	"context"
	"errors"
	"sync/atomic"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

func TestProcessCompletesAndReportsResultOnce(t *testing.T) {
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))

	s.process(context.Background(), job("example"))

	failures, cancels, complete, results := backend.snapshot()
	assert.Empty(t, failures)
	assert.Zero(t, cancels)
	assert.Equal(t, 1, complete)
	assert.Equal(t, 1, results)
}

func TestRetryableErrorsAreRetriedThenFailRetryable(t *testing.T) {
	var calls atomic.Int32
	flaky := sourceFunc{name: "example", run: func(context.Context, domain.Job) (domain.Result, error) {
		calls.Add(1)
		return domain.Result{}, domain.NewSourceError("unavailable", "example", "fetch", "down", true, nil)
	}}
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend, flaky)

	s.process(context.Background(), job("example"))

	assert.EqualValues(t, 3, calls.Load())
	failures, _, complete, _ := backend.snapshot()
	require.Len(t, failures, 1)
	assert.Equal(t, domain.RunFailure{Code: "unavailable", Message: "down", Retryable: true}, failures[0])
	assert.Zero(t, complete)
}

func TestNonRetryableAndUnknownErrorsRunOnceAndNeverLeakRawText(t *testing.T) {
	var calls atomic.Int32
	raw := sourceFunc{name: "example", run: func(context.Context, domain.Job) (domain.Result, error) {
		calls.Add(1)
		return domain.Result{}, errors.New("GET https://provider/items?token=secret failed")
	}}
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend, raw)

	s.process(context.Background(), job("example"))

	assert.EqualValues(t, 1, calls.Load(), "an error that does not say it is retryable must not be retried")
	failures, _, _, _ := backend.snapshot()
	require.Len(t, failures, 1)
	assert.Equal(t, "internal", failures[0].Code)
	assert.NotContains(t, failures[0].Message, "secret")
}

func TestSourcePanicFailsTheRunWithoutLeakingAndWorkerSurvives(t *testing.T) {
	boom := sourceFunc{name: "example", run: func(context.Context, domain.Job) (domain.Result, error) {
		panic("secret-in-panic")
	}}
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend, boom)

	s.process(context.Background(), job("example"))
	s.process(context.Background(), job("example")) // the same scheduler keeps working

	failures, _, _, _ := backend.snapshot()
	require.Len(t, failures, 2)
	assert.Equal(t, "source_panic", failures[0].Code)
	assert.NotContains(t, failures[0].Message, "secret")
}

func TestUnknownSourceFails(t *testing.T) {
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend)

	s.process(context.Background(), job("missing"))

	failures, _, _, _ := backend.snapshot()
	require.Len(t, failures, 1)
	assert.Equal(t, "source_unavailable", failures[0].Code)
}

func blockUntilCancelled() sourceFunc {
	return sourceFunc{name: "example", run: func(ctx context.Context, _ domain.Job) (domain.Result, error) {
		<-ctx.Done()
		return domain.Result{}, ctx.Err()
	}}
}

func TestBackendCancellationStopsTheSourceAndAcknowledgesOnAFreshContext(t *testing.T) {
	backend := &fakeBackend{statusFn: func() (domain.RunStatus, error) { return domain.RunStatus{CancelRequested: true}, nil }}
	s := newScheduler(t, fastConfig(), backend, blockUntilCancelled())

	s.process(context.Background(), job("example"))

	failures, cancels, complete, results := backend.snapshot()
	assert.Empty(t, failures, "a cancelled run is not a failed run")
	assert.Equal(t, 1, cancels)
	assert.Zero(t, complete+results)
	assert.Equal(t, []error{nil}, backend.ackCtxErrs, "the acknowledgement must not reuse the cancelled job context")
}

func TestLostLeaseStopsTheSourceAndReportsNothing(t *testing.T) {
	backend := &fakeBackend{renewFn: func() error { return domain.ErrLeaseLost }}
	s := newScheduler(t, fastConfig(), backend, blockUntilCancelled())

	s.process(context.Background(), job("example"))

	failures, cancels, complete, results := backend.snapshot()
	assert.Empty(t, failures, "another worker may own the run now")
	assert.Zero(t, cancels+complete+results)
}

func TestTimeoutFailsRetryableOnAFreshContext(t *testing.T) {
	config := fastConfig()
	config.JobTimeout = 30 * time.Millisecond
	backend := &fakeBackend{}
	s := newScheduler(t, config, backend, blockUntilCancelled())

	s.process(context.Background(), job("example"))

	failures, _, _, _ := backend.snapshot()
	require.Len(t, failures, 1)
	assert.Equal(t, "timeout", failures[0].Code)
	assert.True(t, failures[0].Retryable)
	assert.Equal(t, []error{nil}, backend.ackCtxErrs, "the failure must be written after the job deadline, on its own context")
}

func TestShutdownInterruptsWithoutReporting(t *testing.T) {
	backend := &fakeBackend{}
	started := make(chan struct{})
	source := sourceFunc{name: "example", run: func(ctx context.Context, _ domain.Job) (domain.Result, error) {
		close(started)
		<-ctx.Done()
		return domain.Result{}, ctx.Err()
	}}
	s := newScheduler(t, fastConfig(), backend, source)
	parent, stop := context.WithCancel(context.Background())
	done := make(chan struct{})
	go func() { s.process(parent, job("example")); close(done) }()

	<-started
	stop()
	<-done

	failures, cancels, complete, results := backend.snapshot()
	assert.Empty(t, failures, "an interrupted job is not a failed job: its lease expires and it is re-queued")
	assert.Zero(t, cancels+complete+results)
}

func TestResultDelivery(t *testing.T) {
	transport := &domain.BackendError{Operation: "result", Retryable: true}
	rejected := &domain.BackendError{Operation: "result", Status: 422}
	tests := []struct {
		name         string
		sendResult   error
		completeErr  error
		wantFailCode string
		wantComplete int
	}{
		{name: "rejection is a real failure", sendResult: rejected, wantFailCode: "result_rejected"},
		{name: "backend down after retries abandons the run", sendResult: transport},
		{name: "complete unconfirmed abandons the run", completeErr: transport},
		{name: "conflict on complete is acknowledged as cancellation", completeErr: domain.ErrConflict},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			backend := &fakeBackend{
				sendResultFn: func() error { return tc.sendResult },
				completeFn:   func() error { return tc.completeErr },
			}
			s := newScheduler(t, fastConfig(), backend, okSource("example"))

			s.process(context.Background(), job("example"))

			failures, cancels, _, _ := backend.snapshot()
			if tc.wantFailCode == "" {
				assert.Empty(t, failures)
			} else {
				require.Len(t, failures, 1)
				assert.Equal(t, tc.wantFailCode, failures[0].Code)
			}
			if errors.Is(tc.completeErr, domain.ErrConflict) {
				assert.Equal(t, 1, cancels)
			}
		})
	}
}

func TestTransientBackendWriteIsRetriedBeforeGivingUp(t *testing.T) {
	var attempts atomic.Int32
	backend := &fakeBackend{sendResultFn: func() error {
		if attempts.Add(1) < 3 {
			return &domain.BackendError{Operation: "result", Status: 503, Retryable: true}
		}
		return nil
	}}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))

	s.process(context.Background(), job("example"))

	failures, _, complete, _ := backend.snapshot()
	assert.Empty(t, failures)
	assert.Equal(t, 1, complete)
}

func TestLeaseIsRenewedThroughoutALongJob(t *testing.T) {
	slow := sourceFunc{name: "example", run: func(ctx context.Context, _ domain.Job) (domain.Result, error) {
		select {
		case <-time.After(60 * time.Millisecond):
			return domain.Result{Source: "example"}, nil
		case <-ctx.Done():
			return domain.Result{}, ctx.Err()
		}
	}}
	backend := &fakeBackend{}
	s := newScheduler(t, fastConfig(), backend, slow)

	s.process(context.Background(), job("example"))

	assert.GreaterOrEqual(t, backend.renewals.Load(), int32(3), "heartbeats must continue across several intervals")
}

func TestNoGuardGoroutineIsStillRunningWhenProcessReturns(t *testing.T) {
	var inFlight atomic.Int32
	backend := &fakeBackend{renewFn: func() error {
		inFlight.Add(1)
		defer inFlight.Add(-1)
		time.Sleep(40 * time.Millisecond) // a heartbeat still in flight when the job ends
		return nil
	}}
	s := newScheduler(t, fastConfig(), backend, okSource("example"))

	s.process(context.Background(), job("example"))

	assert.Zero(t, inFlight.Load(), "settling must wait for the heartbeat and cancellation watchers")
}

func TestSourceConcurrencyGate(t *testing.T) {
	var running, peak atomic.Int32
	gated := sourceFunc{name: "example", run: func(ctx context.Context, _ domain.Job) (domain.Result, error) {
		now := running.Add(1)
		defer running.Add(-1)
		for {
			old := peak.Load()
			if now <= old || peak.CompareAndSwap(old, now) {
				break
			}
		}
		time.Sleep(20 * time.Millisecond)
		return domain.Result{Source: "example"}, nil
	}}
	config := fastConfig()
	config.Workers = 4
	config.SourceConcurrency = map[string]int{"example": 1}
	backend := &fakeBackend{}
	s := newScheduler(t, config, backend, gated)

	done := make(chan struct{}, 4)
	for range 4 {
		go func() { s.process(context.Background(), job("example")); done <- struct{}{} }()
	}
	for range 4 {
		<-done
	}

	assert.EqualValues(t, 1, peak.Load())
}

func TestRegisterRejectsNilAndDuplicates(t *testing.T) {
	s := New(fastConfig(), &fakeBackend{}, nil, nil)
	require.Error(t, s.Register(nil))
	require.NoError(t, s.Register(okSource("example")))
	require.Error(t, s.Register(okSource("example")))
}
