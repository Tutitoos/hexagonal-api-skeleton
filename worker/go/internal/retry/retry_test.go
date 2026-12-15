package retry

import (
	"context"
	"errors"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

var fast = Policy{MaxAttempts: 3, Initial: time.Millisecond, MaxDelay: 4 * time.Millisecond, Multiplier: 2}

func TestDelayGrowsAndIsCapped(t *testing.T) {
	p := Policy{Initial: time.Second, MaxDelay: 5 * time.Second, Multiplier: 2}
	assert.Equal(t, []time.Duration{time.Second, 2 * time.Second, 4 * time.Second, 5 * time.Second}, []time.Duration{p.Delay(1), p.Delay(2), p.Delay(3), p.Delay(4)})
	assert.Zero(t, p.Delay(0))
}

func TestRetriesOnlyErrorsThatSayTheyAreRetryable(t *testing.T) {
	tests := []struct {
		name      string
		err       error
		wantCalls int
	}{
		{"retryable", domain.NewSourceError("x", "s", "f", "m", true, nil), 3},
		{"not retryable", domain.NewSourceError("x", "s", "f", "m", false, nil), 1},
		{"unknown error", errors.New("boom"), 1},
		{"context error", context.DeadlineExceeded, 1},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			calls := 0
			err := Do(context.Background(), fast, nil, func() error { calls++; return tc.err })
			require.Error(t, err)
			assert.Equal(t, tc.wantCalls, calls)
		})
	}
}

func TestStopsAfterSuccessAndReportsRetries(t *testing.T) {
	calls := 0
	var retried []int
	err := Do(context.Background(), fast, func(attempt int, _ error) { retried = append(retried, attempt) }, func() error {
		calls++
		if calls < 3 {
			return domain.NewSourceError("x", "s", "f", "m", true, nil)
		}
		return nil
	})
	require.NoError(t, err)
	assert.Equal(t, []int{1, 2}, retried)
}

func TestContextCancelDuringBackoffReturnsPromptly(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	slow := Policy{MaxAttempts: 3, Initial: time.Hour, Multiplier: 1}
	done := make(chan error, 1)
	go func() {
		done <- Do(ctx, slow, nil, func() error { return domain.NewSourceError("x", "s", "f", "m", true, nil) })
	}()
	time.Sleep(10 * time.Millisecond)
	cancel()

	select {
	case err := <-done:
		require.ErrorIs(t, err, context.Canceled)
	case <-time.After(time.Second):
		t.Fatal("Do kept waiting after the context was cancelled")
	}
}
