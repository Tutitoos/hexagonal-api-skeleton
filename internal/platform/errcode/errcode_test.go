package errcode_test

import (
	"fmt"
	"testing"

	"github.com/stretchr/testify/assert"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/platform/errcode"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

func TestOf(t *testing.T) {
	tests := []struct {
		err  error
		want errcode.Code
	}{
		{nil, ""},
		{mooc.ErrEmptyCourseName, errcode.BadUserInput},
		{fmt.Errorf("wrapped: %w", mooc.ErrInvalidCourseID), errcode.BadUserInput},
		{mooc.ErrCourseNotFound, errcode.NotFound},
		{mooc.ErrAuthorNotFound, errcode.NotFound},
		{mooc.ErrCourseAlreadyExists, errcode.Conflict},
		{auth.ErrUnauthenticated, errcode.Unauthenticated},
		{auth.ErrForbidden, errcode.Forbidden},
		{assert.AnError, errcode.Internal},
	}
	for _, tt := range tests {
		assert.Equal(t, tt.want, errcode.Of(tt.err), "%v", tt.err)
	}
}
