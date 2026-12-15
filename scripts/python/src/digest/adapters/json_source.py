"""JSON input: one top-level array of order objects, read with a hard byte cap."""

import json
from collections.abc import Iterator
from pathlib import Path

from digest.domain.errors import InputRejectedError, SourceError
from digest.domain.order import RawOrder


class JsonOrderSource:
    def __init__(self, path: Path, *, max_bytes: int, max_rows: int) -> None:
        self._path = path
        self._max_bytes = max_bytes
        self._max_rows = max_rows

    def read(self) -> Iterator[RawOrder]:
        try:
            with self._path.open("rb") as handle:
                data = handle.read(self._max_bytes + 1)
        except OSError:
            raise SourceError("unreadable") from None
        if len(data) > self._max_bytes:
            raise InputRejectedError("too_large")
        try:
            payload: object = json.loads(data)
        except ValueError:
            raise InputRejectedError("invalid_json") from None
        if not isinstance(payload, list):
            raise InputRejectedError("not_an_array")
        if len(payload) > self._max_rows:
            raise InputRejectedError("too_many_rows")
        for position, item in enumerate(payload, start=1):
            yield RawOrder(position, item if isinstance(item, dict) else None)
