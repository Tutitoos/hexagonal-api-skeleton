# outbox Specification

## Purpose
Domain events are stored in the same transaction as the aggregate and delivered afterwards by a relay, so no event is lost or published for a rolled-back change.

## Requirements

### Requirement: Atomic event storage
The system SHALL persist a course's events in the same database transaction that saves the course.

#### Scenario: Rollback
- **WHEN** the transaction that saves a course is rolled back
- **THEN** no event for it remains in the outbox

### Requirement: At-least-once delivery
The relay SHALL publish pending events in order, mark them published only after delivery succeeds, and SHALL allow several relays to run without double publishing.

#### Scenario: Successful delivery
- **WHEN** the relay drains a pending `events.course.created`
- **THEN** its subscribers run once and the row is marked published

#### Scenario: Subscriber failure
- **WHEN** a subscriber fails
- **THEN** the event stays pending and the relay reports the error

### Requirement: Trace continuity
The outbox SHALL store the producer's W3C trace context with each event, and the relay SHALL start each delivery span linked to it.

#### Scenario: Linked delivery span
- **WHEN** an event produced inside a traced request is delivered
- **THEN** the delivery span has one link to the request's trace and no parent
