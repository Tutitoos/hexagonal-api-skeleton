"""Classify raw rows and compute the digest totals. Deterministic: same rows, same output."""

from collections.abc import Iterable
from dataclasses import dataclass

from digest.domain.money import Money
from digest.domain.order import (
    Order,
    OrderStatus,
    RawOrder,
    RejectedRow,
    RejectionReason,
    parse_order,
)

# Rejected rows listed in the digest; every rejection is still counted.
MAX_LISTED_REJECTIONS = 100


@dataclass(frozen=True, slots=True)
class Classified:
    orders: tuple[Order, ...]
    rejected: tuple[RejectedRow, ...]


@dataclass(frozen=True, slots=True)
class CurrencyTotal:
    currency: str
    orders: int
    total: Money


@dataclass(frozen=True, slots=True)
class StatusCount:
    status: OrderStatus
    orders: int


@dataclass(frozen=True, slots=True)
class Summary:
    accepted: int
    rejected: int
    totals: tuple[CurrencyTotal, ...]
    by_status: tuple[StatusCount, ...]
    rejections: tuple[RejectedRow, ...]

    @property
    def rejections_truncated(self) -> bool:
        return self.rejected > len(self.rejections)


def classify(raws: Iterable[RawOrder]) -> Classified:
    """Keep the first occurrence of each order id; later repeats are rejected as duplicates."""
    orders: list[Order] = []
    rejected: list[RejectedRow] = []
    seen: set[str] = set()
    for raw in raws:
        parsed = parse_order(raw)
        if isinstance(parsed, RejectedRow):
            rejected.append(parsed)
        elif parsed.id in seen:
            rejected.append(RejectedRow(raw.row, RejectionReason.DUPLICATE_ID, "id"))
        else:
            seen.add(parsed.id)
            orders.append(parsed)
    return Classified(tuple(orders), tuple(rejected))


def summarize(classified: Classified) -> Summary:
    totals: dict[str, CurrencyTotal] = {}
    by_status: dict[OrderStatus, int] = {}
    for order in classified.orders:
        current = totals.get(order.amount.currency)
        count = current.orders if current else 0
        amount = current.total if current else Money(0, order.amount.currency)
        totals[order.amount.currency] = CurrencyTotal(
            order.amount.currency, count + 1, amount + order.amount
        )
        by_status[order.status] = by_status.get(order.status, 0) + 1
    return Summary(
        accepted=len(classified.orders),
        rejected=len(classified.rejected),
        totals=tuple(totals[currency] for currency in sorted(totals)),
        by_status=tuple(
            StatusCount(status, by_status[status]) for status in sorted(by_status, key=str)
        ),
        rejections=classified.rejected[:MAX_LISTED_REJECTIONS],
    )


def summary_payload(summary: Summary) -> dict[str, object]:
    """The JSON shape shared by stdout, the webhook and the service. Values never appear in it."""
    return {
        "accepted": summary.accepted,
        "rejected": summary.rejected,
        "totals": [
            {"currency": t.currency, "orders": t.orders, "total_cents": t.total.cents}
            for t in summary.totals
        ],
        "by_status": [{"status": s.status.value, "orders": s.orders} for s in summary.by_status],
        "rejections": [
            {"row": r.row, "reason": r.reason.value, "field": r.field} for r in summary.rejections
        ],
        "rejections_truncated": summary.rejections_truncated,
    }
