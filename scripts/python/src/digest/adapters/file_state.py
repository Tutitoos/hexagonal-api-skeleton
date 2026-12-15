"""Run state in one JSON file: atomic replace, fsync, and a lock held for the whole run."""

import fcntl
import json
import os
import tempfile
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from digest.domain.errors import AlreadyRunningError, StateError

STATE_VERSION = 1
DEFAULT_KEEP = 1000


class FileRunState:
    """Remembers delivered run keys. Keeps the newest `keep` keys so the file stays small."""

    # shortcut: flock is reliable only on local filesystems, and only the newest 1000 keys are kept
    # (an older run key would deliver again), upgrade to a database lock and table when runs share a
    # network volume or run more often than that window covers.

    def __init__(self, path: Path, *, keep: int = DEFAULT_KEEP) -> None:
        self._path = path
        self._lock_path = path.with_name(path.name + ".lock")
        self._keep = keep

    @contextmanager
    def lock(self) -> Iterator[None]:
        fd = os.open(self._lock_path, os.O_RDWR | os.O_CREAT, 0o600)
        with os.fdopen(fd, "a") as handle:
            try:
                fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise AlreadyRunningError("state is locked") from None
            try:
                yield
            finally:
                fcntl.flock(handle.fileno(), fcntl.LOCK_UN)

    def has_delivered(self, run_key: str) -> bool:
        return run_key in self._load()

    def record_delivered(self, run_key: str) -> None:
        keys = [known for known in self._load() if known != run_key]
        keys.append(run_key)
        self._write_atomic({"version": STATE_VERSION, "delivered": keys[-self._keep :]})

    def _load(self) -> list[str]:
        try:
            text = self._path.read_text(encoding="utf-8")
        except FileNotFoundError:
            return []
        except OSError:
            raise StateError("unreadable") from None
        try:
            payload: object = json.loads(text)
        except ValueError:
            raise StateError("corrupt") from None
        return _validated(payload)

    def _write_atomic(self, payload: dict[str, object]) -> None:
        parent = self._path.parent
        try:
            fd, tmp_name = tempfile.mkstemp(
                dir=parent, prefix=f".{self._path.name}.", suffix=".tmp"
            )
        except OSError:
            raise StateError("unwritable") from None
        tmp = Path(tmp_name)
        try:
            with os.fdopen(fd, "w", encoding="utf-8") as handle:
                json.dump(payload, handle, sort_keys=True)
                handle.flush()
                os.fsync(handle.fileno())
            tmp.replace(self._path)
        except OSError:
            tmp.unlink(missing_ok=True)
            raise StateError("unwritable") from None
        except BaseException:
            tmp.unlink(missing_ok=True)
            raise
        _fsync_directory(parent)


def _validated(payload: object) -> list[str]:
    if not isinstance(payload, dict) or payload.get("version") != STATE_VERSION:
        raise StateError("corrupt")
    delivered = payload.get("delivered")
    if not isinstance(delivered, list) or not all(isinstance(key, str) for key in delivered):
        raise StateError("corrupt")
    return list(delivered)


def _fsync_directory(directory: Path) -> None:
    fd = os.open(directory, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)
