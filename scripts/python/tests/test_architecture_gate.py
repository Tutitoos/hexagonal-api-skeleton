from pathlib import Path

import pytest

from check_architecture import RULES, SRC, check_tree

BASELINE: dict[str, str] = {
    "digest/__init__.py": '"""Package."""\n',
    "digest/domain/__init__.py": "",
    "digest/domain/money.py": (
        "import re\nfrom dataclasses import dataclass\n\n\n@dataclass(frozen=True)\n"
        "class Money:\n    cents: int\n\nPATTERN = re.compile('x')\n"
    ),
    "digest/app/__init__.py": "",
    "digest/app/use_cases.py": "from digest.domain.money import Money\n\nTOTAL = None\n",
    "digest/adapters/__init__.py": "",
    "digest/adapters/sink.py": "import httpx\n\nCLIENT = httpx.Client()\n",
    "digest/config.py": (
        "from pydantic_settings import BaseSettings\n\n\n"
        "class Settings(BaseSettings):\n    x: int = 1\n"
    ),
    "digest/logging.py": 'import logging\n\nLOGGER = logging.getLogger("digest")\n',
    "digest/service/__init__.py": "",
    "digest/service/app.py": "from fastapi import FastAPI\n\napp = FastAPI()\n",
    "digest/bootstrap.py": (
        "import os\n\nfrom digest.adapters.sink import CLIENT\n"
        "from digest.config import Settings\n\n"
        'NAME = os.environ.get("X", "")\nSETTINGS = Settings()\n'
    ),
    "digest/cli.py": (
        "import sys\n\nfrom digest.app.use_cases import TOTAL\n\nprint(TOTAL, sys.argv)\n"
    ),
    "digest/__main__.py": "from digest.cli import main\n\nraise SystemExit(main())\n",
}


def rules_with(extra: dict[str, str], tmp_path: Path) -> set[str]:
    files = {**BASELINE, **extra}
    for relative, text in files.items():
        target = tmp_path / "digest_src" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        _ = target.write_text(text, encoding="utf-8")
    return {violation.rule for violation in check_tree(tmp_path / "digest_src")}


def test_the_baseline_tree_is_clean(tmp_path: Path) -> None:
    assert rules_with({}, tmp_path) == set()


def test_the_real_source_is_clean() -> None:
    assert check_tree(SRC) == []


PLANTED: list[tuple[str, dict[str, str], set[str]]] = [
    (
        "domain imports an adapter",
        {"digest/domain/leak.py": "from digest.adapters.sink import CLIENT\n"},
        {"layer-import"},
    ),
    (
        "a use case imports the CLI",
        {"digest/app/leak.py": "from digest import cli\n"},
        {"layer-import"},
    ),
    (
        "the CLI imports an adapter (the stdout sink regression)",
        {"digest/cli.py": "from digest.adapters.sink import CLIENT\n\nprint(CLIENT)\n"},
        {"layer-import"},
    ),
    (
        "domain imports the operating system",
        {"digest/domain/io.py": "import os\n\nHOME = os.sep\n"},
        {"stdlib-allowlist"},
    ),
    (
        "domain imports httpx",
        {"digest/domain/http.py": "import httpx\n\nX = httpx\n"},
        {"third-party-home"},
    ),
    (
        "an unknown third-party package",
        {"digest/adapters/extra.py": "import rich\n\nX = rich\n"},
        {"third-party-home"},
    ),
    (
        "a vague folder name",
        {"digest/adapters/utils/tools.py": "VALUE = 1\n"},
        {"forbidden-name"},
    ),
    (
        "a relative import",
        {"digest/adapters/rel.py": "from . import sink\n\nX = sink\n"},
        {"relative-import"},
    ),
    (
        "wall-clock time inside the core",
        {"digest/app/clock.py": "from datetime import datetime\n\nNOW = datetime.now()\n"},
        {"nondeterministic-call"},
    ),
    (
        "random inside the core is both nondeterministic and I/O-adjacent",
        {"digest/domain/rand.py": "import random\n\nX = random.random()\n"},
        {"stdlib-allowlist", "nondeterministic-call"},
    ),
    (
        "subprocess is forbidden everywhere",
        {"digest/adapters/shell.py": "import subprocess\n\nsubprocess.run(['true'], check=True)\n"},
        {"forbidden-import"},
    ),
    (
        "os.system is a dangerous call",
        {"digest/adapters/evil.py": "import os\n\nos.system('ls')\n"},
        {"dangerous-call"},
    ),
    (
        "eval is a dangerous call",
        {"digest/cli.py": "print(eval('1'))\n"},
        {"dangerous-call"},
    ),
    (
        "print outside the CLI",
        {"digest/service/noisy.py": "print('x')\n"},
        {"print-outside-cli"},
    ),
    (
        "certificate verification switched off",
        {"digest/adapters/tls.py": "import httpx\n\nCLIENT = httpx.Client(verify=False)\n"},
        {"tls-verify-disabled"},
    ),
    (
        "a bare except",
        {
            "digest/adapters/swallow.py": (
                "def run() -> None:\n    try:\n        pass\n    except:\n        pass\n"
            )
        },
        {"bare-except"},
    ),
    (
        "a mutable default argument",
        {"digest/service/defaults.py": "def run(items=[]):\n    return items\n"},
        {"mutable-default"},
    ),
    (
        "mutable module state in the core",
        {"digest/app/state.py": "CACHE: dict[str, int] = {}\n"},
        {"module-state"},
    ),
    (
        "environment read outside the composition root",
        {"digest/adapters/env.py": "import os\n\nTOKEN = os.environ.get('X')\n"},
        {"env-outside-bootstrap"},
    ),
    (
        "settings built outside the composition root",
        {"digest/cli.py": ("from digest.config import Settings\n\nSETTINGS = Settings()\n")},
        {"config-outside-bootstrap"},
    ),
    (
        "a module in no known layer",
        {"digest/unknown/x.py": "X = 1\n"},
        {"layout"},
    ),
]


@pytest.mark.parametrize(
    ("name", "extra", "expected"),
    PLANTED,
    ids=[case[0] for case in PLANTED],
)
def test_each_planted_violation_trips_only_its_rule(
    name: str, extra: dict[str, str], expected: set[str], tmp_path: Path
) -> None:
    del name  # the case name is the test id
    assert rules_with(extra, tmp_path) == expected


def test_every_rule_has_a_planted_case() -> None:
    covered: set[str] = set()
    for _name, _extra, expected in PLANTED:
        covered |= expected
    assert covered == RULES
