// Package event defines the domain event contracts.
package event

import (
	"context"
	"time"

	"github.com/google/uuid"
)

// Publisher publishes domain events. Application services depend only on this.
type Publisher interface {
	Publish(context.Context, []Event) error
}

// Subscriber registers event handlers.
type Subscriber interface {
	Subscribe(Type, Handler)
}

// Bus is a Publisher and a Subscriber.
type Bus interface {
	Publisher
	Subscriber
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=eventmocks --output=eventmocks --name=Publisher

// Handler reacts to an event. Delivery is at-least-once, so handlers must be idempotent.
type Handler interface {
	Handle(context.Context, Event) error
}

// Type identifies a domain event.
type Type string

// Event is something that happened in the domain.
type Event interface {
	ID() string
	AggregateID() string
	OccurredOn() time.Time
	Type() Type
}

// BaseEvent carries the common event fields. Fields are exported so events survive JSON (outbox).
type BaseEvent struct {
	EventID  string    `json:"event_id"`
	AggrID   string    `json:"aggregate_id"`
	Occurred time.Time `json:"occurred_on"`
}

// NewBaseEvent creates the common fields for an event of the given aggregate.
func NewBaseEvent(aggregateID string) BaseEvent {
	return BaseEvent{EventID: uuid.NewString(), AggrID: aggregateID, Occurred: time.Now().UTC()}
}

// ID returns the unique event identifier.
func (b BaseEvent) ID() string { return b.EventID }

// AggregateID returns the identifier of the aggregate that emitted the event.
func (b BaseEvent) AggregateID() string { return b.AggrID }

// OccurredOn returns when the event happened.
func (b BaseEvent) OccurredOn() time.Time { return b.Occurred }
