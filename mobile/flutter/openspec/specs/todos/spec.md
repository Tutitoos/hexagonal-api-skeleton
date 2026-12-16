# todos Specification

## Purpose
Users keep a personal list of tasks on the device. Adding and completing a task works offline, and the list reads the same whether or not the server is reachable.

## Requirements

### Requirement: Title validation
The system SHALL trim surrounding whitespace from a title. It SHALL reject a title that is empty after trimming, longer than 200 Unicode code points, or contains control, format, line-separator or paragraph-separator characters, failing with `invalid_title`.

#### Scenario: Valid title
- **WHEN** the user adds the title "  Buy milk  "
- **THEN** the stored title is "Buy milk"

#### Scenario: Invalid title
- **WHEN** the user adds a blank title, a title longer than 200 code points, or a title containing a line break
- **THEN** the system fails with `invalid_title` and stores nothing

### Requirement: Adding todos
The system SHALL create each new todo as open, with a fresh identifier and the device's current time as its creation time. It SHALL refuse a new todo once 5,000 todos are stored, failing with `too_many_todos` and leaving the stored list unchanged.

#### Scenario: Adding a todo
- **WHEN** the user submits a valid title
- **THEN** the todo appears in the list as open

#### Scenario: Store is full
- **WHEN** 5,000 todos are stored and the user adds another
- **THEN** the system fails with `too_many_todos` and the stored count stays 5,000

### Requirement: Completing todos
The system SHALL mark an open todo completed with the time of completion. Completing an already completed todo SHALL keep its first completion time. An unknown identifier SHALL fail with `todo_not_found` and change nothing.

#### Scenario: Completing an open todo
- **WHEN** the user completes an open todo
- **THEN** the todo is shown as completed

#### Scenario: Completing again
- **WHEN** the user completes a todo that is already completed
- **THEN** its completion time does not change

#### Scenario: Unknown identifier
- **WHEN** the complete action names an identifier that is not stored
- **THEN** the system fails with `todo_not_found` and stores nothing new

### Requirement: List order
The system SHALL list open todos before completed todos. Within each group it SHALL list the oldest creation time first, breaking ties by identifier.

#### Scenario: Mixed list
- **WHEN** the list holds open and completed todos created at different times
- **THEN** every open todo comes first, oldest first, followed by the completed todos, oldest first

### Requirement: Local-first storage
The system SHALL read and write the todo list on the device without network access, in a file private to the app. It SHALL refuse a stored file that is unreadable, larger than 8 MiB, not valid JSON, or written by an unsupported schema version, and SHALL leave that file unchanged.

#### Scenario: Corrupt file
- **WHEN** the stored file is not valid JSON
- **THEN** reading the list fails with `storage_corrupt` and the file is not rewritten

#### Scenario: Newer schema
- **WHEN** the stored file declares a schema version this build does not know
- **THEN** the system fails with `storage_version_unsupported` and the file is not rewritten

### Requirement: Payload-free domain errors
Every domain failure SHALL expose only one of the stable codes `invalid_title`, `too_many_todos`, `todo_not_found`, `invalid_token`, `invalid_endpoint`, `not_authenticated`, `remote_unavailable`, `remote_rejected`, `remote_response_invalid`, `remote_response_too_large`, `storage_unavailable`, `storage_corrupt`, `storage_version_unsupported`, `cancelled` or `unexpected`. It SHALL NOT carry titles, tokens, URLs, headers or response bodies.

#### Scenario: Error text
- **WHEN** any operation fails
- **THEN** the error is one of the listed codes and its description contains no user data

### Requirement: Cancellation is not a failure
A cancelled add, complete or sync operation SHALL stop with the code `cancelled` and SHALL change nothing it had not already committed.

#### Scenario: Cancelled operation
- **WHEN** the caller cancels a sync while it is running, or the screen that started it is closed
- **THEN** the operation stops with `cancelled` and leaves the stored list as it was before the cancelled step
