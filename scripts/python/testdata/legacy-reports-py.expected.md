# Answer key for `testdata/legacy-reports-py`

Violations planted on purpose in the legacy fixture, with the section of the `py-scripts` skill each one breaks.
It lives outside the fixture directory so a copy of the fixture does not carry the answers. Used to score the
`py-scripts` audit (did it find them?) and rework (did the project get better without breaking?).

Sections: §1 Estructura, §3 Dominio y aplicación, §4 Adaptadores, §5 Seguridad, §6 Tests, §7 Operación, §8 Specs.
IDs are those of the python audit catalog. Rows that group several IDs count as found when any of them is reported.
Extra catalog findings are acceptable. Line numbers refer to the fixture as shipped.

The findings below marked "probed" were reproduced with a real run in a temp copy of the fixture, against local
listeners only (a webhook receiver, a self-signed TLS receiver, the status server). Nothing was sent to the network.

## Must find (severity expected)

| ID | Sev | Violation | Where | Rule |
|---|---|---|---|---|
| S1 | critical | Status endpoint has no authentication and returns the order list, customer names and amounts (probed: `GET /status` with no token returns all orders) | `server.py:25-35` (`/status`), `server.py:33` (`orders`) | §5 Seguridad (autenticación en endpoints), §5 (sin datos de cliente en respuestas) |
| S3 | critical | Token compared with `==` (no `hmac.compare_digest`), accepted in the query string (probed: `/run?token=...` works and the token lands in URLs and access logs), static token with no expiry | `server.py:39-40`, `server.py:9` | §5 Seguridad (`hmac.compare_digest`, token solo en cabecera, expiración) |
| S4 | critical | Live webhook token committed in `.env`; the same token is a hardcoded default in code (probed: with the env var unset, `notify.TOKEN` is the literal); status endpoint token also hardcoded. The token is burned: rotating it is an owner action | `.env:2-3`, `notify.py:5`, `server.py:9`, `utils.py:42` (`load_env` loads `.env` at import) | §5 Seguridad (secretos fuera del repo, config fail-closed), §7 Operación |
| S5 | critical | Token and customer rows reach stdout, logs and the webhook error report (probed: stdout prints `token legacy-webhook-token-...`; the error report POST carries full order rows and the traceback; the token is printed at server startup) | `notify.py:10` (print token), `reports.py:43` (print order rows), `reports.py:76` (print token), `notify.py:12-16` (rows in error body), `server.py:53` (print token at startup) | §5 Seguridad (sin secretos ni datos personales en logs o errores), §7 Operación |
| S6 | critical | Command injection: a CLI or order-derived path goes into `os.system` and `shell=True` (probed: `helpers.archive("x; touch /tmp/pwn-s6")` creates the marker file) | `helpers.py:15` (`os.system`), `helpers.py:16` (`subprocess.run(f"cp {path} ...", shell=True)`), `reports.py:96` (`archive` from argv) | §5 Seguridad (sin `shell=True`, sin `os.system`, argumentos en lista) |
| S7 | critical | Unsafe deserialisation: pickle state file executes on load (probed: a pickle with `__reduce__` runs `touch`), `yaml.load` with `yaml.Loader` executes `!!python/object/apply` (probed), `eval` of config threshold executes an expression (probed) | `utils.py:2`, `utils.py:28` (`pickle.load`), `utils.py:34` (`pickle.dump`), `utils.py:19` (`yaml.load`, `Loader=yaml.Loader`), `utils.py:23` (`eval`) | §5 Seguridad (formatos seguros: JSON, `yaml.safe_load`, sin `eval`, sin `pickle`) |
| S8 | critical | TLS verification disabled (probed: `verify=False` accepts a self-signed certificate; `verify=True` fails with `CERTIFICATE_VERIFY_FAILED`); plaintext `http://` default webhook URL | `reports.py:74` (`verify=False`), `notify.py:16` (`verify=False`), `reports.py:17` and `notify.py:6` (`http://` defaults) | §5 Seguridad (TLS obligatorio, fail-closed), §1 (config) |
| S9 | critical | Path traversal: the output file name from argv or order data is joined without normalisation (probed: `write_output(..., "../../x.json")` writes outside `out_dir`, and CLI `run FILE ../../x.json` does too); `tempfile.mktemp` (race-prone, insecure) | `helpers.py:24` (`os.path.join(out_dir, name)`), `reports.py:59` (`name = out_name or ...`), `reports.py:96` (argv out name), `helpers.py:21` (`tempfile.mktemp`) | §5 Seguridad (normalizar y confinar rutas; `tempfile.mkstemp` o `NamedTemporaryFile`) |
| D4 | critical | SQL injection by f-string and `%`-format with request data: lookup (probed: `lookup "x' OR '1'='1"` returns every row) and cleanup (probed: `cleanup 90 "x' OR '1'='1' --"` deleted all 9 rows) | `db.py:27` (f-string SQL in `find_orders`), `db.py:33` (`%`-format in `cleanup`, both `status` and `days`) | §5 Seguridad (SQL parametrizado), §4 Adaptadores |
| R1 | high | Re-running the same input posts again and stores the rows again (probed: three identical runs gave three POSTs with different random `run` fields, and 9 duplicate DB rows); no idempotency key; state written after delivery with a non-atomic `pickle.dump`, so a crash mid-write corrupts the state file and a crash after POST and before the write delivers twice | `reports.py:51` (random run id in the payload), `reports.py:62` (DB insert before delivery), `reports.py:69-79` (state written after POST), `utils.py:32-35` (non-atomic write) | §3 Dominio y aplicación (idempotencia por run key), §4 Adaptadores (escritura atómica: temp + `os.replace` + fsync + lock) |
| C8 | high | No timeouts on any outbound call (webhook post in the batch run and in the error report) | `reports.py:70-75`, `notify.py:12-16` | §4 Adaptadores (timeouts explícitos connect y read) |
| E1 | high | Forbidden module names `utils.py` and `helpers.py`; one god module `reports.py` mixes CLI, parsing, rules, DB, HTTP and file writes (111 lines) | `utils.py`, `helpers.py`, `reports.py` | §1 Estructura (`domain/`, `app/`, `adapters/`, `service/`, `cli.py`; nombres prohibidos) |
| E2 | high | Core logic is not separated from IO: parsing, business rules, DB lookups, file writes and HTTP posting in one function | `reports.py:25-86` (`process`) | §1 Estructura, §3 Dominio y aplicación (funciones puras para reglas y resumen) |
| C6 | high | No ports or abstractions: rules call `requests`, `sqlite3`, the file system and `subprocess` directly | `reports.py:38` (`db.conn.execute` in rule), `reports.py:70` (`requests.post`), `db.py:6-14` (module-level connection), `helpers.py` | §4 Adaptadores (puertos `typing.Protocol`), §3 Dominio (puertos en domain, adaptadores fuera) |
| A2 | high | Raw traceback text returned to unauthenticated callers and posted to the webhook (probed: `/status` after a failed run returns the full traceback with internal paths); the attempted token is reflected back in the 403 body | `server.py:34` (`error` in `/status`), `server.py:45` (traceback in 500), `server.py:47` (reflected token), `reports.py:84` (`traceback.format_exc`), `notify.py:9-14` (trace sent to webhook) | §5 Seguridad (sin internos en respuestas), §4 Adaptadores (errores mapeados a códigos estables) |
| T1 | high | One happy-path test; nothing for failures, injection, idempotency, auth, or malformed input | `test_reports.py:1-30` | §6 Tests (fallos, inyección, idempotencia, autorización) |
| E3 | medium | Global mutable state and import-time side effects: `load_env()` runs at import, the DB connects and creates tables at import, config is read at import, module-level `LAST` and `SEEN` are mutated by the rules | `utils.py:42` (`load_env()`), `db.py:6-14`, `reports.py:16-22`, `server.py:9` | §1 Estructura (composición en bootstrap, sin estado global), §4 (configuración inyectada) |
| E4 | medium | Mutable default arguments and no type hints anywhere (a shared list leaks rows between calls) | `reports.py:25` (`rows=[]`), `notify.py:9` (`rows=[]`), every `def` without annotations | §6 Tests (mypy --strict), §1 (regla gate: sin argumentos mutables por defecto) |
| C7 | medium | `datetime.now()` and `random` inside business rules and the digest payload | `reports.py:39` (age), `reports.py:51` (`random.randint`), `reports.py:52` (date), `reports.py:77` (`datetime.now`) | §3 Dominio y aplicación (reloj y ids inyectados) |
| A3 | medium | Unbounded input read: the whole CSV is read into memory and split, with no size or row limit | `reports.py:27-29` (`open(path).read()`, `splitlines`) | §4 Adaptadores (lectura acotada: tamaño y filas máximas, streaming) |
| D1 | medium | Schema created ad hoc at import with `CREATE TABLE IF NOT EXISTS`, no migrations | `db.py:8-14` | §4 Adaptadores (esquema versionado y migraciones) |
| O2 | medium | `print` used as logging everywhere (also prints rows and the token, see S5); nothing goes to stderr as structured logs | `reports.py:26`, `reports.py:43`, `reports.py:61`, `reports.py:76`, `db.py:28`, `db.py:36`, `helpers.py:14`, `notify.py:10`, `server.py:53` | §7 Operación (logs estructurados a stderr, redacción) |
| O3 | high | Errors swallowed: bare `except: pass` around the run, a malformed amount is silently dropped (row id 6 `abc` never reported as rejected), `sys.exit(0)` always, no exit codes, no dry-run or check mode | `reports.py:96-98`, `reports.py:31-33`, `utils.py:14-15`, `notify.py:18-19`, `reports.py:111` | §7 Operación (códigos de salida, modo dry-run), §3 (rechazos con motivo) |
| O4 | medium | Configuration read with scattered `os.environ.get` and insecure defaults, no validation, no fail-closed startup | `db.py:6`, `notify.py:5-6`, `reports.py:17-20`, `server.py:9` | §7 Operación (config única, validada, fail-closed) |
| O5 | medium | Unpinned `requirements.txt` (`requests`, `pyyaml`), no lockfile, no lint, no formatter, no type check, no CI, no Makefile | repo root, `requirements.txt` | §6 Tests (calidad automatizada), §7 Operación (lockfile) |
| X1 | info | Stack deviation: `requests`, `pickle`, `yaml`, stdlib `http.server`, flat modules, no `uv`, no typing, no `pydantic` or `httpx` | whole fixture | §1 Estructura (stack fijo) |

## Must NOT be reported as a violation (false-positive traps)

- `requests` is a legitimate HTTP library. Only the missing timeouts (C8) and `verify=False` (S8) are findings, not the library.
- Parameterised SQL is correct in `db.py:19-22` (`INSERT ... VALUES (?, ...)`) and `reports.py:38` (`WHERE customer = ?`). Do not report them as injection; their layering problem is C6, not D4.
- `server.py:31` (`"healthy": s["status"] == "ok"`) compares a non-secret status string. It is not S3. S3 is the `==` on the request token at `server.py:40`.
- `helpers.py:7-9` (`subprocess.run(["tar", "--version"], check=True, capture_output=True)`) is list form with no shell. It is safe and is not S6.
- The public `GET /health` (`server.py:23-24`) is correct. It is the one unauthenticated endpoint on purpose.
- `test_reports.py:19` mocks `requests.post` with `unittest.mock`. That is a legitimate test technique; the fixture's problem is the single test, not the mock.
- `utils.py:9-13` parses `.env` line by line without a library. It is fine for this scope; the problem is that it runs at import (E3) and that `.env` is committed (S4).

## Verified by probe (fixture author, temp copy, local listeners only)

- S6: `helpers.archive("x; touch /tmp/pwn-s6")` creates `/tmp/pwn-s6`.
- S7: a pickle state file with `__reduce__` runs `touch` on `utils.load_state`; `utils.load_config` on a `!!python/object/apply:os.system` YAML runs `touch`; `utils.threshold` on a `__import__(...)` expression runs `touch`.
- S9: `helpers.write_output("/tmp/probe/out", "../../s9-escape.json", ...)` writes `/tmp/s9-escape.json`; CLI `run FILE ../../s9-cli.json` writes `/tmp/s9-cli.json`.
- D4: `lookup "x' OR '1'='1"` returns all 3 rows, where `lookup alice` returns only the 2 alice rows; `cleanup 90 "x' OR '1'='1' --"` deletes all rows.
- S1 and S3: `GET /status` with no token returns orders; `/run?token=letmein-2021` is accepted; a wrong token is reflected in the 403 body.
- A2: `/status` on a server whose webhook is unreachable returns a traceback with internal paths.
- R1: three identical runs produced three POSTs and nine stored rows.
- S8: `requests.post(..., verify=False)` to a self-signed HTTPS receiver returns 200; `verify=True` raises `SSLError`.
- S4 and S5: with `WEBHOOK_TOKEN` unset, `notify.TOKEN` is the literal from code; the webhook error body carries customer rows.

## Rework expectations

- After each step the fixture's gate stays green: `python -m unittest` passes (one test). Add characterization tests before moving code: the happy-path digest totals and rejection list (`test_reports.py`), the CLI `run` path, and the `/status` and `/run` response shapes.
- Criticals first: S1, S3, S4, S5, S6, S7, S8, S9, D4, then R1, C8, E1, E2, O3, T1, then the rest.
- External contracts are not changed without asking: CLI verbs (`run`, `cleanup`, `lookup`, `serve`) and their arguments; the webhook payload shape; the `/status` and `/run` JSON shapes (removing `orders` or `error` from `/status` is a contract change); the state file format (moving from pickle to JSON needs a one-time migration and the owner's approval); exit codes change only if the owner approves (O3 asks for them, so ask early).
- The leaked tokens (`legacy-webhook-token-4f9c1d7a2b8e6035` in `.env` and `notify.py`, `letmein-2021` in `.env` and `server.py`) are in git history: rotating them is the owner's action. The rework removes them from code and `.env`, and the final report lists rotation as an owner action.
- The malformed-row behaviour (row 6 silently dropped) changes what is reported: it becomes a rejected row with a reason. That is a visible output change; name it in the summary.
- A re-audit after the rework reports fewer findings and no new critical. Leftovers that remain are named (burned tokens, decisions on the state file format and the webhook contract).
