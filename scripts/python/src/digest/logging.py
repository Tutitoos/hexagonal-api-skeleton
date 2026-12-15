"""JSON logs on stderr. Credential-like keys are redacted; exceptions are logged by type only.

The module name is safe: `import logging` inside the package is absolute and reaches the stdlib.
"""

import json
import logging
from datetime import UTC, datetime
from typing import Any, TextIO

_SENSITIVE_MARKERS = ("token", "secret", "password", "authorization", "credential")
_STANDARD_ATTRIBUTES = frozenset(vars(logging.makeLogRecord({})))
_REDACTED = "[redacted]"
LOGGER_NAME = "digest"


def is_sensitive(key: str) -> bool:
    lowered = key.lower()
    return any(marker in lowered for marker in _SENSITIVE_MARKERS)


class JsonFormatter(logging.Formatter):
    def format(self, record: logging.LogRecord) -> str:
        payload: dict[str, Any] = {
            "ts": datetime.fromtimestamp(record.created, UTC).isoformat(),
            "level": record.levelname,
            "logger": record.name,
            "msg": record.getMessage(),
        }
        for key, value in vars(record).items():
            if key not in _STANDARD_ATTRIBUTES and key not in payload:
                payload[key] = _REDACTED if is_sensitive(key) else _plain(value)
        if record.exc_info and record.exc_info[0] is not None:
            # The type name only: exception messages can carry rows, URLs or tokens.
            payload["error_type"] = record.exc_info[0].__name__
        return json.dumps(payload, sort_keys=True, default=str)


def _plain(value: object) -> object:
    return (
        value
        if isinstance(value, str | int | float | bool | type(None))
        else str(type(value).__name__)
    )


def configure(level: str, stream: TextIO) -> logging.Logger:
    """Replace the handler on every call, so the level can change once settings are read."""
    logger = logging.getLogger(LOGGER_NAME)
    logger.handlers.clear()
    handler = logging.StreamHandler(stream)
    handler.setFormatter(JsonFormatter())
    logger.addHandler(handler)
    logger.setLevel(level)
    logger.propagate = False
    return logger
