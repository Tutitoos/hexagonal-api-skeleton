from collections.abc import Iterator
from contextlib import contextmanager
from datetime import UTC, datetime

import pytest

from digest.app.use_cases import RunStatus, preview_digest, run_digest, summarize_orders
from digest.domain.delivery import Digest
from digest.domain.errors import AlreadyRunningError, SinkError
from digest.domain.order import RawOrder
from fakes import FixedClock

GOOD: dict[str, object] = {
    "id": "ord-1",
    "customer": "Ada",
    "amount_cents": "1250",
    "currency": "EUR",
    "status": "paid",
    "created_at": "2026-01-02T10:00:00Z",
}
BAD: dict[str, object] = {
    "id": "ord-2",
    "customer": "Bob",
    "amount_cents": "1.5",
    "currency": "EUR",
}
ROWS = [RawOrder(2, GOOD), RawOrder(3, BAD)]


class ListSource:
    def __init__(self, rows: list[RawOrder]) -> None:
        self.rows = rows
        self.reads = 0

    def read(self) -> Iterator[RawOrder]:
        self.reads += 1
        yield from self.rows


class RecordingSink:
    def __init__(self, *, fail: bool = False) -> None:
        self.fail = fail
        self.delivered: list[Digest] = []

    def deliver(self, digest: Digest) -> None:
        if self.fail:
            raise SinkError("unavailable")
        self.delivered.append(digest)


class MemoryState:
    def __init__(self) -> None:
        self.keys: set[str] = set()
        self.locks = 0
        self.held = False

    @contextmanager
    def lock(self) -> Iterator[None]:
        if self.held:
            raise AlreadyRunningError("state is locked")
        self.held = True
        self.locks += 1
        try:
            yield
        finally:
            self.held = False

    def has_delivered(self, run_key: str) -> bool:
        return run_key in self.keys

    def record_delivered(self, run_key: str) -> None:
        self.keys.add(run_key)


def test_summarize_reads_input_once_and_stamps_the_run_date() -> None:
    source = ListSource(ROWS)
    digest = summarize_orders(source, FixedClock())
    assert source.reads == 1
    assert digest.run_date.isoformat() == "2026-01-02"
    assert (digest.summary.accepted, digest.summary.rejected) == (1, 1)


def test_the_same_input_is_delivered_once() -> None:
    sink, state = RecordingSink(), MemoryState()
    first = run_digest(ListSource(ROWS), sink, state, FixedClock())
    second = run_digest(ListSource(ROWS), sink, state, FixedClock())
    assert first.status is RunStatus.DELIVERED
    assert second.status is RunStatus.SKIPPED
    assert len(sink.delivered) == 1


def test_changed_input_is_delivered_again() -> None:
    sink, state = RecordingSink(), MemoryState()
    _ = run_digest(ListSource(ROWS), sink, state, FixedClock())
    changed = [RawOrder(2, GOOD), RawOrder(3, {**BAD, "customer": "Bobby"})]
    result = run_digest(ListSource(changed), sink, state, FixedClock())
    assert result.status is RunStatus.DELIVERED
    assert len(sink.delivered) == 2


def test_the_same_input_on_another_day_is_delivered_again() -> None:
    sink, state = RecordingSink(), MemoryState()
    _ = run_digest(ListSource(ROWS), sink, state, FixedClock())
    next_day = FixedClock(datetime(2026, 1, 3, 9, 0, tzinfo=UTC))
    assert run_digest(ListSource(ROWS), sink, state, next_day).status is RunStatus.DELIVERED


def test_a_failed_delivery_records_nothing_so_the_next_run_retries() -> None:
    state = MemoryState()
    with pytest.raises(SinkError):
        _ = run_digest(ListSource(ROWS), RecordingSink(fail=True), state, FixedClock())
    assert state.keys == set()
    retry = run_digest(ListSource(ROWS), RecordingSink(), state, FixedClock())
    assert retry.status is RunStatus.DELIVERED


def test_a_preview_builds_the_digest_without_a_sink_or_state() -> None:
    result = preview_digest(ListSource(ROWS), FixedClock())
    assert result.status is RunStatus.DRY_RUN
    assert result.digest.summary.accepted == 1


def test_a_strict_preview_with_rejected_rows_is_rejected() -> None:
    assert preview_digest(ListSource(ROWS), FixedClock(), strict=True).status is RunStatus.REJECTED


def test_strict_mode_refuses_an_input_with_rejected_rows_before_delivery() -> None:
    sink, state = RecordingSink(), MemoryState()
    result = run_digest(ListSource(ROWS), sink, state, FixedClock(), strict=True)
    assert result.status is RunStatus.REJECTED
    assert (sink.delivered, state.keys, state.locks) == ([], set(), 0)


def test_partial_invalid_rows_are_delivered_with_their_rejections() -> None:
    sink, state = RecordingSink(), MemoryState()
    result = run_digest(ListSource(ROWS), sink, state, FixedClock())
    assert result.status is RunStatus.DELIVERED
    assert sink.delivered[0].summary.accepted == 1
    assert [r.row for r in sink.delivered[0].summary.rejections] == [3]


def test_a_held_lock_refuses_the_run_without_delivering() -> None:
    sink, state = RecordingSink(), MemoryState()
    with state.lock(), pytest.raises(AlreadyRunningError):
        _ = run_digest(ListSource(ROWS), sink, state, FixedClock())
    assert sink.delivered == []
