// Package graphql is the primary GraphQL adapter (gqlgen, schema-first).
// Regenerate with `go generate ./...` after changing schema/*.graphqls.
package graphql

//go:generate go run github.com/99designs/gqlgen generate

import (
	"context"
	"errors"
	"log/slog"
	"time"

	"github.com/99designs/gqlgen/graphql"
	gqlhandler "github.com/99designs/gqlgen/graphql/handler"
	"github.com/99designs/gqlgen/graphql/handler/extension"
	"github.com/99designs/gqlgen/graphql/handler/transport"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql/dataloader"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql/generated"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql/resolver"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/kit/command"
	"github.com/example/hexagonal-api-skeleton/kit/query"
)

// Config holds the GraphQL security limits.
type Config struct {
	ComplexityLimit int
	RequestTimeout  time.Duration
	// Introspection must be false outside local environments.
	Introspection bool
}

var errInternal = errors.New("internal error")

// NewHandler builds the GraphQL executor. The telemetry extension is registered first so its span and
// duration cover everything else (limits, loaders, resolvers).
func NewHandler(commandBus command.Bus, queryBus query.Bus, cfg Config, tel telemetry.Telemetry, log *slog.Logger) (*gqlhandler.Server, error) {
	srv := gqlhandler.New(generated.NewExecutableSchema(generated.Config{
		Resolvers: &resolver.Resolver{CommandBus: commandBus, QueryBus: queryBus},
	}))

	ext, err := newTelemetryExtension(tel)
	if err != nil {
		return nil, err
	}
	srv.Use(ext)
	srv.AddTransport(transport.POST{})
	srv.Use(extension.FixedComplexityLimit(cfg.ComplexityLimit))
	if cfg.Introspection {
		srv.Use(extension.Introspection{})
	}
	srv.SetErrorPresenter(NewErrorPresenter(log))
	srv.SetRecoverFunc(func(ctx context.Context, p any) error {
		log.ErrorContext(ctx, "graphql panic", "panic", p)
		return errInternal
	})

	// One set of loaders and one deadline per request.
	srv.AroundResponses(func(ctx context.Context, next graphql.ResponseHandler) *graphql.Response {
		ctx, cancel := context.WithTimeout(ctx, cfg.RequestTimeout)
		defer cancel()
		return next(dataloader.With(ctx, dataloader.New(queryBus)))
	})
	return srv, nil
}
