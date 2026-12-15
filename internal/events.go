package mooc

import "github.com/example/hexagonal-api-skeleton/kit/event"

// CourseCreatedEventType identifies CourseCreatedEvent.
const CourseCreatedEventType event.Type = "events.course.created"

// CourseCreatedEvent is emitted when a course is created. Fields are exported to survive JSON (outbox).
type CourseCreatedEvent struct {
	event.BaseEvent
	CourseID       string `json:"course_id"`
	CourseName     string `json:"course_name"`
	CourseDuration string `json:"course_duration"`
	AuthorID       string `json:"author_id"`
}

// NewCourseCreatedEvent builds a CourseCreatedEvent.
func NewCourseCreatedEvent(id, name, duration, authorID string) CourseCreatedEvent {
	return CourseCreatedEvent{
		BaseEvent:      event.NewBaseEvent(id),
		CourseID:       id,
		CourseName:     name,
		CourseDuration: duration,
		AuthorID:       authorID,
	}
}

// Type implements event.Event.
func (CourseCreatedEvent) Type() event.Type { return CourseCreatedEventType }
