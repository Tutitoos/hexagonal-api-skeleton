// Package query defines the read-side contracts of the application.
package query

import "context"

// Bus asks queries to their registered handler.
type Bus interface {
	// Ask runs the handler registered for q.Type(). A query without handler is an error.
	Ask(context.Context, Query) (Response, error)
	// Register binds a handler to a query type.
	Register(Type, Handler)
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=querymocks --output=querymocks --name=Bus

// Type identifies a query.
type Type string

// Query is a request for data. It never changes state.
type Query interface {
	Type() Type
}

// Response is the read model returned by a query handler.
type Response any

// Handler answers a query.
type Handler interface {
	Handle(context.Context, Query) (Response, error)
}
