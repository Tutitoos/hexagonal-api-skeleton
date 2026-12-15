// Package registering is the use case "register an author" (write side).
package registering

import (
	"context"
	"errors"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/command"
)

// AuthorService registers authors.
type AuthorService struct{ authorRepository mooc.AuthorRepository }

// NewAuthorService builds an AuthorService.
func NewAuthorService(repo mooc.AuthorRepository) AuthorService {
	return AuthorService{authorRepository: repo}
}

// RegisterAuthor creates and saves an author.
func (s AuthorService) RegisterAuthor(ctx context.Context, id, name string) error {
	author, err := mooc.NewAuthor(id, name)
	if err != nil {
		return err
	}
	return s.authorRepository.Save(ctx, author)
}

// AuthorCommandType identifies AuthorCommand.
const AuthorCommandType command.Type = "command.registering.author"

// AuthorCommand asks to register an author.
type AuthorCommand struct{ id, name string }

// NewAuthorCommand builds an AuthorCommand.
func NewAuthorCommand(id, name string) AuthorCommand { return AuthorCommand{id: id, name: name} }

// Type implements command.Command.
func (AuthorCommand) Type() command.Type { return AuthorCommandType }

// AuthorCommandHandler handles AuthorCommand.
type AuthorCommandHandler struct{ service AuthorService }

// NewAuthorCommandHandler builds an AuthorCommandHandler.
func NewAuthorCommandHandler(service AuthorService) AuthorCommandHandler {
	return AuthorCommandHandler{service: service}
}

// Handle implements command.Handler.
func (h AuthorCommandHandler) Handle(ctx context.Context, cmd command.Command) error {
	c, ok := cmd.(AuthorCommand)
	if !ok {
		return errors.New("unexpected command")
	}
	// Policy: only admins register authors.
	p, err := auth.Require(ctx)
	if err != nil {
		return err
	}
	if !p.HasRole(auth.RoleAdmin) {
		return auth.ErrForbidden
	}
	return h.service.RegisterAuthor(ctx, c.id, c.name)
}
