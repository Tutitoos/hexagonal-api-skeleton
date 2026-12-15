"""CSV input: streamed, capped in bytes and rows; malformed rows are reported, not raised."""

import csv
from collections.abc import Iterator
from pathlib import Path

from digest.domain.errors import InputRejectedError, SourceError
from digest.domain.order import REQUIRED_FIELDS, RawOrder


def _named(record: dict[str | None, object]) -> dict[str, object]:
    return {key: value for key, value in record.items() if key is not None}


class CsvOrderSource:
    # shortcut: the byte cap is checked with stat() before reading, so a file that grows during the
    # run is not capped; upgrade to a counting reader if inputs come from a writer that appends.
    def __init__(self, path: Path, *, max_bytes: int, max_rows: int) -> None:
        self._path = path
        self._max_bytes = max_bytes
        self._max_rows = max_rows

    def read(self) -> Iterator[RawOrder]:
        try:
            size = self._path.stat().st_size
        except OSError:
            raise SourceError("unreadable") from None
        if size > self._max_bytes:
            raise InputRejectedError("too_large")
        try:
            handle = self._path.open(encoding="utf-8-sig", newline="")
        except OSError:
            raise SourceError("unreadable") from None
        with handle:
            reader = csv.DictReader(handle)
            try:
                header = reader.fieldnames or []
            except UnicodeDecodeError:
                raise InputRejectedError("not_utf8") from None
            if not set(REQUIRED_FIELDS) <= set(header):
                raise InputRejectedError("missing_columns")
            rows = 0
            while True:
                try:
                    record: dict[str | None, object] | None = next(reader)
                except StopIteration:
                    return
                except csv.Error:
                    # The reader moves past a broken record: it becomes one malformed row.
                    record = None
                except UnicodeDecodeError:
                    raise InputRejectedError("not_utf8") from None
                rows += 1
                if rows > self._max_rows:
                    raise InputRejectedError("too_many_rows")
                # Extra cells land under the None key: the row has more cells than the header.
                fields = None if record is None or None in record else _named(record)
                yield RawOrder(reader.line_num, fields)
