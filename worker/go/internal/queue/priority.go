// Package queue is a bounded priority queue between the claim loop and the worker pool.
package queue

import (
	"container/heap"
	"context"
	"errors"
	"sync"

	"github.com/example/worker-skeleton/internal/domain"
)

var ErrClosed = errors.New("queue closed")

type item struct {
	job domain.Job
	seq uint64
}

// higher Priority first, then FIFO.
type jobHeap []item

func (h jobHeap) Len() int { return len(h) }
func (h jobHeap) Less(i, j int) bool {
	if h[i].job.Priority != h[j].job.Priority {
		return h[i].job.Priority > h[j].job.Priority
	}
	return h[i].seq < h[j].seq
}
func (h jobHeap) Swap(i, j int) { h[i], h[j] = h[j], h[i] }
func (h *jobHeap) Push(x any)   { *h = append(*h, x.(item)) }
func (h *jobHeap) Pop() any {
	old := *h
	last := old[len(old)-1]
	*h = old[:len(old)-1]
	return last
}

// PriorityQueue blocks producers when full and consumers when empty; both unblock on ctx or Close.
// Waiters are woken by closing and replacing `changed`, so context cancellation needs no sync.Cond.
type PriorityQueue struct {
	mu       sync.Mutex
	items    jobHeap
	capacity int
	seq      uint64
	closed   bool
	changed  chan struct{}
}

func New(capacity int) *PriorityQueue {
	if capacity < 1 {
		capacity = 1
	}
	return &PriorityQueue{capacity: capacity, changed: make(chan struct{})}
}

func (q *PriorityQueue) Capacity() int { return q.capacity }

func (q *PriorityQueue) Len() int {
	q.mu.Lock()
	defer q.mu.Unlock()
	return len(q.items)
}

// Enqueue waits for a free slot. A claimed job must never be dropped: its lease is already ours.
func (q *PriorityQueue) Enqueue(ctx context.Context, job domain.Job) error {
	for {
		q.mu.Lock()
		if q.closed {
			q.mu.Unlock()
			return ErrClosed
		}
		if len(q.items) < q.capacity {
			q.seq++
			heap.Push(&q.items, item{job: job, seq: q.seq})
			q.broadcastLocked()
			q.mu.Unlock()
			return nil
		}
		wait := q.changed
		q.mu.Unlock()
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-wait:
		}
	}
}

func (q *PriorityQueue) Pop(ctx context.Context) (domain.Job, error) {
	for {
		q.mu.Lock()
		if len(q.items) > 0 {
			next := heap.Pop(&q.items).(item)
			q.broadcastLocked()
			q.mu.Unlock()
			return next.job, nil
		}
		if q.closed {
			q.mu.Unlock()
			return domain.Job{}, ErrClosed
		}
		wait := q.changed
		q.mu.Unlock()
		select {
		case <-ctx.Done():
			return domain.Job{}, ctx.Err()
		case <-wait:
		}
	}
}

// Snapshot returns the queued jobs in no particular order, so callers can keep their leases alive.
func (q *PriorityQueue) Snapshot() []domain.Job {
	q.mu.Lock()
	defer q.mu.Unlock()
	jobs := make([]domain.Job, len(q.items))
	for i, queued := range q.items {
		jobs[i] = queued.job
	}
	return jobs
}

func (q *PriorityQueue) Close() {
	q.mu.Lock()
	defer q.mu.Unlock()
	if !q.closed {
		q.closed = true
		q.broadcastLocked()
	}
}

func (q *PriorityQueue) broadcastLocked() {
	close(q.changed)
	q.changed = make(chan struct{})
}
