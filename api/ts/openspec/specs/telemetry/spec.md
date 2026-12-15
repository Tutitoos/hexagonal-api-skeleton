# telemetry Specification

## Purpose
The service emits OpenTelemetry traces and metrics over OTLP, and correlates logs with traces. It is off unless `APP_OTELENABLED=true`.

## Requirements

### Requirement: Opt-in export
The system SHALL export telemetry only when `APP_OTELENABLED=true`, using the exporter in `APP_OTELEXPORTER` (`otlp` or `stdout`) and the standard `OTEL_EXPORTER_OTLP_*` variables, and SHALL flush pending data on shutdown.

#### Scenario: Disabled
- **WHEN** telemetry is not enabled
- **THEN** no spans are recorded and no exporter is created

#### Scenario: Unknown exporter
- **WHEN** the exporter name is neither `otlp` nor `stdout`
- **THEN** startup fails

### Requirement: One trace per request
The system SHALL continue the caller's W3C `traceparent` and produce nested spans for the HTTP request, the GraphQL operation and each command or query.

#### Scenario: Incoming traceparent
- **WHEN** a request carries a `traceparent` header
- **THEN** the HTTP, GraphQL and command spans share its trace id and nest in that order

#### Scenario: Health probes
- **WHEN** a client calls `GET /health`
- **THEN** no span is recorded

### Requirement: Outcome semantics
Business errors (`BAD_USER_INPUT`, `NOT_FOUND`, `CONFLICT`, `UNAUTHENTICATED`, `FORBIDDEN`) SHALL be recorded in `app.outcome` (as the lowercase error code, `ok` on success) without marking the span as failed; only `INTERNAL` SHALL mark it failed.

#### Scenario: Not found
- **WHEN** a command fails with `NOT_FOUND`
- **THEN** the span status is unset and `app.outcome` is `not_found`

### Requirement: Metrics
The system SHALL record histograms `app.command.duration`, `app.query.duration` and `graphql.server.operation.duration`, counters `outbox.events.published` and `outbox.events.failed`, gauges `outbox.pending` and `outbox.oldest.age`, plus HTTP server and database connection pool metrics. Metric labels SHALL be low-cardinality (type, root field, outcome).

#### Scenario: Operation duration
- **WHEN** a mutation completes
- **THEN** `graphql.server.operation.duration` gains a sample labelled with operation type, root field and outcome

### Requirement: No sensitive data
The system SHALL NOT record GraphQL documents, variables, SQL parameters or client-chosen names as metric labels.

#### Scenario: Secret in a variable
- **WHEN** a request sends a secret in a GraphQL variable or argument
- **THEN** no span attribute or metric label contains it

### Requirement: Log correlation
Log records written inside a span SHALL carry `trace_id` and `span_id`.

#### Scenario: Request log
- **WHEN** the HTTP request log line is written for a traced request
- **THEN** it includes the request's trace id
