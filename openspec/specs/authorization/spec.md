# authorization Specification

## Purpose
Every command and query handler authorizes its caller as its first step. Roles are `admin` and `author`.

## Requirements

### Requirement: Authenticated callers only
Each handler SHALL fail with `UNAUTHENTICATED` when the context carries no principal.

#### Scenario: Anonymous mutation
- **WHEN** an anonymous client calls `createCourse`
- **THEN** the response has code `UNAUTHENTICATED` and nothing is persisted

### Requirement: Course creation
The system SHALL let an `admin` create a course for any author and an `author` create a course only for themselves.

#### Scenario: Author creates own course
- **WHEN** an author whose subject equals the `authorId` calls `createCourse`
- **THEN** the course is created

#### Scenario: Author creates for someone else
- **WHEN** an author calls `createCourse` with another author's id
- **THEN** the response has code `FORBIDDEN` and nothing is persisted

### Requirement: Author registration
The system SHALL let only an `admin` register authors.

#### Scenario: Non-admin registration
- **WHEN** an author calls `registerAuthor`
- **THEN** the response has code `FORBIDDEN`

### Requirement: Reads
The system SHALL let any authenticated user read courses and authors.

#### Scenario: Author lists courses
- **WHEN** an authenticated author queries `courses`
- **THEN** the courses are returned
