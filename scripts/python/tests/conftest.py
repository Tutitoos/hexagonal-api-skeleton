import os

import pytest


@pytest.fixture(autouse=True)
def clean_digest_env(monkeypatch: pytest.MonkeyPatch) -> None:
    """Every test starts with no DIGEST_* variables from the developer's shell."""
    for name in list(os.environ):
        if name.startswith("DIGEST_"):
            monkeypatch.delenv(name)
