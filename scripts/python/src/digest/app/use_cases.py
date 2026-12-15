"""The use cases: build a digest from an input, preview it, or run it once against a sink."""

from dataclasses import dataclass
from datetime import UTC
from enum import StrEnum

from digest.domain.delivery import Digest, fingerprint, run_key
from digest.domain.ports import Clock, DigestSink, OrderSource, RunState
from digest.domain.summary import classify, summarize


class RunStatus(StrEnum):
    DELIVERED = "delivered"
    SKIPPED = "skipped"
    DRY_RUN = "dry_run"
    REJECTED = "rejected"


@dataclass(frozen=True, slots=True)
class RunResult:
    status: RunStatus
    digest: Digest


def summarize_orders(source: OrderSource, clock: Clock) -> Digest:
    """Read the whole input once, then fingerprint and classify the same rows."""
    raws = tuple(source.read())
    run_date = clock.now().astimezone(UTC).date()
    key = run_key(fingerprint(raws), run_date)
    summary = summarize(classify(raws))
    return Digest(run_key=key, run_date=run_date, summary=summary)


def preview_digest(source: OrderSource, clock: Clock, *, strict: bool = False) -> RunResult:
    """Dry run: builds the digest and touches neither the sink nor the state."""
    digest = summarize_orders(source, clock)
    if strict and digest.summary.rejected:
        return RunResult(RunStatus.REJECTED, digest)
    return RunResult(RunStatus.DRY_RUN, digest)


def run_digest(
    source: OrderSource,
    sink: DigestSink,
    state: RunState,
    clock: Clock,
    *,
    strict: bool = False,
) -> RunResult:
    """Deliver the digest unless its run key is already recorded.

    The state is recorded only after the sink accepted the digest, so a failed delivery is retried
    by the next run. A strict run with rejected rows stops before the lock and the sink.
    """
    digest = summarize_orders(source, clock)
    if strict and digest.summary.rejected:
        return RunResult(RunStatus.REJECTED, digest)
    with state.lock():
        if state.has_delivered(digest.run_key):
            return RunResult(RunStatus.SKIPPED, digest)
        sink.deliver(digest)
        state.record_delivered(digest.run_key)
    return RunResult(RunStatus.DELIVERED, digest)
