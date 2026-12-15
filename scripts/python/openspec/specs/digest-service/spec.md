# digest-service Specification

## Purpose
`digest serve` exposes the same summary over HTTP for callers that cannot run the CLI. It summarises posted orders and returns the digest. It never delivers to a webhook and never writes state.

## Requirements

### Requirement: Public health
The service SHALL answer `GET /health` without authentication with status 200 and `{"status": "ok"}`.

#### Scenario: Health check
- **WHEN** a caller sends `GET /health` with no credentials
- **THEN** the response is 200 with `{"status": "ok"}`

### Requirement: Bearer authentication
The service SHALL require `Authorization: Bearer <token>` on `POST /digests`, compare the token in constant time, and accept the token only in the header.

#### Scenario: Missing credentials
- **WHEN** a request to `POST /digests` carries no `Authorization` header
- **THEN** the response is 401 with code `unauthorized` and a `WWW-Authenticate: Bearer` header

#### Scenario: Token in the query string
- **WHEN** a request carries the correct token only in the query string
- **THEN** the response is 401 with code `unauthorized`

### Requirement: Fail closed at startup
The service SHALL refuse to start unless `DIGEST_SERVICE_TOKEN` is set and holds at least 32 characters.

#### Scenario: Short token
- **WHEN** `digest serve` runs with a token of 31 characters
- **THEN** the process exits 2 with code `service_token_too_short` and does not listen

### Requirement: Bounded requests
The service SHALL reject a body larger than `DIGEST_SERVICE_MAX_BODY_BYTES` with 413 and SHALL reject more orders than `DIGEST_SERVICE_MAX_ORDERS` with 422, both before the orders are processed.

#### Scenario: Declared body over the limit
- **WHEN** the `Content-Length` header exceeds the body limit
- **THEN** the response is 413 with code `payload_too_large` and the body is not read

#### Scenario: Chunked body over the limit
- **WHEN** a chunked body grows beyond the limit
- **THEN** the response is 413 with code `payload_too_large`

#### Scenario: Too many orders
- **WHEN** the array holds more orders than the limit
- **THEN** the response is 422 with code `too_many_orders`

### Requirement: Summary response
A valid `POST /digests` SHALL respond 200 with the digest: `run_key`, `run_date` and `summary`, and SHALL NOT deliver anything.

#### Scenario: Valid request
- **WHEN** an authenticated request posts a JSON array of valid orders
- **THEN** the response is 200 and contains the `summary` with `accepted`, `rejected`, `totals` and `by_status`

#### Scenario: Body is not an array
- **WHEN** an authenticated request posts a JSON object
- **THEN** the response is 422 with code `invalid_body`

### Requirement: No internals in errors
The service SHALL return a stable error code and no stack trace, message or framework detail for any failure.

#### Scenario: Unexpected failure
- **WHEN** the summary raises an unexpected exception
- **THEN** the response is 500 with code `internal_error` and no traceback text

### Requirement: No documentation endpoints
The service SHALL NOT publish interactive API documentation or an OpenAPI document.

#### Scenario: Documentation request
- **WHEN** a caller requests `/docs` or `/openapi.json`
- **THEN** the response is 404 with code `not_found`
