package mooc_test

import (
	"errors"
	"testing"

	"github.com/google/uuid"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
)

func TestNewCourse(t *testing.T) {
	id, authorID := uuid.NewString(), uuid.NewString()

	tests := []struct {
		name                        string
		id, courseName, dur, author string
		wantErr                     error
	}{
		{"valid", id, "Go", "10h", authorID, nil},
		{"invalid id", "nope", "Go", "10h", authorID, mooc.ErrInvalidCourseID},
		{"empty name", id, "  ", "10h", authorID, mooc.ErrEmptyCourseName},
		{"empty duration", id, "Go", "", authorID, mooc.ErrEmptyCourseDuration},
		{"invalid author", id, "Go", "10h", "x", mooc.ErrInvalidAuthorID},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			_, err := mooc.NewCourse(tt.id, tt.courseName, tt.dur, tt.author)
			if tt.wantErr == nil {
				require.NoError(t, err)
				return
			}
			assert.ErrorIs(t, err, tt.wantErr)
			assert.True(t, errors.Is(err, mooc.ErrInvalidArgument), "every validation error belongs to ErrInvalidArgument")
		})
	}
}

func TestCourse_PullEventsClearsThem(t *testing.T) {
	c, err := mooc.NewCourse(uuid.NewString(), "Go", "10h", uuid.NewString())
	require.NoError(t, err)

	assert.Len(t, c.PullEvents(), 1)
	assert.Empty(t, c.PullEvents(), "events must be cleared once pulled")
}
