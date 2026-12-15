package mcpserver_test

import (
	"context"
	"errors"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/modelcontextprotocol/go-sdk/mcp"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/creating"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
	"github.com/example/hexagonal-api-skeleton/internal/platform/mcpserver"
	"github.com/example/hexagonal-api-skeleton/internal/registering"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/command/commandmocks"
	"github.com/example/hexagonal-api-skeleton/kit/query/querymocks"
)

var discard = slog.New(slog.NewTextHandler(io.Discard, nil))

// connect serves the MCP handler with p as the authenticated principal (the role the JWT middleware plays in
// production) and returns a connected MCP client.
func connect(t *testing.T, cb *commandmocks.Bus, qb *querymocks.Bus, p auth.Principal) *mcp.ClientSession {
	t.Helper()
	h := mcpserver.NewHandler(mcpserver.Config{Name: "test", Version: "0"}, cb, qb, discard)
	ts := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h.ServeHTTP(w, r.WithContext(auth.WithPrincipal(r.Context(), p)))
	}))
	t.Cleanup(ts.Close)
	cs, err := mcp.NewClient(&mcp.Implementation{Name: "client", Version: "0"}, nil).
		Connect(context.Background(), &mcp.StreamableClientTransport{Endpoint: ts.URL, DisableStandaloneSSE: true}, nil)
	require.NoError(t, err)
	t.Cleanup(func() { _ = cs.Close() })
	return cs
}

func call(t *testing.T, cs *mcp.ClientSession, tool string, args map[string]any) *mcp.CallToolResult {
	t.Helper()
	res, err := cs.CallTool(context.Background(), &mcp.CallToolParams{Name: tool, Arguments: args})
	require.NoError(t, err, "a tool failure is a result with IsError, not a protocol error")
	return res
}

func text(t *testing.T, res *mcp.CallToolResult) string {
	t.Helper()
	require.NotEmpty(t, res.Content)
	tc, ok := res.Content[0].(*mcp.TextContent)
	require.True(t, ok, "content is %T", res.Content[0])
	return tc.Text
}

func TestListsTheTools(t *testing.T) {
	cs := connect(t, commandmocks.NewBus(t), querymocks.NewBus(t), auth.Principal{})

	res, err := cs.ListTools(context.Background(), nil)

	require.NoError(t, err)
	var names []string
	for _, tool := range res.Tools {
		names = append(names, tool.Name)
	}
	assert.ElementsMatch(t, []string{"register_author", "create_course", "get_course", "list_courses"}, names)
}

func TestCommandsReceiveTheRequestPrincipal(t *testing.T) {
	cb := commandmocks.NewBus(t)
	cb.On("Dispatch", mock.MatchedBy(func(ctx context.Context) bool {
		p, ok := auth.FromContext(ctx)
		return ok && p.Subject == "author-1" && p.HasRole(auth.RoleAuthor)
	}), creating.NewCourseCommand("c1", "Go", "10h", "author-1")).Return(nil).Once()
	cb.On("Dispatch", mock.Anything, registering.NewAuthorCommand("a1", "Ann")).Return(nil).Once()
	cs := connect(t, cb, querymocks.NewBus(t), auth.Principal{Subject: "author-1", Roles: []string{auth.RoleAuthor}})

	created := call(t, cs, "create_course", map[string]any{"id": "c1", "name": "Go", "duration": "10h", "author_id": "author-1"})
	registered := call(t, cs, "register_author", map[string]any{"id": "a1", "name": "Ann"})

	assert.False(t, created.IsError)
	assert.Equal(t, map[string]any{"id": "c1"}, created.StructuredContent)
	assert.False(t, registered.IsError)
}

func TestFailuresKeepTheGraphQLErrorCodes(t *testing.T) {
	tests := []struct {
		name     string
		err      error
		wantCode string
	}{
		{"not found", mooc.ErrAuthorNotFound, "NOT_FOUND"},
		{"forbidden", auth.ErrForbidden, "FORBIDDEN"},
		{"unauthenticated", auth.ErrUnauthenticated, "UNAUTHENTICATED"},
		{"invalid input", mooc.ErrInvalidCourseID, "BAD_USER_INPUT"},
		{"conflict", mooc.ErrCourseAlreadyExists, "CONFLICT"},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			cb := commandmocks.NewBus(t)
			cb.On("Dispatch", mock.Anything, mock.Anything).Return(tt.err)
			cs := connect(t, cb, querymocks.NewBus(t), auth.Principal{})

			res := call(t, cs, "create_course", map[string]any{"id": "c1", "name": "Go", "duration": "10h", "author_id": "a1"})

			assert.True(t, res.IsError)
			assert.Contains(t, text(t, res), tt.wantCode+":")
		})
	}
}

func TestInternalErrorsAreHidden(t *testing.T) {
	cb := commandmocks.NewBus(t)
	cb.On("Dispatch", mock.Anything, mock.Anything).Return(errors.New("pq: password authentication failed for user app"))
	cs := connect(t, cb, querymocks.NewBus(t), auth.Principal{})

	res := call(t, cs, "register_author", map[string]any{"id": "a1", "name": "Ann"})

	assert.True(t, res.IsError)
	assert.Equal(t, "INTERNAL: internal error", text(t, res))
}

func TestGetCourseAndListCourses(t *testing.T) {
	qb := querymocks.NewBus(t)
	course := finding.CourseResponse{ID: "c1", Name: "Go", Duration: "10h", AuthorID: "a1"}
	qb.On("Ask", mock.Anything, finding.NewCourseByIDQuery("c1")).Return(course, nil)
	qb.On("Ask", mock.Anything, finding.NewCoursesQuery(1, "c0")).
		Return(finding.CoursesPage{Items: []finding.CourseResponse{course}, EndCursor: "c1", HasNextPage: true}, nil)
	cs := connect(t, commandmocks.NewBus(t), qb, auth.Principal{Subject: "x"})

	got := call(t, cs, "get_course", map[string]any{"id": "c1"})
	page := call(t, cs, "list_courses", map[string]any{"first": 1, "after": "c0"})

	require.False(t, got.IsError)
	assert.Equal(t, map[string]any{"id": "c1", "name": "Go", "duration": "10h", "author_id": "a1"}, got.StructuredContent)
	require.False(t, page.IsError)
	assert.Equal(t, map[string]any{
		"courses":       []any{map[string]any{"id": "c1", "name": "Go", "duration": "10h", "author_id": "a1"}},
		"end_cursor":    "c1",
		"has_next_page": true,
	}, page.StructuredContent)
}

func TestToolInputIsValidatedBySchema(t *testing.T) {
	cb := commandmocks.NewBus(t) // no expectations: a malformed call must not reach the bus
	cs := connect(t, cb, querymocks.NewBus(t), auth.Principal{})

	res, err := cs.CallTool(context.Background(), &mcp.CallToolParams{Name: "create_course", Arguments: map[string]any{"id": 42}})

	// The SDK rejects it either as a protocol error or as a tool error; both are fine, reaching the bus is not.
	assert.True(t, err != nil || res.IsError)
}
