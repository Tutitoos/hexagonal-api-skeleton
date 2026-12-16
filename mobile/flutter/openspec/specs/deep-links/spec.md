# deep-links Specification

## Purpose
Links from outside the app can open the list or one todo. A link navigates; it never changes data.

## Requirements

### Requirement: Strict link grammar
The app SHALL act only on `todos://list` and `todos://todo/<uuid>`. The identifier SHALL be a canonical 8-4-4-4-12 hexadecimal UUID in either letter case. The app SHALL ignore every other URL, including links with a query, fragment, port, user info, percent-encoding, uppercase route words, trailing segments, or more than 128 bytes.

#### Scenario: Known link
- **WHEN** the app opens `todos://list`
- **THEN** the navigation path is cleared and the list shows

#### Scenario: Rejected link
- **WHEN** the app opens `todos://list?x=1`, `todos://LIST`, or `todos://todo/%41`
- **THEN** the navigation path does not change

### Requirement: Parsed route only
The app SHALL parse a link into a fixed route before it navigates. It SHALL NOT forward the URL itself to any other component.

#### Scenario: Navigation
- **WHEN** the app opens a valid link
- **THEN** only the parsed route changes the navigation path

### Requirement: Launch link
The app SHALL apply a link the platform hands over at launch through the same parser. A launch route without the scheme SHALL be read as the path of a `todos://` link.

#### Scenario: Cold start from a link
- **WHEN** the app is started by `todos://todo/<uuid>`
- **THEN** the detail of that todo shows as the first screen above the list

### Requirement: Todo link
A `todos://todo/<uuid>` link SHALL open that todo's detail. If no such todo is stored, the detail SHALL show a not-found state rather than an error.

#### Scenario: Stored todo
- **WHEN** the app opens a link to a stored todo
- **THEN** the detail shows its title and completion state

#### Scenario: Unknown todo
- **WHEN** the app opens a link to an identifier that is not stored
- **THEN** the detail shows the not-found state

### Requirement: Links navigate only
A deep link SHALL NOT create, complete or sync todos, and SHALL NOT change the stored credential.

#### Scenario: Link to a todo
- **WHEN** the app opens a todo link
- **THEN** the stored todos and the credential are unchanged
