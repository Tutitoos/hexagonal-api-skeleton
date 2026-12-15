from datetime import UTC, date, datetime

import pytest

from digest.domain.delivery import fingerprint, run_key
from digest.domain.money import CurrencyMismatchError, Money
from digest.domain.order import (
    Order,
    OrderStatus,
    RawOrder,
    RejectedRow,
    RejectionReason,
    parse_order,
)
from digest.domain.summary import MAX_LISTED_REJECTIONS, classify, summarize

# sha256("digest-run-v1|2026-01-02|abc"), cross-checked with shasum -a 256.
KNOWN_RUN_KEY = "72250751275ff494ce72a7b5b735b5f3a57afca634fce7525035a1b59dd25bda"

VALID: dict[str, object] = {
    "id": "ord-1",
    "customer": "Ada",
    "amount_cents": "1250",
    "currency": "EUR",
    "status": "paid",
    "created_at": "2026-01-02T10:00:00Z",
}


def row(number: int = 2, **changes: object) -> RawOrder:
    fields = {**VALID, **changes}
    return RawOrder(number, {k: v for k, v in fields.items() if v is not None})


def rejection(raw: RawOrder) -> tuple[RejectionReason, str | None]:
    result = parse_order(raw)
    assert isinstance(result, RejectedRow)
    return result.reason, result.field


class TestMoney:
    def test_adds_same_currency(self) -> None:
        assert Money(150, "EUR") + Money(250, "EUR") == Money(400, "EUR")

    def test_refuses_to_add_different_currencies(self) -> None:
        with pytest.raises(CurrencyMismatchError):
            _ = Money(1, "EUR") + Money(1, "USD")

    @pytest.mark.parametrize("cents", [1.5, True, "12"])
    def test_refuses_non_integer_amounts(self, cents: object) -> None:
        with pytest.raises(TypeError):
            _ = Money(cents, "EUR")  # type: ignore[arg-type]

    @pytest.mark.parametrize("currency", ["eur", "EURO", "E1R", ""])
    def test_refuses_bad_currency_codes(self, currency: str) -> None:
        with pytest.raises(ValueError, match="currency"):
            _ = Money(1, currency)


class TestParseOrder:
    def test_accepts_a_valid_row_and_normalises_time_to_utc(self) -> None:
        result = parse_order(row(created_at="2026-01-02T12:00:00+02:00"))
        assert isinstance(result, Order)
        assert result.created_at == datetime(2026, 1, 2, 10, 0, tzinfo=UTC)
        assert result.amount == Money(1250, "EUR")
        assert result.status is OrderStatus.PAID

    def test_accepts_integer_amount_and_surrounding_spaces(self) -> None:
        result = parse_order(row(amount_cents=7, customer="  Grace  "))
        assert isinstance(result, Order)
        assert result.amount.cents == 7
        assert result.customer == "Grace"

    @pytest.mark.parametrize("amount", ["12.50", "1e3", "-", 12.5, True, "0x10"])
    def test_refuses_amounts_that_are_not_integer_cents(self, amount: object) -> None:
        assert rejection(row(amount_cents=amount)) == (
            RejectionReason.INVALID_AMOUNT,
            "amount_cents",
        )

    def test_refuses_negative_amounts_with_their_own_reason(self) -> None:
        assert rejection(row(amount_cents="-1")) == (
            RejectionReason.NEGATIVE_AMOUNT,
            "amount_cents",
        )

    def test_refuses_a_naive_timestamp(self) -> None:
        assert rejection(row(created_at="2026-01-02T10:00:00")) == (
            RejectionReason.INVALID_TIMESTAMP,
            "created_at",
        )

    def test_refuses_an_unparseable_timestamp(self) -> None:
        assert rejection(row(created_at="yesterday")) == (
            RejectionReason.INVALID_TIMESTAMP,
            "created_at",
        )

    def test_refuses_unknown_status(self) -> None:
        assert rejection(row(status="lost")) == (RejectionReason.INVALID_STATUS, "status")

    def test_refuses_lowercase_currency(self) -> None:
        assert rejection(row(currency="eur")) == (RejectionReason.INVALID_CURRENCY, "currency")

    @pytest.mark.parametrize("bad_id", ["has space", "x" * 65, "semi;colon"])
    def test_refuses_ids_outside_the_allowed_alphabet(self, bad_id: str) -> None:
        assert rejection(row(id=bad_id)) == (RejectionReason.INVALID_ID, "id")

    def test_refuses_customers_with_control_characters(self) -> None:
        assert rejection(row(customer="Ada\nLovelace")) == (
            RejectionReason.INVALID_CUSTOMER,
            "customer",
        )

    def test_reports_a_missing_field_before_an_invalid_one(self) -> None:
        raw = RawOrder(3, {"id": "bad id", "customer": "Ada"})
        assert rejection(raw) == (RejectionReason.MISSING_FIELD, "amount_cents")

    def test_treats_blank_as_missing(self) -> None:
        assert rejection(row(customer="   ")) == (RejectionReason.MISSING_FIELD, "customer")

    def test_rejects_a_row_that_could_not_be_split(self) -> None:
        assert rejection(RawOrder(4, None)) == (RejectionReason.MALFORMED_ROW, None)

    def test_keeps_the_row_number_on_rejection(self) -> None:
        result = parse_order(row(7, currency="nope"))
        assert result == RejectedRow(7, RejectionReason.INVALID_CURRENCY, "currency")


class TestClassifyAndSummarize:
    def test_keeps_the_first_occurrence_of_a_duplicate_id(self) -> None:
        classified = classify([row(2), row(3, amount_cents="999")])
        assert [o.amount.cents for o in classified.orders] == [1250]
        assert classified.rejected == (RejectedRow(3, RejectionReason.DUPLICATE_ID, "id"),)

    def test_totals_are_per_currency_and_sorted(self) -> None:
        summary = summarize(
            classify(
                [
                    row(2, id="a", currency="USD", amount_cents="300"),
                    row(3, id="b", currency="EUR", amount_cents="100"),
                    row(4, id="c", currency="EUR", amount_cents="50"),
                ]
            )
        )
        assert [(t.currency, t.orders, t.total.cents) for t in summary.totals] == [
            ("EUR", 2, 150),
            ("USD", 1, 300),
        ]

    def test_counts_by_status_in_a_stable_order(self) -> None:
        summary = summarize(
            classify(
                [
                    row(2, id="a", status="shipped"),
                    row(3, id="b", status="paid"),
                    row(4, id="c", status="paid"),
                ]
            )
        )
        assert [(s.status, s.orders) for s in summary.by_status] == [
            (OrderStatus.PAID, 2),
            (OrderStatus.SHIPPED, 1),
        ]

    def test_lists_at_most_the_cap_of_rejections_but_counts_them_all(self) -> None:
        bad = [row(i, id=f"x{i}", currency="bad") for i in range(2, 2 + MAX_LISTED_REJECTIONS + 5)]
        summary = summarize(classify(bad))
        assert summary.rejected == MAX_LISTED_REJECTIONS + 5
        assert len(summary.rejections) == MAX_LISTED_REJECTIONS
        assert summary.rejections_truncated

    def test_an_empty_input_has_zero_totals(self) -> None:
        summary = summarize(classify([]))
        assert (summary.accepted, summary.rejected, summary.totals, summary.by_status) == (
            0,
            0,
            (),
            (),
        )


class TestRunKey:
    def test_known_answer_pins_the_canonical_form(self) -> None:
        assert run_key("abc", date(2026, 1, 2)) == KNOWN_RUN_KEY

    def test_changes_with_the_day(self) -> None:
        assert run_key("abc", date(2026, 1, 2)) != run_key("abc", date(2026, 1, 3))

    def test_changes_with_the_content(self) -> None:
        day = date(2026, 1, 2)
        assert run_key(fingerprint([row()]), day) != run_key(
            fingerprint([row(amount_cents="1251")]), day
        )

    def test_fingerprint_is_order_sensitive_and_stable(self) -> None:
        first, second = row(2, id="a"), row(3, id="b")
        assert fingerprint([first, second]) == fingerprint([first, second])
        assert fingerprint([first, second]) != fingerprint([second, first])
