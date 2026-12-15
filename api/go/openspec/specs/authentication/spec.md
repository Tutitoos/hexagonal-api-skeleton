# authentication Specification

## Purpose
Callers prove who they are with a signed JWT bearer token. The verified identity travels in the request context as a principal.

## Requirements

### Requirement: Token validation
The system SHALL accept only HS256 tokens signed with the configured secret that carry valid `exp`, `iss`, `aud` and `sub` claims, and SHALL reject any other algorithm, including `none`.

#### Scenario: Valid token
- **WHEN** a request carries a valid bearer token
- **THEN** the system exposes the token's subject and roles to the handlers

#### Scenario: Invalid token
- **WHEN** a request carries an expired, tampered, wrong-issuer, wrong-audience or `alg=none` token
- **THEN** the system responds 401 before reaching GraphQL

#### Scenario: No token
- **WHEN** a request carries no `Authorization` header
- **THEN** it continues as anonymous and protected operations fail with `UNAUTHENTICATED`

### Requirement: Secret management
The system SHALL refuse to start outside `APP_ENV=local` unless `APP_JWTSECRET` holds at least 32 bytes.

#### Scenario: Missing secret in production
- **WHEN** the service starts with `APP_ENV=production` and no `APP_JWTSECRET`
- **THEN** startup fails with a configuration error

#### Scenario: Local development
- **WHEN** the service starts with `APP_ENV=local` and no `APP_JWTSECRET`
- **THEN** it uses an insecure development secret
