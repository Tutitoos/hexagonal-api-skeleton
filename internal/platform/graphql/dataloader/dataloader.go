// Package dataloader batches nested lookups per request to avoid N+1 queries.
package dataloader

import (
	"context"
	"fmt"
	"time"

	"github.com/vikstrous/dataloadgen"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
	"github.com/example/hexagonal-api-skeleton/kit/query"
)

type ctxKey struct{}

// Loaders groups the per-request loaders.
type Loaders struct {
	Author *dataloadgen.Loader[string, *finding.AuthorResponse]
}

// New builds loaders that fetch through the query bus. Create one set per request.
func New(queryBus query.Bus) *Loaders {
	return &Loaders{
		Author: dataloadgen.NewLoader(authorsBatch(queryBus), dataloadgen.WithWait(2*time.Millisecond)),
	}
}

// With stores the loaders in ctx.
func With(ctx context.Context, l *Loaders) context.Context {
	return context.WithValue(ctx, ctxKey{}, l)
}

// For returns the loaders stored by With. It panics if the middleware is missing: that is a wiring bug.
func For(ctx context.Context) *Loaders {
	l, ok := ctx.Value(ctxKey{}).(*Loaders)
	if !ok {
		panic("dataloader: loaders not found in context")
	}
	return l
}

func authorsBatch(bus query.Bus) func(context.Context, []string) ([]*finding.AuthorResponse, []error) {
	return func(ctx context.Context, ids []string) ([]*finding.AuthorResponse, []error) {
		out := make([]*finding.AuthorResponse, len(ids))
		errs := make([]error, len(ids))

		res, err := bus.Ask(ctx, finding.NewAuthorsByIDsQuery(ids))
		if err == nil {
			if _, ok := res.(finding.AuthorsResponse); !ok {
				err = fmt.Errorf("unexpected response %T", res)
			}
		}
		if err != nil {
			for i := range errs {
				errs[i] = err
			}
			return out, errs
		}

		authors := res.(finding.AuthorsResponse)
		for i, id := range ids {
			if a, ok := authors[id]; ok {
				out[i] = &a
			} else {
				errs[i] = mooc.ErrAuthorNotFound
			}
		}
		return out, errs
	}
}
