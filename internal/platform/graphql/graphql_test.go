package graphql_test

import (
	"io"
	"log/slog"
	"testing"
	"time"

	"github.com/99designs/gqlgen/client"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/creating"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/command/commandmocks"
	"github.com/example/hexagonal-api-skeleton/kit/query/querymocks"
)

func newClientWith(t *testing.T, cb *commandmocks.Bus, qb *querymocks.Bus, cfg graphql.Config, tel telemetry.Telemetry) *client.Client {
	t.Helper()
	h, err := graphql.NewHandler(cb, qb, cfg, tel, slog.New(slog.NewTextHandler(io.Discard, nil)))
	require.NoError(t, err)
	return client.New(h)
}

func newClient(t *testing.T, cb *commandmocks.Bus, qb *querymocks.Bus) *client.Client {
	t.Helper()
	return newClientWith(t, cb, qb, graphql.Config{ComplexityLimit: 100, RequestTimeout: time.Second}, telemetry.Noop())
}

// errorText returns the GraphQL error list the client reports as text (it includes extensions.code).
func errorText(t *testing.T, err error) string {
	t.Helper()
	require.Error(t, err)
	return err.Error()
}

func TestCreateCourse_DispatchesTheExactCommand(t *testing.T) {
	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
	cb.On("Dispatch", mock.Anything, creating.NewCourseCommand("c1", "Go", "10h", "a1")).Return(nil)

	var resp struct{ CreateCourse struct{ ID string } }
	err := newClient(t, cb, qb).Post(
		`mutation { createCourse(input:{id:"c1", name:"Go", duration:"10h", authorId:"a1"}) { id } }`, &resp,
	)

	require.NoError(t, err)
	assert.Equal(t, "c1", resp.CreateCourse.ID)
}

func TestErrorsMapToExtensionCodes(t *testing.T) {
	tests := []struct {
		name     string
		err      error
		wantCode string
		wantMsg  string
	}{
		{"validation", mooc.ErrEmptyCourseName, "BAD_USER_INPUT", mooc.ErrEmptyCourseName.Error()},
		{"unauthenticated", auth.ErrUnauthenticated, "UNAUTHENTICATED", auth.ErrUnauthenticated.Error()},
		{"forbidden", auth.ErrForbidden, "FORBIDDEN", auth.ErrForbidden.Error()},
		{"not found", mooc.ErrAuthorNotFound, "NOT_FOUND", mooc.ErrAuthorNotFound.Error()},
		{"conflict", mooc.ErrCourseAlreadyExists, "CONFLICT", mooc.ErrCourseAlreadyExists.Error()},
		{"unknown error is hidden", assert.AnError, "INTERNAL", "internal error"},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
			cb.On("Dispatch", mock.Anything, mock.Anything).Return(tt.err)

			var resp any
			err := newClient(t, cb, qb).Post(
				`mutation { createCourse(input:{id:"c1", name:"", duration:"x", authorId:"a1"}) { id } }`, &resp,
			)

			msg := errorText(t, err)
			assert.Contains(t, msg, tt.wantCode)
			assert.Contains(t, msg, tt.wantMsg)
			if tt.wantCode == "INTERNAL" {
				assert.NotContains(t, msg, tt.err.Error(), "internal details must not leak")
			}
		})
	}
}

func TestNestedAuthorsAreLoadedWithOneBatchedQuery(t *testing.T) {
	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
	qb.On("Ask", mock.Anything, mock.MatchedBy(func(q any) bool { _, ok := q.(finding.CoursesQuery); return ok })).
		Return(finding.CoursesPage{Items: []finding.CourseResponse{
			{ID: "c1", Name: "A", AuthorID: "a1"},
			{ID: "c2", Name: "B", AuthorID: "a2"},
			{ID: "c3", Name: "C", AuthorID: "a1"},
		}}, nil)
	qb.On("Ask", mock.Anything, mock.MatchedBy(func(q any) bool { _, ok := q.(finding.AuthorsByIDsQuery); return ok })).
		Return(finding.AuthorsResponse{"a1": {ID: "a1", Name: "Ann"}, "a2": {ID: "a2", Name: "Bob"}}, nil).
		Once() // a second call would panic: N courses must not mean N author queries

	var resp struct {
		Courses struct {
			Nodes []struct {
				ID     string
				Author struct{ Name string }
			}
		}
	}
	err := newClient(t, cb, qb).Post(`{ courses(first: 10) { nodes { id author { name } } } }`, &resp)

	require.NoError(t, err)
	require.Len(t, resp.Courses.Nodes, 3)
	assert.Equal(t, "Ann", resp.Courses.Nodes[0].Author.Name)
	assert.Equal(t, "Bob", resp.Courses.Nodes[1].Author.Name)
	assert.Equal(t, "Ann", resp.Courses.Nodes[2].Author.Name)
	qb.AssertNumberOfCalls(t, "Ask", 2)
}

func TestIntrospectionIsOffByDefault(t *testing.T) {
	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)

	var resp any
	err := newClient(t, cb, qb).Post(`{ __schema { types { name } } }`, &resp)

	assert.Error(t, err)
}

func TestComplexityLimitRejectsHeavyQueries(t *testing.T) {
	cb, qb := commandmocks.NewBus(t), querymocks.NewBus(t)
	c := newClientWith(t, cb, qb, graphql.Config{ComplexityLimit: 3, RequestTimeout: time.Second}, telemetry.Noop())

	var resp any
	err := c.Post(`{ courses(first: 10) { nodes { id name duration author { id name } } } }`, &resp)

	require.Error(t, err)
	assert.Contains(t, err.Error(), "complexity")
}
