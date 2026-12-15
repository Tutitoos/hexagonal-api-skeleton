// Package mooc is the domain of the courses bounded context.
// It must not import platform, gin, pgx, gqlgen or any infrastructure library.
package mooc

import (
	"errors"
	"fmt"
)

// ErrInvalidArgument is the category of every validation error. Use errors.Is against it.
var ErrInvalidArgument = errors.New("invalid argument")

var (
	// ErrInvalidCourseID is returned when a course id is not a UUID.
	ErrInvalidCourseID = fmt.Errorf("%w: invalid course id", ErrInvalidArgument)
	// ErrEmptyCourseName is returned when a course name is empty.
	ErrEmptyCourseName = fmt.Errorf("%w: course name can not be empty", ErrInvalidArgument)
	// ErrEmptyCourseDuration is returned when a course duration is empty.
	ErrEmptyCourseDuration = fmt.Errorf("%w: course duration can not be empty", ErrInvalidArgument)
	// ErrInvalidAuthorID is returned when an author id is not a UUID.
	ErrInvalidAuthorID = fmt.Errorf("%w: invalid author id", ErrInvalidArgument)
	// ErrEmptyAuthorName is returned when an author name is empty.
	ErrEmptyAuthorName = fmt.Errorf("%w: author name can not be empty", ErrInvalidArgument)
)

var (
	// ErrCourseNotFound is returned when a course does not exist.
	ErrCourseNotFound = errors.New("course not found")
	// ErrAuthorNotFound is returned when an author does not exist.
	ErrAuthorNotFound = errors.New("author not found")
	// ErrCourseAlreadyExists is returned when saving a course whose id is taken.
	ErrCourseAlreadyExists = errors.New("course already exists")
	// ErrAuthorAlreadyExists is returned when saving an author whose id is taken.
	ErrAuthorAlreadyExists = errors.New("author already exists")
)
