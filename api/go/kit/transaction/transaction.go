// Package transaction defines the unit-of-work contract used by application services.
package transaction

import "context"

// Transactor runs fn inside one transaction. The transaction travels in the context,
// so every repository called with that context joins it. fn error rolls back.
type Transactor interface {
	Do(ctx context.Context, fn func(ctx context.Context) error) error
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=transactionmocks --output=transactionmocks --name=Transactor
