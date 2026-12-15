package graphql

import (
	"context"
	"log/slog"

	"github.com/99designs/gqlgen/graphql"
	"github.com/vektah/gqlparser/v2/gqlerror"

	"github.com/example/hexagonal-api-skeleton/internal/platform/errcode"
)

// NewErrorPresenter is the only place where domain errors become GraphQL errors.
// The code comes from errcode; unknown (INTERNAL) errors are logged and hidden behind a generic message.
func NewErrorPresenter(log *slog.Logger) graphql.ErrorPresenterFunc {
	return func(ctx context.Context, err error) *gqlerror.Error {
		presented := graphql.DefaultErrorPresenter(ctx, err)
		if presented.Extensions == nil {
			presented.Extensions = map[string]any{}
		}
		if _, hasCode := presented.Extensions["code"]; hasCode { // validation errors raised by gqlgen itself
			return presented
		}

		code := errcode.Of(err)
		if code == errcode.Internal {
			log.ErrorContext(ctx, "graphql internal error", "error", err, "path", presented.Path.String())
			presented.Message = "internal error"
		}
		presented.Extensions["code"] = string(code)
		return presented
	}
}
