// Package inmemory holds in-process implementations of the command, query and event buses.
package inmemory

import (
	"context"
	"errors"
	"fmt"
	"sync"

	"github.com/example/hexagonal-api-skeleton/kit/command"
	"github.com/example/hexagonal-api-skeleton/kit/event"
	"github.com/example/hexagonal-api-skeleton/kit/query"
)

// CommandBus is an in-memory command.Bus.
type CommandBus struct {
	mu       sync.RWMutex
	handlers map[command.Type]command.Handler
}

// NewCommandBus builds a CommandBus.
func NewCommandBus() *CommandBus { return &CommandBus{handlers: map[command.Type]command.Handler{}} }

// Dispatch implements command.Bus.
func (b *CommandBus) Dispatch(ctx context.Context, cmd command.Command) error {
	b.mu.RLock()
	h, ok := b.handlers[cmd.Type()]
	b.mu.RUnlock()
	if !ok {
		return fmt.Errorf("no handler registered for command %q", cmd.Type())
	}
	return h.Handle(ctx, cmd)
}

// Register implements command.Bus.
func (b *CommandBus) Register(t command.Type, h command.Handler) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.handlers[t] = h
}

// QueryBus is an in-memory query.Bus.
type QueryBus struct {
	mu       sync.RWMutex
	handlers map[query.Type]query.Handler
}

// NewQueryBus builds a QueryBus.
func NewQueryBus() *QueryBus { return &QueryBus{handlers: map[query.Type]query.Handler{}} }

// Ask implements query.Bus.
func (b *QueryBus) Ask(ctx context.Context, q query.Query) (query.Response, error) {
	b.mu.RLock()
	h, ok := b.handlers[q.Type()]
	b.mu.RUnlock()
	if !ok {
		return nil, fmt.Errorf("no handler registered for query %q", q.Type())
	}
	return h.Handle(ctx, q)
}

// Register implements query.Bus.
func (b *QueryBus) Register(t query.Type, h query.Handler) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.handlers[t] = h
}

// EventBus is a synchronous in-memory event.Bus.
type EventBus struct {
	mu       sync.RWMutex
	handlers map[event.Type][]event.Handler
}

// NewEventBus builds an EventBus.
func NewEventBus() *EventBus { return &EventBus{handlers: map[event.Type][]event.Handler{}} }

// Publish implements event.Publisher. It runs every handler and joins their errors.
func (b *EventBus) Publish(ctx context.Context, events []event.Event) error {
	var errs []error
	for _, evt := range events {
		b.mu.RLock()
		hs := b.handlers[evt.Type()]
		b.mu.RUnlock()
		for _, h := range hs {
			if err := h.Handle(ctx, evt); err != nil {
				errs = append(errs, err)
			}
		}
	}
	return errors.Join(errs...)
}

// Subscribe implements event.Subscriber.
func (b *EventBus) Subscribe(t event.Type, h event.Handler) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.handlers[t] = append(b.handlers[t], h)
}
