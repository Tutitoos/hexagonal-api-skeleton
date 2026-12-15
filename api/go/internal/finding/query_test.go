package finding_test

import (
	"context"
	"fmt"
	"testing"

	"github.com/google/uuid"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
	"github.com/example/hexagonal-api-skeleton/internal/finding/findingmocks"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

// reader is any authenticated caller: queries need identity, not a role.
func reader() context.Context {
	return auth.WithPrincipal(context.Background(), auth.Principal{Subject: uuid.NewString(), Roles: []string{"reader"}})
}

func courses(n int) []finding.CourseResponse {
	out := make([]finding.CourseResponse, n)
	for i := range out {
		out[i] = finding.CourseResponse{ID: uuid.NewString(), Name: fmt.Sprint("c", i)}
	}
	return out
}

func TestCoursesQueryHandler_Pagination(t *testing.T) {
	t.Run("asks one extra row to detect a next page", func(t *testing.T) {
		items := courses(3)
		r := findingmocks.NewCourseReader(t)
		r.On("Page", mock.Anything, "", 3).Return(items, nil)

		res, err := finding.NewCoursesQueryHandler(r).Handle(reader(), finding.NewCoursesQuery(2, ""))

		require.NoError(t, err)
		page := res.(finding.CoursesPage)
		assert.Len(t, page.Items, 2)
		assert.True(t, page.HasNextPage)
		assert.Equal(t, items[1].ID, page.EndCursor)
	})

	t.Run("last page has no next", func(t *testing.T) {
		r := findingmocks.NewCourseReader(t)
		r.On("Page", mock.Anything, "", 3).Return(courses(1), nil)

		res, err := finding.NewCoursesQueryHandler(r).Handle(reader(), finding.NewCoursesQuery(2, ""))

		require.NoError(t, err)
		assert.False(t, res.(finding.CoursesPage).HasNextPage)
	})
}

func TestCoursesQueryHandler_RejectsBadInput(t *testing.T) {
	tests := []struct {
		name  string
		first int
		after string
	}{
		{"zero page size", 0, ""},
		{"page size over cap", finding.MaxPageSize + 1, ""},
		{"cursor is not an id", 10, "garbage"},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			r := findingmocks.NewCourseReader(t) // any call would fail the test: no expectations set

			_, err := finding.NewCoursesQueryHandler(r).Handle(reader(), finding.NewCoursesQuery(tt.first, tt.after))

			assert.ErrorIs(t, err, mooc.ErrInvalidArgument)
		})
	}
}

func TestCourseByIDQueryHandler_ValidatesIDBeforeReading(t *testing.T) {
	r := findingmocks.NewCourseReader(t)

	_, err := finding.NewCourseByIDQueryHandler(r).Handle(reader(), finding.NewCourseByIDQuery("nope"))

	assert.ErrorIs(t, err, mooc.ErrInvalidCourseID)
}

func TestQueryHandlers_RequireAuthentication(t *testing.T) {
	anonymous := context.Background()
	cr, ar := findingmocks.NewCourseReader(t), findingmocks.NewAuthorReader(t) // no expectations: readers must not be reached

	tests := []struct {
		name string
		run  func() error
	}{
		{"course by id", func() error {
			_, err := finding.NewCourseByIDQueryHandler(cr).Handle(anonymous, finding.NewCourseByIDQuery(uuid.NewString()))
			return err
		}},
		{"courses page", func() error {
			_, err := finding.NewCoursesQueryHandler(cr).Handle(anonymous, finding.NewCoursesQuery(10, ""))
			return err
		}},
		{"authors by ids", func() error {
			_, err := finding.NewAuthorsByIDsQueryHandler(ar).Handle(anonymous, finding.NewAuthorsByIDsQuery([]string{uuid.NewString()}))
			return err
		}},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			assert.ErrorIs(t, tt.run(), auth.ErrUnauthenticated)
		})
	}
}
