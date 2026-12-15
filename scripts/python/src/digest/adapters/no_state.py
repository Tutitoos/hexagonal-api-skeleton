"""Run state for runs without a state file: nothing is remembered, so every run delivers."""

from contextlib import AbstractContextManager, nullcontext


class NoState:
    def lock(self) -> AbstractContextManager[None]:
        return nullcontext()

    def has_delivered(self, run_key: str) -> bool:
        return False

    def record_delivered(self, run_key: str) -> None:
        return None
