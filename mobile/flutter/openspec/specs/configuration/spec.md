# configuration Specification

## Purpose
The app reaches exactly one server, chosen at build time. A build that cannot reach its server securely must not run.

## Requirements

### Requirement: Server address from build settings
The app SHALL read its server address from the `API_BASE_URL` value passed at build time with `--dart-define`. The app SHALL NOT read the address from environment variables or files at run time.

#### Scenario: Release build
- **WHEN** the app is built in release mode with `--dart-define=API_BASE_URL=https://...`
- **THEN** its server address is that value

### Requirement: Secure server address
The system SHALL accept a server address only if it is `https`, or, in a debug build only, `http` to `localhost`, `127.0.0.1` or `10.0.2.2`. Release and profile builds SHALL accept `https` only. Any other value SHALL show the configuration error screen and no list.

#### Scenario: Release with cleartext
- **WHEN** a release build has an `http` server address
- **THEN** the app shows the configuration error screen and no sync is possible

#### Scenario: Profile with cleartext
- **WHEN** a profile build has an `http` server address
- **THEN** the app shows the configuration error screen and no sync is possible

#### Scenario: Debug loopback
- **WHEN** a debug build uses `http://127.0.0.1:8080`
- **THEN** the address is accepted, and the Android debug network configuration permits cleartext to that host

#### Scenario: Debug emulator host
- **WHEN** a debug build uses `http://10.0.2.2:8080`
- **THEN** the address is accepted

#### Scenario: Missing address
- **WHEN** the build passes no `API_BASE_URL`
- **THEN** the app shows the configuration error screen and no list

### Requirement: Address shape
A server address SHALL NOT contain user info, a query or a fragment. It SHALL be at most 2048 bytes, and any port SHALL be from 1 to 65535. A value that breaks these rules SHALL show the configuration error screen and no list.

#### Scenario: Address with credentials
- **WHEN** the address contains user info, such as `https://user@host`
- **THEN** the app shows the configuration error screen

#### Scenario: Unexpanded variable
- **WHEN** the build leaves `API_BASE_URL` unexpanded, such as `$(API_BASE_URL)`
- **THEN** the app shows the configuration error screen

### Requirement: No cleartext outside debug
Release builds SHALL NOT permit cleartext traffic. The main Android manifest SHALL set `usesCleartextTraffic` to false, cleartext exceptions SHALL exist only in the debug network configuration, and the iOS app SHALL declare no App Transport Security exception. The architecture gate SHALL fail when a main manifest or the iOS configuration enables cleartext.

#### Scenario: Exception added to main
- **WHEN** a main manifest sets `usesCleartextTraffic` or `cleartextTrafficPermitted` to true
- **THEN** `make gate` fails with rule `manifest-hardening`

#### Scenario: ATS exception added
- **WHEN** the iOS `Info.plist` declares `NSAllowsArbitraryLoads`
- **THEN** `make gate` fails with rule `ios-no-ats-exception`
