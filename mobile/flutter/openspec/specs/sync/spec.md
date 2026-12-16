# sync Specification

## Purpose
Todos are exchanged with the server when the user asks for it. The device keeps working without the server, and sync merges the two views without losing a todo.

## Requirements

### Requirement: Sign-in with a bearer token
The system SHALL accept a sign-in token only when it is 1 to 4096 bytes of RFC 6750 token68 characters. It SHALL store the token in the platform keystore: the Keychain on iOS, readable after the first unlock and never migrated to another device, and encrypted app-private storage on Android that is excluded from backup. The app SHALL NOT bundle any token.

#### Scenario: Valid token
- **WHEN** the user signs in with a well-formed token
- **THEN** the token is stored and the app returns to the list

#### Scenario: Malformed token
- **WHEN** the user signs in with a token containing spaces, quotes, line breaks, or more than 4096 bytes
- **THEN** the system fails with `invalid_token` and stores nothing

### Requirement: Sign-out
The system SHALL delete the stored token on sign-out and SHALL show the sign-in prompt. It SHALL NOT delete any local todo.

#### Scenario: Signing out
- **WHEN** the user signs out
- **THEN** no token remains stored, the list still shows local todos, and sync asks for sign-in

### Requirement: Fail closed without a credential
Sync SHALL make no remote call and SHALL change no local todo when no token is stored. It SHALL fail with `not_authenticated`.

#### Scenario: No token
- **WHEN** the user syncs without a stored token
- **THEN** the system fails with `not_authenticated` and sends no request

### Requirement: Snapshot exchange
Sync SHALL send the complete local list to `POST /v1/todos/sync` over HTTPS. It SHALL send the token only in the `Authorization: Bearer` header. It SHALL merge the response into the list as it is when the response arrives, so todos added while the request is in flight survive.

#### Scenario: Successful sync
- **WHEN** the server answers 2xx with a list of todos
- **THEN** the local list becomes the union of both lists, and the token appears only in the Authorization header

#### Scenario: Todo added during sync
- **WHEN** the user adds a todo while a sync request is in flight
- **THEN** the new todo is still stored after the sync completes

### Requirement: Merge rules
Merging SHALL union todos by identifier and SHALL keep the local title and creation time. Completion SHALL move forward only, keeping the earliest completion time when both sides completed a todo. Merging the same snapshot twice SHALL change nothing the second time.

#### Scenario: Both sides completed
- **WHEN** the same todo is completed locally and on the server at different times
- **THEN** the todo keeps the earlier completion time

#### Scenario: Repeated merge
- **WHEN** the same server snapshot is merged twice
- **THEN** the second merge changes nothing

### Requirement: Failure outcomes
Sync SHALL map server answers to domain errors: 401 to `not_authenticated`; other 4xx and every redirect to `remote_rejected`; 5xx and transport failures to `remote_unavailable`; a body over 4 MiB to `remote_response_too_large`; a malformed body or more than 5,000 todos to `remote_response_invalid`. A cancelled sync SHALL fail with `cancelled` and change nothing.

#### Scenario: Revoked token
- **WHEN** the server answers 401
- **THEN** the system fails with `not_authenticated`, the token stays stored, and the list asks the user to sign in again

#### Scenario: Redirect
- **WHEN** the server answers with a redirect
- **THEN** the system does not follow it and fails with `remote_rejected`

#### Scenario: Error text
- **WHEN** the server answers with an error status and a body that echoes the token or a title
- **THEN** the error carries neither the body nor the token

### Requirement: Transport limits
A sync request SHALL be abandoned when the server sends no data for 15 seconds, and every sync call SHALL end within 60 seconds in total. Connection setup SHALL time out after 10 seconds. Sync SHALL negotiate only TLS 1.2 or newer, SHALL send no cookies, and SHALL configure no HTTP cache.

#### Scenario: Slow server
- **WHEN** the server does not send data within 15 seconds
- **THEN** the request is abandoned and the sync fails with `remote_unavailable` without changing any local todo
