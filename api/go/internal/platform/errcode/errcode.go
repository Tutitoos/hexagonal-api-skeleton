// Package errcode classifies errors into the API error codes. It is the single source of truth shared by
// the GraphQL error presenter (what clients see) and the telemetry decorators (what operators see).
package errcode

import (
	"errors"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

// Code is a stable, low-cardinality error category.
type Code string

// Error codes exposed in errors[].extensions.code and used as metric attributes.
const (
	BadUserInput    Code = "BAD_USER_INPUT"
	NotFound        Code = "NOT_FOUND"
	Conflict        Code = "CONFLICT"
	Unauthenticated Code = "UNAUTHENTICATED"
	Forbidden       Code = "FORBIDDEN"
	Internal        Code = "INTERNAL"
)

// Of returns the code of err. Unknown errors are Internal. A nil error has no code.
func Of(err error) Code {
	switch {
	case err == nil:
		return ""
	case errors.Is(err, auth.ErrUnauthenticated):
		return Unauthenticated
	case errors.Is(err, auth.ErrForbidden):
		return Forbidden
	case errors.Is(err, mooc.ErrInvalidArgument):
		return BadUserInput
	case errors.Is(err, mooc.ErrCourseNotFound), errors.Is(err, mooc.ErrAuthorNotFound):
		return NotFound
	case errors.Is(err, mooc.ErrCourseAlreadyExists), errors.Is(err, mooc.ErrAuthorAlreadyExists):
		return Conflict
	default:
		return Internal
	}
}
