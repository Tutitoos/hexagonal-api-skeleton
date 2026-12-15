// Package finding is the read side: queries, read models and read ports.
package finding

import (
	"context"
	"errors"
	"fmt"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/query"
)

// MaxPageSize caps every paginated query.
const MaxPageSize = 100

// CourseResponse is the course read model.
type CourseResponse struct {
	ID       string
	Name     string
	Duration string
	AuthorID string
}

// AuthorResponse is the author read model.
type AuthorResponse struct {
	ID   string
	Name string
}

// CoursesPage is a page of courses. EndCursor is empty when there is no more data.
type CoursesPage struct {
	Items       []CourseResponse
	EndCursor   string
	HasNextPage bool
}

// AuthorsResponse holds authors by id. Missing ids are absent from the map.
type AuthorsResponse map[string]AuthorResponse

// CourseReader is the read port for courses.
type CourseReader interface {
	// ByID returns mooc.ErrCourseNotFound when missing.
	ByID(ctx context.Context, id string) (CourseResponse, error)
	// Page returns up to limit courses with id > after (keyset pagination). after may be empty.
	Page(ctx context.Context, after string, limit int) ([]CourseResponse, error)
}

// AuthorReader is the read port for authors.
type AuthorReader interface {
	// ByIDs returns the authors found; used by the GraphQL dataloader to avoid N+1.
	ByIDs(ctx context.Context, ids []string) ([]AuthorResponse, error)
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=findingmocks --output=findingmocks --name=CourseReader
//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=findingmocks --output=findingmocks --name=AuthorReader

// Query types.
const (
	CourseByIDQueryType query.Type = "query.finding.course_by_id"
	CoursesQueryType    query.Type = "query.finding.courses"
	AuthorsByIDsType    query.Type = "query.finding.authors_by_ids"
)

// CourseByIDQuery asks for one course.
type CourseByIDQuery struct{ id string }

// NewCourseByIDQuery builds a CourseByIDQuery.
func NewCourseByIDQuery(id string) CourseByIDQuery { return CourseByIDQuery{id: id} }

// Type implements query.Query.
func (CourseByIDQuery) Type() query.Type { return CourseByIDQueryType }

// CoursesQuery asks for a page of courses.
type CoursesQuery struct {
	first int
	after string
}

// NewCoursesQuery builds a CoursesQuery.
func NewCoursesQuery(first int, after string) CoursesQuery {
	return CoursesQuery{first: first, after: after}
}

// Type implements query.Query.
func (CoursesQuery) Type() query.Type { return CoursesQueryType }

// AuthorsByIDsQuery asks for several authors at once.
type AuthorsByIDsQuery struct{ ids []string }

// NewAuthorsByIDsQuery builds an AuthorsByIDsQuery.
func NewAuthorsByIDsQuery(ids []string) AuthorsByIDsQuery { return AuthorsByIDsQuery{ids: ids} }

// Type implements query.Query.
func (AuthorsByIDsQuery) Type() query.Type { return AuthorsByIDsType }

// CourseByIDQueryHandler answers CourseByIDQuery.
type CourseByIDQueryHandler struct{ reader CourseReader }

// NewCourseByIDQueryHandler builds a CourseByIDQueryHandler.
func NewCourseByIDQueryHandler(r CourseReader) CourseByIDQueryHandler {
	return CourseByIDQueryHandler{reader: r}
}

// Handle implements query.Handler.
func (h CourseByIDQueryHandler) Handle(ctx context.Context, q query.Query) (query.Response, error) {
	byID, ok := q.(CourseByIDQuery)
	if !ok {
		return nil, errors.New("unexpected query")
	}
	if _, err := auth.Require(ctx); err != nil { // policy: any authenticated caller can read
		return nil, err
	}
	id, err := mooc.NewCourseID(byID.id)
	if err != nil {
		return nil, err
	}
	return h.reader.ByID(ctx, id.String())
}

// CoursesQueryHandler answers CoursesQuery.
type CoursesQueryHandler struct{ reader CourseReader }

// NewCoursesQueryHandler builds a CoursesQueryHandler.
func NewCoursesQueryHandler(r CourseReader) CoursesQueryHandler {
	return CoursesQueryHandler{reader: r}
}

// Handle implements query.Handler.
func (h CoursesQueryHandler) Handle(ctx context.Context, q query.Query) (query.Response, error) {
	cq, ok := q.(CoursesQuery)
	if !ok {
		return nil, errors.New("unexpected query")
	}
	if _, err := auth.Require(ctx); err != nil { // policy: any authenticated caller can read
		return nil, err
	}
	if cq.first < 1 || cq.first > MaxPageSize {
		return nil, fmt.Errorf("%w: first must be between 1 and %d", mooc.ErrInvalidArgument, MaxPageSize)
	}
	after := ""
	if cq.after != "" {
		id, err := mooc.NewCourseID(cq.after)
		if err != nil {
			return nil, fmt.Errorf("%w: invalid cursor", mooc.ErrInvalidArgument)
		}
		after = id.String()
	}

	items, err := h.reader.Page(ctx, after, cq.first+1) // +1 to know if there is a next page
	if err != nil {
		return nil, err
	}
	page := CoursesPage{Items: items}
	if len(items) > cq.first {
		page.Items = items[:cq.first]
		page.HasNextPage = true
	}
	if n := len(page.Items); n > 0 {
		page.EndCursor = page.Items[n-1].ID
	}
	return page, nil
}

// AuthorsByIDsQueryHandler answers AuthorsByIDsQuery.
type AuthorsByIDsQueryHandler struct{ reader AuthorReader }

// NewAuthorsByIDsQueryHandler builds an AuthorsByIDsQueryHandler.
func NewAuthorsByIDsQueryHandler(r AuthorReader) AuthorsByIDsQueryHandler {
	return AuthorsByIDsQueryHandler{reader: r}
}

// Handle implements query.Handler.
func (h AuthorsByIDsQueryHandler) Handle(ctx context.Context, q query.Query) (query.Response, error) {
	aq, ok := q.(AuthorsByIDsQuery)
	if !ok {
		return nil, errors.New("unexpected query")
	}
	if _, err := auth.Require(ctx); err != nil { // policy: any authenticated caller can read
		return nil, err
	}
	authors, err := h.reader.ByIDs(ctx, aq.ids)
	if err != nil {
		return nil, err
	}
	res := make(AuthorsResponse, len(authors))
	for _, a := range authors {
		res[a.ID] = a
	}
	return res, nil
}
