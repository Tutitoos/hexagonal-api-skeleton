// Package retry runs an operation with exponential backoff, retrying only what says it can be retried.
package retry

import (
	"context"
	"errors"
	"math"
	"time"
)

type Policy struct {
	MaxAttempts int
	Initial     time.Duration
	MaxDelay    time.Duration
	Multiplier  float64
}

func DefaultPolicy() Policy {
	return Policy{MaxAttempts: 3, Initial: 2 * time.Second, MaxDelay: 30 * time.Second, Multiplier: 2}
}

// Delay is the wait after the given 1-based attempt. shortcut: no jitter; add it when many
// workers retry against the same provider at once.
func (p Policy) Delay(attempt int) time.Duration {
	if attempt < 1 || p.Initial <= 0 {
		return 0
	}
	delay := float64(p.Initial) * math.Pow(math.Max(p.Multiplier, 1), float64(attempt-1))
	if p.MaxDelay > 0 && delay > float64(p.MaxDelay) {
		return p.MaxDelay
	}
	return time.Duration(delay)
}

type retryable interface{ IsRetryable() bool }

// Do calls operation until it succeeds, returns a non-retryable error, or attempts run out.
// onRetry, when set, is called before each wait with the attempt that just failed.
func Do(ctx context.Context, policy Policy, onRetry func(attempt int, err error), operation func() error) error {
	attempts := max(policy.MaxAttempts, 1)
	for attempt := 1; ; attempt++ {
		err := operation()
		if err == nil {
			return nil
		}
		if attempt >= attempts || !canRetry(err) {
			return err
		}
		if onRetry != nil {
			onRetry(attempt, err)
		}
		timer := time.NewTimer(policy.Delay(attempt))
		select {
		case <-ctx.Done():
			timer.Stop()
			return ctx.Err()
		case <-timer.C:
		}
	}
}

// An error that does not declare itself retryable is not retried: retrying the unknown multiplies load.
func canRetry(err error) bool {
	var candidate retryable
	if errors.As(err, &candidate) {
		return candidate.IsRetryable()
	}
	return false
}
