"""Ports: what the core needs from outside. Adapters implement them; the core never imports them."""

from collections.abc import Iterator
from contextlib import AbstractContextManager
from datetime import datetime
from typing import Protocol

from digest.domain.delivery import Digest
from digest.domain.order import RawOrder


class OrderSource(Protocol):
    def read(self) -> Iterator[RawOrder]: ...


class DigestSink(Protocol):
    def deliver(self, digest: Digest) -> None: ...


class RunState(Protocol):
    def lock(self) -> AbstractContextManager[None]:
        """Hold an exclusive lock for one run; raises AlreadyRunningError if it is taken."""
        ...

    def has_delivered(self, run_key: str) -> bool: ...

    def record_delivered(self, run_key: str) -> None: ...


class Clock(Protocol):
    def now(self) -> datetime:
        """A timezone-aware instant. The only source of time for the core."""
        ...
