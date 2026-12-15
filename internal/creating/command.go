package creating

import (
	"context"
	"errors"
	"strings"

	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/command"
)

// CourseCommandType identifies CourseCommand.
const CourseCommandType command.Type = "command.creating.course"

// CourseCommand asks to create a course.
type CourseCommand struct {
	id, name, duration, authorID string
}

// NewCourseCommand builds a CourseCommand.
func NewCourseCommand(id, name, duration, authorID string) CourseCommand {
	return CourseCommand{id: id, name: name, duration: duration, authorID: authorID}
}

// Type implements command.Command.
func (CourseCommand) Type() command.Type { return CourseCommandType }

// CourseCommandHandler handles CourseCommand.
type CourseCommandHandler struct{ service CourseService }

// NewCourseCommandHandler builds a CourseCommandHandler.
func NewCourseCommandHandler(service CourseService) CourseCommandHandler {
	return CourseCommandHandler{service: service}
}

// Handle implements command.Handler.
func (h CourseCommandHandler) Handle(ctx context.Context, cmd command.Command) error {
	c, ok := cmd.(CourseCommand)
	if !ok {
		return errors.New("unexpected command")
	}
	if err := authorize(ctx, c); err != nil {
		return err
	}
	return h.service.CreateCourse(ctx, c.id, c.name, c.duration, c.authorID)
}

// authorize is the policy of this use case: admins create courses for anyone;
// authors only for themselves (their JWT `sub` is their author id).
func authorize(ctx context.Context, c CourseCommand) error {
	p, err := auth.Require(ctx)
	if err != nil {
		return err
	}
	switch {
	case p.HasRole(auth.RoleAdmin):
		return nil
	case p.HasRole(auth.RoleAuthor) && strings.EqualFold(p.Subject, c.authorID):
		return nil
	default:
		return auth.ErrForbidden
	}
}
