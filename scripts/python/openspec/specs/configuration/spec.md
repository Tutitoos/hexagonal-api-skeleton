# configuration Specification

## Purpose
All settings come from `DIGEST_*` environment variables. A missing or invalid setting stops the program before any work, and no secret is ever printed.

## Requirements

### Requirement: Fail closed on invalid settings
The program SHALL refuse to run when a setting is malformed or out of range, and the error SHALL name the setting but not its value.

#### Scenario: Out-of-range row limit
- **WHEN** `DIGEST_MAX_INPUT_ROWS` is `0`
- **THEN** the process exits 2 with code `invalid_settings` naming `max_input_rows`

#### Scenario: Secret in a bad setting
- **WHEN** a secret is set and another setting is malformed
- **THEN** the error message contains the malformed setting's name and does not contain the secret

### Requirement: Webhook transport security
The webhook URL SHALL use https unless `DIGEST_ALLOW_INSECURE=true`, SHALL NOT carry credentials, and SHALL be accompanied by a token of at least 16 characters.

#### Scenario: Plain http without opt-in
- **WHEN** `DIGEST_WEBHOOK_URL` starts with `http://` and `DIGEST_ALLOW_INSECURE` is not `true`
- **THEN** the process exits 2 with code `webhook_requires_https`

#### Scenario: Credentials in the URL
- **WHEN** `DIGEST_WEBHOOK_URL` contains a user name or password
- **THEN** the process exits 2 with code `webhook_url_has_credentials`

### Requirement: State folder safety
The state file's folder SHALL exist and SHALL NOT be world-writable.

#### Scenario: World-writable folder
- **WHEN** the folder of the state file is writable by everyone
- **THEN** the process exits 2 with code `state_dir_world_writable`

### Requirement: Secrets stay out of output
Logs SHALL redact any key whose name contains `token`, `secret`, `password`, `authorization` or `credential`. Exceptions SHALL be logged by type only.

#### Scenario: A credential in a log field
- **WHEN** a log record carries a field named `webhook_token`
- **THEN** the field's value is written as `[redacted]`
