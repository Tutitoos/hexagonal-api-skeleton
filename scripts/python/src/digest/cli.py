"""Command line: `digest run|check|serve`. The only module that prints.

Exit codes: 0 ok, 1 runtime failure, 2 usage or configuration, 3 input rejected.
stdout carries one JSON document per invocation; logs go to stderr.
"""

import argparse
import json
import sys
from collections.abc import Sequence
from pathlib import Path
from typing import NoReturn

from digest import bootstrap
from digest.app.use_cases import RunResult, RunStatus, preview_digest, run_digest
from digest.config import Settings
from digest.domain.delivery import envelope
from digest.domain.errors import ConfigError, DigestError, InputRejectedError
from digest.logging import configure

EXIT_OK = 0
EXIT_RUNTIME = 1
EXIT_USAGE = 2
EXIT_REJECTED = 3

_EXIT_FOR_ERROR: dict[type[DigestError], int] = {
    ConfigError: EXIT_USAGE,
    InputRejectedError: EXIT_REJECTED,
}


class _UsageError(Exception):
    pass


class _Parser(argparse.ArgumentParser):
    def error(self, message: str) -> NoReturn:
        raise _UsageError(message)


def build_parser() -> argparse.ArgumentParser:
    parser = _Parser(prog="digest", description="Validate orders, summarise them, deliver once.")
    commands = parser.add_subparsers(dest="command", required=True, parser_class=_Parser)

    run = commands.add_parser("run", help="build the digest and deliver it once")
    _add_input_arguments(run)
    run.add_argument("--sink", choices=["stdout", "webhook"], default="stdout")
    run.add_argument("--dry-run", action="store_true", help="build the digest; no sink, no state")
    run.add_argument("--state-file", type=Path, help="remember delivered runs in this file")

    check = commands.add_parser("check", help="validate and summarise only (a dry run)")
    _add_input_arguments(check)

    commands.add_parser("serve", help="run the HTTP service (needs the 'service' extra)")
    return parser


def _add_input_arguments(command: argparse.ArgumentParser) -> None:
    command.add_argument("--input", type=Path, required=True, help="CSV or JSON file of orders")
    command.add_argument("--format", choices=["csv", "json"], help="inferred from the extension")
    command.add_argument("--strict", action="store_true", help="exit 3 if any row is rejected")


def main(argv: Sequence[str] | None = None) -> int:
    try:
        args = build_parser().parse_args(argv)
    except _UsageError as error:
        return _fail(EXIT_USAGE, ConfigError("usage", str(error)))
    except SystemExit as exit_request:  # --help exits through argparse; keep its code
        return exit_request.code if isinstance(exit_request.code, int) else EXIT_OK

    configure("INFO", sys.stderr)
    try:
        settings = bootstrap.load_settings()
        configure(settings.log_level, sys.stderr)
        return _dispatch(args, settings)
    except DigestError as error:
        return _fail(_EXIT_FOR_ERROR.get(type(error), EXIT_RUNTIME), error)
    except Exception as error:  # noqa: BLE001 - the one top-level boundary: report the type only
        return _unexpected(error)


def _dispatch(args: argparse.Namespace, settings: Settings) -> int:
    if args.command == "serve":
        bootstrap.serve(settings)
        return EXIT_OK
    clock = bootstrap.build_clock()
    fmt = bootstrap.infer_format(args.input, args.format)
    source = bootstrap.build_source(settings, args.input, fmt)
    if args.command == "check" or args.dry_run:
        return _report(preview_digest(source, clock, strict=args.strict))

    sink = bootstrap.build_sink(settings, args.sink, sys.stdout)
    state = bootstrap.build_state(settings, args.state_file, required=args.sink == "webhook")
    result = run_digest(source, sink, state, clock, strict=args.strict)
    # The stdout sink has already printed a delivered digest; everything else is printed here.
    if not (result.status is RunStatus.DELIVERED and args.sink == "stdout"):
        _print(envelope(result.status, result.digest))
    _log_outcome(result)
    return EXIT_REJECTED if result.status is RunStatus.REJECTED else EXIT_OK


def _report(result: RunResult) -> int:
    _print(envelope(result.status, result.digest))
    return EXIT_REJECTED if result.status is RunStatus.REJECTED else EXIT_OK


def _fail(code: int, error: DigestError) -> int:
    logger = configure("INFO", sys.stderr)
    logger.error("digest failed", extra={"code": error.code})
    _print({"status": "error", "code": error.code})
    return code


def _unexpected(error: Exception) -> int:
    logger = configure("INFO", sys.stderr)
    logger.error("digest failed unexpectedly", extra={"error_type": type(error).__name__})
    _print({"status": "error", "code": "internal"})
    return EXIT_RUNTIME


def _log_outcome(result: RunResult) -> None:
    logger = configure("INFO", sys.stderr)
    logger.info(
        "digest run finished",
        extra={
            "status": result.status.value,
            "accepted": result.digest.summary.accepted,
            "rejected": result.digest.summary.rejected,
        },
    )


def _print(document: dict[str, object]) -> None:
    print(json.dumps(document, sort_keys=True))
