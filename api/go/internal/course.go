package mooc

import (
	"context"
	"fmt"
	"strings"

	"github.com/google/uuid"

	"github.com/example/hexagonal-api-skeleton/kit/event"
)

func parseUUID(value string, errInvalid error) (string, error) {
	id, err := uuid.Parse(value)
	if err != nil {
		return "", fmt.Errorf("%w: %q", errInvalid, value)
	}
	return id.String(), nil
}

func nonEmpty(value string, errEmpty error) (string, error) {
	if strings.TrimSpace(value) == "" {
		return "", errEmpty
	}
	return value, nil
}

// CourseID is the course identifier value object.
type CourseID struct{ value string }

// NewCourseID validates and builds a CourseID.
func NewCourseID(value string) (CourseID, error) {
	v, err := parseUUID(value, ErrInvalidCourseID)
	return CourseID{v}, err
}

func (id CourseID) String() string { return id.value }

// CourseName is the course name value object.
type CourseName struct{ value string }

// NewCourseName validates and builds a CourseName.
func NewCourseName(value string) (CourseName, error) {
	v, err := nonEmpty(value, ErrEmptyCourseName)
	return CourseName{v}, err
}

func (n CourseName) String() string { return n.value }

// CourseDuration is the course duration value object.
type CourseDuration struct{ value string }

// NewCourseDuration validates and builds a CourseDuration.
func NewCourseDuration(value string) (CourseDuration, error) {
	v, err := nonEmpty(value, ErrEmptyCourseDuration)
	return CourseDuration{v}, err
}

func (d CourseDuration) String() string { return d.value }

// Course is the aggregate root of a course.
type Course struct {
	id       CourseID
	name     CourseName
	duration CourseDuration
	authorID AuthorID

	events []event.Event
}

// NewCourse builds a valid Course and records a CourseCreatedEvent.
func NewCourse(id, name, duration, authorID string) (Course, error) {
	idVO, err := NewCourseID(id)
	if err != nil {
		return Course{}, err
	}
	nameVO, err := NewCourseName(name)
	if err != nil {
		return Course{}, err
	}
	durationVO, err := NewCourseDuration(duration)
	if err != nil {
		return Course{}, err
	}
	authorIDVO, err := NewAuthorID(authorID)
	if err != nil {
		return Course{}, err
	}

	c := Course{id: idVO, name: nameVO, duration: durationVO, authorID: authorIDVO}
	c.Record(NewCourseCreatedEvent(idVO.String(), nameVO.String(), durationVO.String(), authorIDVO.String()))
	return c, nil
}

// ID returns the course id.
func (c Course) ID() CourseID { return c.id }

// Name returns the course name.
func (c Course) Name() CourseName { return c.name }

// Duration returns the course duration.
func (c Course) Duration() CourseDuration { return c.duration }

// AuthorID returns the author of the course.
func (c Course) AuthorID() AuthorID { return c.authorID }

// Record stores a domain event until it is pulled.
func (c *Course) Record(evt event.Event) { c.events = append(c.events, evt) }

// PullEvents returns the recorded events and clears them. Pointer receiver: a value receiver would never clear.
func (c *Course) PullEvents() []event.Event {
	evts := c.events
	c.events = nil
	return evts
}

// CourseRepository is the write port of the Course aggregate.
type CourseRepository interface {
	// Save persists a new course. Returns ErrCourseAlreadyExists or ErrAuthorNotFound.
	Save(ctx context.Context, course Course) error
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=storagemocks --output=platform/storage/storagemocks --name=CourseRepository
