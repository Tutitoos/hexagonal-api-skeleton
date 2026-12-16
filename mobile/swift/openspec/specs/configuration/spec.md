# configuration Specification

## Purpose
The app reaches exactly one server, chosen at build time. A build that cannot reach its server securely must not run.

## Requirements

### Requirement: Server address from build settings
The app SHALL read its server address from the `ApiBaseURL` key of its Info.plist, which the build fills from `API_BASE_URL` in `Config/*.xcconfig`. The app SHALL NOT read the address from environment variables or `.env` files.

#### Scenario: Release build
- **WHEN** the app is built in the Release configuration
- **THEN** its server address is the `API_BASE_URL` value from `Config/Release.xcconfig`

### Requirement: Secure server address
The system SHALL accept a server address only if it is `https`, or `http` to a loopback host in a DEBUG build. The address SHALL NOT contain user info, a query or a fragment, and SHALL be at most 2048 bytes. Any other value SHALL show the configuration error screen and no list.

#### Scenario: Release with cleartext
- **WHEN** a Release build has an `http` server address
- **THEN** the app shows the configuration error screen and no sync is possible

#### Scenario: Debug loopback
- **WHEN** a Debug build uses `http://127.0.0.1` or another loopback host
- **THEN** the address is accepted

#### Scenario: Address with credentials
- **WHEN** the address contains user info, such as `https://user@host`
- **THEN** the app shows the configuration error screen

#### Scenario: Unexpanded variable
- **WHEN** the build leaves `API_BASE_URL` unexpanded
- **THEN** the app shows the configuration error screen

### Requirement: No cleartext exceptions
The app bundle SHALL NOT declare App Transport Security exceptions. The architecture gate SHALL fail when a configuration file sets `NSAllowsArbitraryLoads`.

#### Scenario: Exception added
- **WHEN** a configuration file sets `NSAllowsArbitraryLoads`
- **THEN** `make gate` fails with rule `no-arbitrary-loads`
