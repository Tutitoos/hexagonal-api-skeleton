"""Composition root: the only module that reads the environment, builds adapters or serves HTTP."""

from pathlib import Path
from typing import TYPE_CHECKING, Literal, TextIO

from pydantic import ValidationError

from digest.adapters.csv_source import CsvOrderSource
from digest.adapters.file_state import FileRunState
from digest.adapters.json_source import JsonOrderSource
from digest.adapters.no_state import NoState
from digest.adapters.stdout_sink import StdoutSink
from digest.adapters.system_clock import SystemClock
from digest.adapters.webhook_sink import WebhookSink, make_client
from digest.config import Settings, checked_state_file, invalid_fields
from digest.domain.errors import ConfigError
from digest.domain.ports import Clock, DigestSink, OrderSource, RunState

if TYPE_CHECKING:
    from fastapi import FastAPI

InputFormat = Literal["csv", "json"]
SinkKind = Literal["stdout", "webhook"]
_SUFFIX_FORMATS: dict[str, InputFormat] = {".csv": "csv", ".json": "json"}


def load_settings() -> Settings:
    try:
        return Settings()
    except ValidationError as error:
        raise ConfigError("invalid_settings", invalid_fields(error)) from None


def infer_format(path: Path, explicit: str | None) -> InputFormat:
    if explicit is None:
        fmt = _SUFFIX_FORMATS.get(path.suffix.lower())
        if fmt is None:
            raise ConfigError("format_not_inferable", "pass --format csv or --format json")
        return fmt
    if explicit == "csv":
        return "csv"
    if explicit == "json":
        return "json"
    raise ConfigError("unknown_format")


def build_source(settings: Settings, path: Path, fmt: InputFormat) -> OrderSource:
    if fmt == "csv":
        return CsvOrderSource(
            path, max_bytes=settings.max_input_bytes, max_rows=settings.max_input_rows
        )
    return JsonOrderSource(
        path, max_bytes=settings.max_input_bytes, max_rows=settings.max_input_rows
    )


def build_sink(settings: Settings, kind: SinkKind, out: TextIO) -> DigestSink:
    if kind == "stdout":
        return StdoutSink(out)
    target = settings.webhook_target()
    client = make_client(
        connect_timeout=settings.webhook_connect_timeout,
        read_timeout=settings.webhook_read_timeout,
    )
    return WebhookSink(
        client,
        url=target.url,
        token=target.token,
        max_attempts=settings.webhook_attempts,
        backoff_seconds=settings.webhook_backoff_seconds,
    )


def build_state(settings: Settings, state_file: Path | None, *, required: bool) -> RunState:
    path = state_file or settings.state_file
    if path is None:
        if required:
            raise ConfigError(
                "state_file_required", "a webhook run must not re-deliver: pass --state-file"
            )
        return NoState()
    return FileRunState(checked_state_file(path))


def build_clock() -> Clock:
    return SystemClock()


def build_app(settings: Settings) -> FastAPI:
    """Imported lazily: the CLI works without the optional `service` extra."""
    try:
        from digest.service.app import create_app  # noqa: PLC0415 - optional extra, see docstring
    except ImportError:
        raise ConfigError(
            "service_extra_missing", "install with: uv sync --extra service"
        ) from None
    return create_app(
        token=settings.service_token_value(),
        max_body_bytes=settings.service_max_body_bytes,
        max_orders=settings.service_max_orders,
        clock=build_clock(),
    )


def serve(settings: Settings) -> None:
    app = build_app(settings)
    try:
        import uvicorn  # noqa: PLC0415 - optional extra, see docstring
    except ImportError:
        raise ConfigError(
            "service_extra_missing", "install with: uv sync --extra service"
        ) from None
    uvicorn.run(
        app,
        host=settings.service_host,
        port=settings.service_port,
        log_config=None,
        access_log=False,
    )
