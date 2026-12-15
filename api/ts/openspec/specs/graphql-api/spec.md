# graphql-api Specification

## Purpose
GraphQL is the only API. REST exposes `GET /health` only. Errors travel in the GraphQL `errors` array with a stable `extensions.code`.

## Requirements

### Requirement: Single GraphQL endpoint
The system SHALL serve all business operations through `POST /graphql` and SHALL expose no other business REST endpoint.

#### Scenario: Health probe
- **WHEN** a client calls `GET /health`
- **THEN** the system responds 200 without requiring authentication

### Requirement: Stable error codes
The system SHALL report failures with `extensions.code` set to one of `BAD_USER_INPUT`, `NOT_FOUND`, `CONFLICT`, `UNAUTHENTICATED`, `FORBIDDEN` or `INTERNAL`, and SHALL NOT leak internal error messages for `INTERNAL`.

#### Scenario: Unknown course
- **WHEN** a client queries a course id that does not exist
- **THEN** the response contains an error with code `NOT_FOUND`

#### Scenario: Invalid input
- **WHEN** a client sends a mutation with an invalid id
- **THEN** the response contains an error with code `BAD_USER_INPUT`

#### Scenario: Duplicate
- **WHEN** a client creates a course whose id already exists
- **THEN** the response contains an error with code `CONFLICT`

#### Scenario: Unexpected failure
- **WHEN** an unexpected error occurs
- **THEN** the response contains code `INTERNAL` and a generic message

### Requirement: Query cost limits
The system SHALL reject operations whose complexity exceeds the configured limit and SHALL abort operations that run longer than the configured request timeout.

#### Scenario: Heavy query
- **WHEN** a query exceeds the complexity limit
- **THEN** the system rejects it with an error mentioning complexity and runs no handler

### Requirement: Introspection only in local
The system SHALL enable introspection and the playground only when `APP_ENV=local`.

#### Scenario: Production
- **WHEN** `APP_ENV` is not `local`
- **THEN** introspection queries are rejected and `/playground` is not served

### Requirement: No N+1 on relations
The system SHALL resolve an author relation of a list of courses with one batched query.

#### Scenario: Courses with authors
- **WHEN** a client lists N courses requesting each author
- **THEN** authors are loaded with one batched query, not N
