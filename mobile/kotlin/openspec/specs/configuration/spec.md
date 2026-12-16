# configuration Specification

## Purpose
The app reaches exactly one server, chosen at build time. A build that cannot reach its server securely must not run.

## Requirements

### Requirement: Server address from build settings
The app SHALL read its server address from the `API_BASE_URL` build field of the active build type in `app/build.gradle.kts`. The app SHALL NOT read the address from environment variables or files.

#### Scenario: Release build
- **WHEN** the app is built as release
- **THEN** its server address is the `API_BASE_URL` value declared for the release build type

### Requirement: Secure server address
The system SHALL accept a server address only if it is `https`, or `http` to `localhost`, `127.0.0.1` or `10.0.2.2` in a debug build. Any other value SHALL show the configuration error screen and no list.

#### Scenario: Release with cleartext
- **WHEN** a release build has an `http` server address
- **THEN** the app shows the configuration error screen and no sync is possible

#### Scenario: Debug loopback
- **WHEN** a debug build uses `http://127.0.0.1:8080`
- **THEN** the address is accepted and the debug network configuration permits cleartext to that host

#### Scenario: Debug emulator host
- **WHEN** a debug build uses `http://10.0.2.2:8080`
- **THEN** the address is accepted; the Swift app accepts loopback hosts only, so this emulator alias is specific to the Kotlin app

### Requirement: Address shape
A server address SHALL NOT contain user info, a query or a fragment. It SHALL be at most 2048 bytes, and any port SHALL be from 1 to 65535. A value that breaks these rules SHALL show the configuration error screen and no list.

#### Scenario: Address with credentials
- **WHEN** the address contains user info, such as `https://user@host`
- **THEN** the app shows the configuration error screen

#### Scenario: Blank address
- **WHEN** the build declares an empty `API_BASE_URL`
- **THEN** the app shows the configuration error screen

### Requirement: No cleartext outside debug
Release builds SHALL NOT permit cleartext traffic. The main manifest SHALL set `usesCleartextTraffic` to false, and cleartext exceptions SHALL exist only in the debug network configuration. The architecture gate SHALL fail when a main manifest or resource enables cleartext.

#### Scenario: Exception added to main
- **WHEN** a main manifest or resource sets `usesCleartextTraffic` or `cleartextTrafficPermitted` to true
- **THEN** `./gradlew architectureGate` fails with rule `manifest-hardening`
