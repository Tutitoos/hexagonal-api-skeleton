// Package creating is the use case "create a course" (write side).
package creating

import (
	"context"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/kit/event"
	"github.com/example/hexagonal-api-skeleton/kit/transaction"
)

// CourseService creates courses.
type CourseService struct {
	courseRepository mooc.CourseRepository
	eventPublisher   event.Publisher
	transactor       transaction.Transactor
}

// NewCourseService builds a CourseService.
func NewCourseService(repo mooc.CourseRepository, publisher event.Publisher, transactor transaction.Transactor) CourseService {
	return CourseService{courseRepository: repo, eventPublisher: publisher, transactor: transactor}
}

// CreateCourse saves the course and its events atomically: the publisher is the transactional outbox,
// so a stored course always has its CourseCreatedEvent stored too.
func (s CourseService) CreateCourse(ctx context.Context, id, name, duration, authorID string) error {
	course, err := mooc.NewCourse(id, name, duration, authorID)
	if err != nil {
		return err
	}

	return s.transactor.Do(ctx, func(ctx context.Context) error {
		if err := s.courseRepository.Save(ctx, course); err != nil {
			return err
		}
		return s.eventPublisher.Publish(ctx, course.PullEvents())
	})
}
