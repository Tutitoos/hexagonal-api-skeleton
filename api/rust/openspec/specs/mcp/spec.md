# mcp Specification

## Purpose
AI agents can use the application through the Model Context Protocol. The MCP endpoint is an optional second entry point to the same use cases as GraphQL: same authentication, same authorization, same error codes. It is off unless enabled.

## Requirements

### Requirement: Opt-in endpoint
The system SHALL serve MCP at `/mcp` only when `APP_MCPENABLED=true`, and SHALL respond 404 for `/mcp` otherwise.

#### Scenario: Disabled by default
- **WHEN** the service starts without `APP_MCPENABLED`
- **THEN** `POST /mcp` responds 404

#### Scenario: Enabled
- **WHEN** the service starts with `APP_MCPENABLED=true`
- **THEN** `POST /mcp` accepts MCP JSON-RPC requests

### Requirement: Stateless transport
The system SHALL serve MCP over streamable HTTP without server-side sessions, answering each POST with a JSON response.

#### Scenario: No session affinity
- **WHEN** a client sends `tools/list` or `tools/call` to any instance behind a load balancer
- **THEN** the instance answers without requiring a previous request on that instance

### Requirement: Tools mirror the use cases
The system SHALL expose the tools `register_author`, `create_course`, `get_course` and `list_courses`, each executing the same command or query as the equivalent GraphQL operation, with a JSON Schema for its input and structured output.

#### Scenario: Listing tools
- **WHEN** a client calls `tools/list`
- **THEN** the four tools are returned with their input schemas

#### Scenario: Malformed input
- **WHEN** a client calls a tool with arguments that do not match its schema
- **THEN** the call fails and no command or query is executed

### Requirement: Same authentication as GraphQL
The system SHALL authenticate `/mcp` with the same bearer JWT as `/graphql`, and the authenticated principal SHALL reach the use-case handlers that authorize the call.

#### Scenario: Invalid token
- **WHEN** a request to `/mcp` carries an invalid or expired bearer token
- **THEN** the system responds 401 before any tool runs

#### Scenario: Anonymous call
- **WHEN** a client without a token calls a tool
- **THEN** the tool result is an error with code `UNAUTHENTICATED`

#### Scenario: Authorization is not bypassed
- **WHEN** an author calls `register_author`
- **THEN** the tool result is an error with code `FORBIDDEN` and no author is registered

### Requirement: Tool errors carry the API error codes
The system SHALL report tool failures as results with `isError` true and text starting with the same code GraphQL uses (`BAD_USER_INPUT`, `NOT_FOUND`, `CONFLICT`, `UNAUTHENTICATED`, `FORBIDDEN`, `INTERNAL`), and SHALL NOT include internal error details for `INTERNAL`.

#### Scenario: Unknown course
- **WHEN** a client calls `get_course` with an id that does not exist
- **THEN** the result is an error whose text starts with `NOT_FOUND:`

#### Scenario: Unexpected failure
- **WHEN** a tool fails with an unexpected error
- **THEN** the result text is `INTERNAL: internal error` and the cause is only logged

### Requirement: Observable like any other request
Every MCP request SHALL produce the HTTP server span and the command or query spans and metrics defined in the telemetry capability, with no MCP-specific instrument.

#### Scenario: Tool call in a trace
- **WHEN** a traced client calls `create_course`
- **THEN** the trace contains the HTTP span and a command span for the create-course command
