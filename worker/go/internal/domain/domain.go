// Package domain holds the worker's vocabulary: jobs, results, events, the Source port and the
// request/response types of the backend contract. It imports only the standard library.
package domain

import (
	"context"
	"errors"
	"fmt"
	"time"
)

// Trigger says who asked for a job. Only automatic jobs consume the hourly quota.
type Trigger string

const (
	TriggerAutomatic Trigger = "automatic"
	TriggerManual    Trigger = "manual"
)

func (t Trigger) CountsAgainstQuota() bool { return t == TriggerAutomatic }

// Job is a unit of work owned by the backend. The worker only holds a lease on it.
type Job struct {
	ID       string            `json:"id"`
	RunID    string            `json:"runId"`
	Source   string            `json:"source"`
	Trigger  Trigger           `json:"trigger"`
	Priority int               `json:"priority"`
	Payload  map[string]string `json:"payload"`
}

// Result is the normalized observation a source produces.
type Result struct {
	Source string            `json:"source"`
	Data   map[string]string `json:"data"`
}

// Source fetches and normalizes data from one external system. Run must honour ctx: the
// scheduler cancels it on timeout, cancellation request, lease loss and shutdown.
type Source interface {
	Name() string
	Run(ctx context.Context, job Job) (Result, error)
}

type Phase string

const (
	PhaseClaimed       Phase = "claimed"
	PhaseRetrying      Phase = "retrying"
	PhaseSendingResult Phase = "sending_result"
	PhaseFailed        Phase = "failed"
	PhaseCancelled     Phase = "cancelled"
	PhaseCompleted     Phase = "completed"
)

type Level string

const (
	LevelInfo  Level = "info"
	LevelWarn  Level = "warn"
	LevelError Level = "error"
)

// Event is a progress record the backend stores for operators. It never carries secrets.
type Event struct {
	RunID    string            `json:"runId"`
	JobID    string            `json:"jobId"`
	Sequence int64             `json:"sequence"`
	Phase    Phase             `json:"phase"`
	Level    Level             `json:"level"`
	Message  string            `json:"message"`
	Metadata map[string]string `json:"metadata,omitempty"`
	At       time.Time         `json:"at"`
}

type ClaimMode string

const (
	ClaimAutomatic ClaimMode = "automatic"
	ClaimManual    ClaimMode = "manual"
)

type ClaimRequest struct {
	WorkerID string    `json:"workerId"`
	Limit    int       `json:"limit"`
	Mode     ClaimMode `json:"mode"`
}

type CompleteRequest struct {
	ResultSource string `json:"resultSource"`
}

// RunStatus is what the backend says about a run this worker holds.
type RunStatus struct {
	Status          string `json:"status"`
	CancelRequested bool   `json:"cancelRequested"`
}

func (s RunStatus) Cancelled() bool { return s.CancelRequested || s.Status == "cancelled" }

type RunFailure struct {
	Code      string `json:"code"`
	Message   string `json:"message"`
	Retryable bool   `json:"retryable"`
}

var (
	// ErrNoJob means the backend has nothing to claim. It is not a failure.
	ErrNoJob = errors.New("no job available")
	// ErrLeaseLost means the backend no longer considers this worker the owner of the run
	// (lease expired and the run was re-queued, or it finished elsewhere). Stop and report nothing.
	ErrLeaseLost = errors.New("lease lost")
	// ErrConflict means the run is in a state that rejects this write (already cancelled or finished).
	ErrConflict = errors.New("run state conflict")
)

// BackendError is a failed call to the backend. Status is 0 for transport failures. Its message
// never contains a URL, a body or a header, so it is safe to log and to report.
type BackendError struct {
	Operation string
	Status    int
	Retryable bool
	Err       error
}

func (e *BackendError) Error() string {
	if e.Status == 0 {
		return fmt.Sprintf("backend %s: transport error", e.Operation)
	}
	return fmt.Sprintf("backend %s: status %d", e.Operation, e.Status)
}
func (e *BackendError) Unwrap() error     { return e.Err }
func (e *BackendError) IsRetryable() bool { return e != nil && e.Retryable }

// SourceError is the only error shape that carries a stable code out of a source.
// Message is safe to show to operators: never put a provider body or a URL with a query in it.
type SourceError struct {
	Code      string
	Source    string
	Step      string
	Message   string
	Retryable bool
	Err       error
}

func NewSourceError(code, source, step, message string, retryable bool, cause error) *SourceError {
	return &SourceError{Code: code, Source: source, Step: step, Message: message, Retryable: retryable, Err: cause}
}

func (e *SourceError) Error() string {
	return fmt.Sprintf("%s: %s (%s/%s)", e.Code, e.Message, e.Source, e.Step)
}
func (e *SourceError) Unwrap() error     { return e.Err }
func (e *SourceError) IsRetryable() bool { return e != nil && e.Retryable }

// Details maps any error to the code, message and retry flag reported to the backend.
// Unknown errors become a generic, non-retryable "internal" failure so raw text never leaks.
func Details(err error) (code, message string, retryable bool) {
	var sourceErr *SourceError
	switch {
	case errors.As(err, &sourceErr):
		return sourceErr.Code, sourceErr.Message, sourceErr.Retryable
	case errors.Is(err, context.DeadlineExceeded):
		return "timeout", "job exceeded its time budget", true
	default:
		return "internal", "unexpected worker error", false
	}
}
