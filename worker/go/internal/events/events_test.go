package events

import (
	"context"
	"strings"
	"sync"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/worker-skeleton/internal/domain"
)

type recorder struct {
	mu     sync.Mutex
	events []domain.Event
}

func (r *recorder) SendEvent(_ context.Context, _ string, event domain.Event) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.events = append(r.events, event)
	return nil
}

func TestSequencesPerRunAndRestartsAfterATerminalEvent(t *testing.T) {
	rec := &recorder{}
	sink := NewBackendSink(rec, nil)
	emit := func(runID string, phase domain.Phase) {
		require.NoError(t, sink.Emit(context.Background(), domain.Event{RunID: runID, Phase: phase}))
	}

	emit("a", domain.PhaseClaimed)
	emit("b", domain.PhaseClaimed)
	emit("a", domain.PhaseSendingResult)
	emit("a", domain.PhaseCompleted)
	assert.NotContains(t, sink.next, "a", "a finished run must not stay in memory")
	emit("a", domain.PhaseClaimed) // a re-run of the same run id starts again

	var seq []int64
	for _, event := range rec.events {
		seq = append(seq, event.Sequence)
	}
	assert.Equal(t, []int64{1, 1, 2, 3, 1}, seq)
}

func TestSanitizeRedactsCredentialsAndBoundsSize(t *testing.T) {
	event := Sanitize(domain.Event{
		Message: "GET failed: Bearer abc.def.ghi at https://x/y?api_key=SECRET&q=1 " + strings.Repeat("x", 1000),
		Metadata: map[string]string{
			"Authorization": "Bearer zzz",
			"errorCode":     "unavailable",
			"note":          "token=hunter2",
		},
	})

	assert.NotContains(t, event.Message, "abc.def.ghi")
	assert.NotContains(t, event.Message, "SECRET")
	assert.LessOrEqual(t, len(event.Message), maxMessage)
	assert.Equal(t, "[redacted]", event.Metadata["Authorization"])
	assert.Equal(t, "unavailable", event.Metadata["errorCode"])
	assert.NotContains(t, event.Metadata["note"], "hunter2")
}
