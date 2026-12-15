"""Orders, and the one place that turns an input row into an order or a rejection."""

import re
from collections.abc import Mapping
from contextlib import suppress
from dataclasses import dataclass
from datetime import UTC, datetime
from enum import StrEnum

from digest.domain.money import Money, is_currency_code

REQUIRED_FIELDS = ("id", "customer", "amount_cents", "currency", "status", "created_at")
MAX_CUSTOMER_LENGTH = 200
MAX_AMOUNT_CENTS = 10**12

_ID = re.compile(r"[A-Za-z0-9_.:-]{1,64}")
_AMOUNT = re.compile(r"-?[0-9]{1,18}")


class OrderStatus(StrEnum):
    PENDING = "pending"
    PAID = "paid"
    SHIPPED = "shipped"
    CANCELLED = "cancelled"
    REFUNDED = "refunded"


class RejectionReason(StrEnum):
    MALFORMED_ROW = "malformed_row"
    MISSING_FIELD = "missing_field"
    INVALID_ID = "invalid_id"
    INVALID_CUSTOMER = "invalid_customer"
    INVALID_AMOUNT = "invalid_amount"
    NEGATIVE_AMOUNT = "negative_amount"
    INVALID_CURRENCY = "invalid_currency"
    INVALID_STATUS = "invalid_status"
    INVALID_TIMESTAMP = "invalid_timestamp"
    DUPLICATE_ID = "duplicate_id"


@dataclass(frozen=True, slots=True)
class RawOrder:
    """One input row before validation.

    `row` is 1-based: the CSV line where the record ends (the header is line 1) or the position
    in the JSON array. `fields` is None when the row could not even be split into fields.
    """

    row: int
    fields: Mapping[str, object] | None


@dataclass(frozen=True, slots=True)
class RejectedRow:
    """A row that was not accepted. It names the reason and the field, never the value."""

    row: int
    reason: RejectionReason
    field: str | None = None


@dataclass(frozen=True, slots=True)
class Order:
    id: str
    customer: str
    amount: Money
    status: OrderStatus
    created_at: datetime  # timezone-aware, UTC

    def __post_init__(self) -> None:
        if self.created_at.utcoffset() is None:
            raise ValueError("Order.created_at must be timezone-aware")


class _FieldRejectedError(Exception):
    def __init__(self, reason: RejectionReason, field: str) -> None:
        super().__init__(reason)
        self.reason = reason
        self.field = field


def parse_order(raw: RawOrder) -> Order | RejectedRow:
    """Validate one row. Missing fields win over invalid ones; then the first invalid field wins."""
    if raw.fields is None:
        return RejectedRow(raw.row, RejectionReason.MALFORMED_ROW)
    try:
        return _build(raw.fields)
    except _FieldRejectedError as invalid:
        return RejectedRow(raw.row, invalid.reason, invalid.field)


def _build(fields: Mapping[str, object]) -> Order:
    values = {name: _present(fields, name) for name in REQUIRED_FIELDS}
    return Order(
        id=_identifier(values["id"]),
        customer=_customer(values["customer"]),
        amount=Money(_cents(values["amount_cents"]), _currency(values["currency"])),
        status=_status(values["status"]),
        created_at=_timestamp(values["created_at"]),
    )


def _present(fields: Mapping[str, object], name: str) -> object:
    value = fields.get(name)
    if value is None or (isinstance(value, str) and not value.strip()):
        raise _FieldRejectedError(RejectionReason.MISSING_FIELD, name)
    return value


def _identifier(value: object) -> str:
    text = value.strip() if isinstance(value, str) else ""
    if not _ID.fullmatch(text):
        raise _FieldRejectedError(RejectionReason.INVALID_ID, "id")
    return text


def _customer(value: object) -> str:
    text = value.strip() if isinstance(value, str) else ""
    if not 0 < len(text) <= MAX_CUSTOMER_LENGTH or not text.isprintable():
        raise _FieldRejectedError(RejectionReason.INVALID_CUSTOMER, "customer")
    return text


def _cents(value: object) -> int:
    """Integers only: a JSON int, or ASCII digits in a string. Floats and "12.50" are refused."""
    if type(value) is int:
        cents = value
    elif isinstance(value, str) and _AMOUNT.fullmatch(text := value.strip()):
        cents = int(text)
    else:
        raise _FieldRejectedError(RejectionReason.INVALID_AMOUNT, "amount_cents")
    if cents < 0:
        raise _FieldRejectedError(RejectionReason.NEGATIVE_AMOUNT, "amount_cents")
    if cents > MAX_AMOUNT_CENTS:
        raise _FieldRejectedError(RejectionReason.INVALID_AMOUNT, "amount_cents")
    return cents


def _currency(value: object) -> str:
    text = value.strip() if isinstance(value, str) else ""
    if not is_currency_code(text):
        raise _FieldRejectedError(RejectionReason.INVALID_CURRENCY, "currency")
    return text


def _status(value: object) -> OrderStatus:
    text = value.strip() if isinstance(value, str) else ""
    try:
        return OrderStatus(text)
    except ValueError:
        raise _FieldRejectedError(RejectionReason.INVALID_STATUS, "status") from None


def _timestamp(value: object) -> datetime:
    """ISO 8601 with an explicit offset (`Z` counts); naive timestamps are refused."""
    with suppress(ValueError, OverflowError):
        parsed = datetime.fromisoformat(value.strip()) if isinstance(value, str) else None
        if parsed is not None and parsed.utcoffset() is not None:
            return parsed.astimezone(UTC)
    raise _FieldRejectedError(RejectionReason.INVALID_TIMESTAMP, "created_at")
