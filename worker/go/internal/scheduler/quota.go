package scheduler

import (
	"sync"
	"time"
)

// WindowQuota limits how many automatic jobs may start inside a sliding window. A slot is
// reserved before claiming and released when the claim yields nothing, so the budget only
// shrinks for jobs that really started.
type WindowQuota struct {
	mu       sync.Mutex
	limit    int
	window   time.Duration
	reserved []time.Time
}

func NewWindowQuota(limit int, window time.Duration) *WindowQuota {
	return &WindowQuota{limit: max(limit, 1), window: cmpOr(window, time.Hour)}
}

func (q *WindowQuota) TryAcquire(now time.Time) bool {
	q.mu.Lock()
	defer q.mu.Unlock()
	q.pruneLocked(now)
	if len(q.reserved) >= q.limit {
		return false
	}
	q.reserved = append(q.reserved, now)
	return true
}

func (q *WindowQuota) Release(now time.Time) {
	q.mu.Lock()
	defer q.mu.Unlock()
	q.pruneLocked(now)
	if n := len(q.reserved); n > 0 {
		q.reserved = q.reserved[:n-1]
	}
}

func (q *WindowQuota) Used(now time.Time) int {
	q.mu.Lock()
	defer q.mu.Unlock()
	q.pruneLocked(now)
	return len(q.reserved)
}

func (q *WindowQuota) pruneLocked(now time.Time) {
	cutoff := now.Add(-q.window)
	first := 0
	for first < len(q.reserved) && !q.reserved[first].After(cutoff) {
		first++
	}
	q.reserved = q.reserved[first:]
}

func cmpOr(value, fallback time.Duration) time.Duration {
	if value <= 0 {
		return fallback
	}
	return value
}
