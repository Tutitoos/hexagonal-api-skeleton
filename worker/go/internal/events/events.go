// Package events turns scheduler progress into backend events: sequenced, bounded and redacted.
package events

import (
	"context"
	"log/slog"
	"regexp"
	"strings"
	"sync"
	"time"

	"github.com/example/worker-skeleton/internal/domain"
)

const (
	maxMessage  = 300
	maxMetadata = 20
)

// Sink receives events. Emission is best effort: a lost event must never fail a job.
type Sink interface {
	Emit(ctx context.Context, event domain.Event) error
}

type Sender interface {
	SendEvent(ctx context.Context, runID string, event domain.Event) error
}

// BackendSink numbers events per run so the backend can order them, and forgets a run's
// counter on its terminal event so the map cannot grow without bound.
type BackendSink struct {
	sender Sender
	logger *slog.Logger
	mu     sync.Mutex
	next   map[string]int64
}

func NewBackendSink(sender Sender, logger *slog.Logger) *BackendSink {
	return &BackendSink{sender: sender, logger: logger, next: make(map[string]int64)}
}

func (s *BackendSink) Emit(ctx context.Context, event domain.Event) error {
	event = Sanitize(event)
	s.mu.Lock()
	s.next[event.RunID]++
	event.Sequence = s.next[event.RunID]
	if isTerminal(event.Phase) {
		delete(s.next, event.RunID)
	}
	s.mu.Unlock()
	if s.logger != nil {
		s.logger.Log(ctx, levelFor(event.Level), event.Message, slog.String("runId", event.RunID), slog.String("phase", string(event.Phase)))
	}
	return s.sender.SendEvent(ctx, event.RunID, event)
}

func isTerminal(phase domain.Phase) bool {
	return phase == domain.PhaseFailed || phase == domain.PhaseCancelled || phase == domain.PhaseCompleted
}

func levelFor(level domain.Level) slog.Level {
	switch level {
	case domain.LevelError:
		return slog.LevelError
	case domain.LevelWarn:
		return slog.LevelWarn
	default:
		return slog.LevelInfo
	}
}

// New builds an event for a job at the current time.
func New(job domain.Job, phase domain.Phase, level domain.Level, message string, metadata map[string]string) domain.Event {
	return domain.Event{RunID: job.RunID, JobID: job.ID, Phase: phase, Level: level, Message: message, Metadata: metadata, At: time.Now().UTC()}
}

var (
	bearer    = regexp.MustCompile(`(?i)bearer\s+[a-z0-9._~+/=-]+`)
	assignKey = regexp.MustCompile(`(?i)\b(token|secret|password|api[_-]?key|authorization)=([^&\s]+)`)
	sensitive = regexp.MustCompile(`(?i)token|secret|password|authorization|api[_-]?key|cookie`)
)

// Sanitize bounds the event and strips credentials from its message and metadata.
func Sanitize(event domain.Event) domain.Event {
	event.Message = Redact(event.Message, maxMessage)
	if len(event.Metadata) == 0 {
		event.Metadata = nil
		return event
	}
	clean := make(map[string]string, min(len(event.Metadata), maxMetadata))
	for key, value := range event.Metadata {
		if len(clean) == maxMetadata {
			break
		}
		if sensitive.MatchString(key) {
			clean[key] = "[redacted]"
			continue
		}
		clean[key] = Redact(value, maxMessage)
	}
	event.Metadata = clean
	return event
}

func Redact(value string, limit int) string {
	value = bearer.ReplaceAllString(value, "Bearer [redacted]")
	value = assignKey.ReplaceAllString(value, "$1=[redacted]")
	value = strings.TrimSpace(value)
	if len(value) > limit {
		value = value[:limit]
	}
	return value
}
