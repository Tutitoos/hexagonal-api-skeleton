// Package command defines the write-side contracts of the application.
package command

import "context"

// Bus dispatches commands to their registered handler.
type Bus interface {
	// Dispatch runs the handler registered for cmd.Type(). A command without handler is an error.
	Dispatch(context.Context, Command) error
	// Register binds a handler to a command type.
	Register(Type, Handler)
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=commandmocks --output=commandmocks --name=Bus

// Type identifies a command.
type Type string

// Command is a request to change state. It never returns data.
type Command interface {
	Type() Type
}

// Handler executes a command.
type Handler interface {
	Handle(context.Context, Command) error
}
