"""End to end: the real `python -m digest` in a subprocess, against a local HTTP webhook."""

import json
import os
import subprocess
import sys
import threading
from collections.abc import Iterator
from contextlib import contextmanager
from dataclasses import dataclass, field
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

import pytest

EXAMPLES = Path(__file__).resolve().parent.parent / "examples"
TOKEN = "i" * 24


@dataclass
class Received:
    headers: dict[str, str]
    body: bytes


@dataclass
class Webhook:
    status: int
    received: list[Received] = field(default_factory=list)
    lock: threading.Lock = field(default_factory=threading.Lock)

    def handler(self) -> type[BaseHTTPRequestHandler]:
        webhook = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self) -> None:
                length = int(self.headers.get("Content-Length", "0"))
                body = self.rfile.read(length)
                with webhook.lock:
                    headers = {key.lower(): value for key, value in self.headers.items()}
                    webhook.received.append(Received(headers, body))
                self.send_response(webhook.status)
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, _format: str, *_args: Any) -> None:
                return

        return Handler


@contextmanager
def serving(status: int) -> Iterator[tuple[Webhook, str]]:
    webhook = Webhook(status)
    server = ThreadingHTTPServer(("127.0.0.1", 0), webhook.handler())
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield webhook, f"http://127.0.0.1:{server.server_port}/digest"
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)


def environment(url: str, **extra: str) -> dict[str, str]:
    base = {key: value for key, value in os.environ.items() if not key.startswith("DIGEST_")}
    return {
        **base,
        "DIGEST_WEBHOOK_URL": url,
        "DIGEST_WEBHOOK_TOKEN": TOKEN,
        "DIGEST_ALLOW_INSECURE": "true",
        "DIGEST_WEBHOOK_BACKOFF_SECONDS": "0",
        **extra,
    }


def digest_cli(args: list[str], env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-m", "digest", *args],
        env=env,
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )


def statuses(stdout: str) -> list[object]:
    return [json.loads(line)["status"] for line in stdout.splitlines()]


@pytest.fixture
def folder(tmp_path: Path) -> Path:
    tmp_path.chmod(0o700)
    return tmp_path


def test_a_webhook_run_delivers_once_and_the_repeat_is_skipped(folder: Path) -> None:
    state = folder / "state.json"
    args = ["run", "--input", str(EXAMPLES / "orders.csv"), "--sink", "webhook"]
    args += ["--state-file", str(state)]
    with serving(200) as (webhook, url):
        env = environment(url)
        first = digest_cli(args, env)
        second = digest_cli(args, env)

    assert (first.returncode, second.returncode) == (0, 0)
    assert statuses(first.stdout) == ["delivered"]
    assert statuses(second.stdout) == ["skipped"]
    (sent,) = webhook.received
    body = json.loads(sent.body)
    assert sent.headers["authorization"] == f"Bearer {TOKEN}"
    assert sent.headers["idempotency-key"] == body["run_key"]
    assert body["summary"]["accepted"] == 4
    assert body["summary"]["rejected"] == 1


def test_a_server_error_exits_one_records_nothing_and_is_retried_a_bounded_number_of_times(
    folder: Path,
) -> None:
    state = folder / "state.json"
    args = ["run", "--input", str(EXAMPLES / "orders.csv"), "--sink", "webhook"]
    args += ["--state-file", str(state)]
    with serving(500) as (webhook, url):
        result = digest_cli(args, environment(url, DIGEST_WEBHOOK_ATTEMPTS="2"))

    assert result.returncode == 1
    assert json.loads(result.stdout) == {"code": "unavailable", "status": "error"}
    assert len(webhook.received) == 2
    assert not state.exists()


def test_a_dry_run_sends_nothing_and_writes_nothing(folder: Path) -> None:
    state = folder / "state.json"
    args = ["run", "--input", str(EXAMPLES / "orders.csv"), "--sink", "webhook"]
    args += ["--state-file", str(state), "--dry-run"]
    with serving(200) as (webhook, url):
        result = digest_cli(args, environment(url))

    assert result.returncode == 0
    assert statuses(result.stdout) == ["dry_run"]
    assert webhook.received == []
    assert not state.exists()


def test_a_strict_run_with_a_rejected_row_sends_nothing(folder: Path) -> None:
    args = ["run", "--input", str(EXAMPLES / "orders.csv"), "--sink", "webhook", "--strict"]
    args += ["--state-file", str(folder / "state.json")]
    with serving(200) as (webhook, url):
        result = digest_cli(args, environment(url))

    assert result.returncode == 3
    assert statuses(result.stdout) == ["rejected"]
    assert webhook.received == []


def test_the_token_never_reaches_stdout_or_stderr(folder: Path) -> None:
    args = ["run", "--input", str(EXAMPLES / "orders.csv"), "--sink", "webhook"]
    args += ["--state-file", str(folder / "state.json")]
    with serving(500) as (_webhook, url):
        result = digest_cli(args, environment(url, DIGEST_WEBHOOK_ATTEMPTS="1"))

    assert TOKEN not in result.stdout + result.stderr
    assert url not in result.stdout + result.stderr


def test_a_check_prints_the_totals_per_currency_and_per_status() -> None:
    result = digest_cli(["check", "--input", str(EXAMPLES / "orders.csv")], os.environ.copy())

    assert result.returncode == 0
    document = json.loads(result.stdout)
    summary = document["summary"]
    assert summary["accepted"] == 4
    assert summary["totals"] == [
        {"currency": "EUR", "orders": 3, "total_cents": 38490},
        {"currency": "USD", "orders": 1, "total_cents": 4500},
    ]
    assert [s["status"] for s in summary["by_status"]] == ["paid", "pending", "refunded", "shipped"]
    assert summary["rejections"] == [
        {"field": "amount_cents", "reason": "invalid_amount", "row": 6}
    ]
