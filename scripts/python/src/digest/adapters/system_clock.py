"""The real clock. The core receives it as a `Clock` and never calls `datetime.now` itself."""

from datetime import UTC, datetime


class SystemClock:
    def now(self) -> datetime:
        return datetime.now(UTC)
