// Package increasing reacts to course events to keep a counter (event subscriber example).
package increasing

import (
	"context"
	"errors"
	"sync"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/kit/event"
)

// CounterService counts distinct created courses. Idempotent: delivery is at-least-once.
type CounterService struct {
	mu   sync.Mutex
	seen map[string]struct{}
}

// NewCounterService builds a CounterService.
func NewCounterService() *CounterService { return &CounterService{seen: map[string]struct{}{}} }

// Increase counts the course once, however many times it is delivered.
func (s *CounterService) Increase(courseID string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.seen[courseID] = struct{}{}
}

// Total returns the number of distinct courses counted.
func (s *CounterService) Total() int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.seen)
}

// IncreaseOnCourseCreated is the subscriber of mooc.CourseCreatedEvent.
type IncreaseOnCourseCreated struct{ service *CounterService }

// NewIncreaseOnCourseCreated builds the subscriber.
func NewIncreaseOnCourseCreated(s *CounterService) IncreaseOnCourseCreated {
	return IncreaseOnCourseCreated{service: s}
}

// Handle implements event.Handler.
func (h IncreaseOnCourseCreated) Handle(_ context.Context, evt event.Event) error {
	created, ok := evt.(mooc.CourseCreatedEvent)
	if !ok {
		return errors.New("unexpected event")
	}
	h.service.Increase(created.CourseID)
	return nil
}
