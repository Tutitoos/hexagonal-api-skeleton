"""Money is an integer amount of minor units plus a currency code: never a float."""

import re
from dataclasses import dataclass

_CURRENCY = re.compile(r"[A-Z]{3}")


def is_currency_code(value: str) -> bool:
    return _CURRENCY.fullmatch(value) is not None


class CurrencyMismatchError(ValueError):
    """Two amounts in different currencies were combined."""


@dataclass(frozen=True, slots=True)
class Money:
    cents: int
    currency: str

    def __post_init__(self) -> None:
        if type(self.cents) is not int:
            raise TypeError("Money.cents must be an int of minor units, never a float or bool")
        if not is_currency_code(self.currency):
            raise ValueError("Money.currency must be three uppercase ASCII letters")

    def __add__(self, other: Money) -> Money:
        if other.currency != self.currency:
            raise CurrencyMismatchError(f"cannot add {other.currency} to {self.currency}")
        return Money(self.cents + other.cents, self.currency)
