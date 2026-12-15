package queue

import (
	"context"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

func j(id string, priority int) domain.Job { return domain.Job{ID: id, Priority: priority} }

func TestPopOrdersByPriorityThenArrival(t *testing.T) {
	q := New(10)
	for _, job := range []domain.Job{j("low-1", 0), j("high", 5), j("low-2", 0), j("mid", 2)} {
		require.NoError(t, q.Enqueue(context.Background(), job))
	}

	var got []string
	for range 4 {
		job, err := q.Pop(context.Background())
		require.NoError(t, err)
		got = append(got, job.ID)
	}

	assert.Equal(t, []string{"high", "mid", "low-1", "low-2"}, got)
}

func TestEnqueueWaitsForRoomInsteadOfDropping(t *testing.T) {
	q := New(1)
	require.NoError(t, q.Enqueue(context.Background(), j("first", 0)))
	enqueued := make(chan error, 1)
	go func() { enqueued <- q.Enqueue(context.Background(), j("second", 0)) }()

	select {
	case err := <-enqueued:
		t.Fatalf("Enqueue returned (%v) while the queue was full", err)
	case <-time.After(30 * time.Millisecond):
	}
	first, err := q.Pop(context.Background())
	require.NoError(t, err)
	require.NoError(t, <-enqueued)
	second, err := q.Pop(context.Background())
	require.NoError(t, err)

	assert.Equal(t, []string{"first", "second"}, []string{first.ID, second.ID})
}

func TestBlockedCallsReturnOnContextCancelAndClose(t *testing.T) {
	q := New(1)
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Millisecond)
	defer cancel()
	_, err := q.Pop(ctx)
	require.ErrorIs(t, err, context.DeadlineExceeded)

	popped := make(chan error, 1)
	go func() { _, err := q.Pop(context.Background()); popped <- err }()
	time.Sleep(10 * time.Millisecond)
	q.Close()
	require.ErrorIs(t, <-popped, ErrClosed)
	require.ErrorIs(t, q.Enqueue(context.Background(), j("x", 0)), ErrClosed)
}

func TestCloseStillDrainsWhatWasQueued(t *testing.T) {
	q := New(2)
	require.NoError(t, q.Enqueue(context.Background(), j("kept", 0)))
	q.Close()

	job, err := q.Pop(context.Background())

	require.NoError(t, err)
	assert.Equal(t, "kept", job.ID)
}
