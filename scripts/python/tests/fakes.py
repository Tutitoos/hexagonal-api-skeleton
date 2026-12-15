from datetime import UTC, datetime

NOW = datetime(2026, 1, 2, 9, 30, tzinfo=UTC)


class FixedClock:
    def __init__(self, when: datetime = NOW) -> None:
        self.when = when

    def now(self) -> datetime:
        return self.when
