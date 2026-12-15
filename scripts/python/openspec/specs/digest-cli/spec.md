# digest-cli Specification

## Purpose
The `digest` command validates a file of orders, summarises it and delivers the summary once. It is the batch entry point; the HTTP service is the same core behind a different door.

## Requirements

### Requirement: Output contract
The CLI SHALL write exactly one JSON document per invocation to stdout, and SHALL write logs only to stderr as one JSON object per line.

#### Scenario: A successful run
- **WHEN** `digest check --input orders.csv` completes
- **THEN** stdout holds one JSON document with `status`, `run_key`, `run_date` and `summary`, and stderr holds only log lines

#### Scenario: A failed run
- **WHEN** the input file does not exist
- **THEN** stdout holds `{"status": "error", "code": "unreadable"}` and the process exits 1

### Requirement: Exit codes
The CLI SHALL exit 0 on success, 1 on a runtime failure, 2 on a usage or configuration error, and 3 when the input is rejected.

#### Scenario: Usage error
- **WHEN** a command is run without `--input` or with an unknown option
- **THEN** the process exits 2

#### Scenario: Strict run with rejected rows
- **WHEN** `--strict` is given and at least one row is rejected
- **THEN** the process exits 3 and delivers nothing

#### Scenario: Input over a limit
- **WHEN** the file is larger than `DIGEST_MAX_INPUT_BYTES` or has more rows than `DIGEST_MAX_INPUT_ROWS`
- **THEN** the process exits 3 with code `too_large` or `too_many_rows`

### Requirement: Format inference
The CLI SHALL infer the input format from the file extension (`.csv` or `.json`) unless `--format` is given.

#### Scenario: Unknown extension
- **WHEN** the file has no `.csv` or `.json` extension and no `--format` is given
- **THEN** the process exits 2 with code `format_not_inferable`

### Requirement: Delivery is at most once per input and day
A `run` SHALL deliver a digest only when its run key is not yet recorded in the state file. A run key SHALL be derived from the content of the input and the run date.

#### Scenario: Repeat of the same input
- **WHEN** the same input is run twice with the same state file on the same day
- **THEN** the first run delivers and the second run reports status `skipped` without calling the sink

#### Scenario: Same input on another day
- **WHEN** the same input is run on the next day
- **THEN** the run delivers again

#### Scenario: Failed delivery
- **WHEN** the sink fails
- **THEN** the run key is not recorded, so the next run delivers

### Requirement: Dry runs have no side effects
A `check` or a `run --dry-run` SHALL build the digest without calling any sink, taking the state lock or writing the state file.

#### Scenario: Dry run with a state file
- **WHEN** `digest run --dry-run --state-file state.json` is run
- **THEN** the status is `dry_run`, no state file is created and no delivery is sent

### Requirement: Webhook runs need a state file
A `run --sink webhook` SHALL refuse to start unless a state file is given by `--state-file` or `DIGEST_STATE_FILE`.

#### Scenario: Webhook without state
- **WHEN** `--sink webhook` is given and no state file is configured
- **THEN** the process exits 2 with code `state_file_required` and sends nothing

### Requirement: Stdout sink
The `stdout` sink SHALL print the delivered digest as the single JSON document of the run.

#### Scenario: Delivery to stdout
- **WHEN** `digest run --input orders.csv` completes with status delivered
- **THEN** stdout holds exactly one document whose `status` is `delivered`
