import json
from pathlib import Path

import pytest

from digest import bootstrap
from digest.cli import main

HEADER = "id,customer,amount_cents,currency,status,created_at\n"
GOOD = "ord-1,Ada,1250,EUR,paid,2026-01-02T10:00:00Z\n"
BAD = "ord-2,Bob,1.5,EUR,paid,2026-01-02T10:00:00Z\n"
WEBHOOK_TOKEN = "w" * 24
URL = "https://hooks.example.test/digest"


def write_csv(path: Path, *lines: str) -> Path:
    path.write_text(HEADER + "".join(lines), encoding="utf-8")
    return path


def documents(text: str) -> list[dict[str, object]]:
    """Every stdout line must be one JSON document."""
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def stdout_documents(capsys: pytest.CaptureFixture[str]) -> list[dict[str, object]]:
    return documents(capsys.readouterr().out)


def test_help_exits_zero() -> None:
    assert main(["--help"]) == 0


def test_no_command_is_a_usage_error_with_a_json_document(
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert main([]) == 2
    assert stdout_documents(capsys) == [{"status": "error", "code": "usage"}]


def test_a_check_of_a_clean_file_exits_zero_with_the_summary(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = write_csv(tmp_path / "orders.csv", GOOD)
    assert main(["check", "--input", str(path)]) == 0
    (document,) = stdout_documents(capsys)
    summary = document["summary"]
    assert document["status"] == "dry_run"
    assert isinstance(summary, dict)
    assert summary["accepted"] == 1


def test_a_strict_check_with_a_rejected_row_exits_three(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = write_csv(tmp_path / "orders.csv", GOOD, BAD)
    assert main(["check", "--input", str(path), "--strict"]) == 3
    (document,) = stdout_documents(capsys)
    assert document["status"] == "rejected"


def test_a_lenient_check_with_a_rejected_row_exits_zero(tmp_path: Path) -> None:
    assert main(["check", "--input", str(write_csv(tmp_path / "o.csv", GOOD, BAD))]) == 0


def test_an_input_with_an_unknown_extension_needs_an_explicit_format(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = tmp_path / "orders.txt"
    path.write_text("", encoding="utf-8")
    assert main(["check", "--input", str(path)]) == 2
    assert stdout_documents(capsys) == [{"status": "error", "code": "format_not_inferable"}]


def test_a_missing_input_file_is_a_runtime_failure_with_exit_one(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert main(["check", "--input", str(tmp_path / "absent.csv")]) == 1
    assert stdout_documents(capsys) == [{"status": "error", "code": "unreadable"}]


def test_an_input_over_the_size_limit_is_rejected_with_exit_three(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("DIGEST_MAX_INPUT_BYTES", "10")
    path = write_csv(tmp_path / "orders.csv", GOOD)
    assert main(["check", "--input", str(path)]) == 3
    assert stdout_documents(capsys) == [{"status": "error", "code": "too_large"}]


def test_a_stdout_run_prints_one_document_and_logs_only_to_stderr(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = write_csv(tmp_path / "orders.csv", GOOD)
    assert main(["run", "--input", str(path)]) == 0
    captured = capsys.readouterr()
    assert [d["status"] for d in documents(captured.out)] == ["delivered"]
    logs = documents(captured.err)
    assert logs
    assert all("msg" in entry for entry in logs)


def test_a_second_run_with_the_same_state_file_is_skipped(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = write_csv(tmp_path / "orders.csv", GOOD)
    args = ["run", "--input", str(path), "--state-file", str(tmp_path / "state.json")]
    assert main(args) == 0
    assert main(args) == 0
    assert [d["status"] for d in stdout_documents(capsys)] == ["delivered", "skipped"]


def test_a_dry_run_writes_no_state_and_prints_no_delivery(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = write_csv(tmp_path / "orders.csv", GOOD)
    state = tmp_path / "state.json"
    assert main(["run", "--input", str(path), "--state-file", str(state), "--dry-run"]) == 0
    assert [d["status"] for d in stdout_documents(capsys)] == ["dry_run"]
    assert not state.exists()


def test_a_strict_run_with_rejected_rows_delivers_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = write_csv(tmp_path / "orders.csv", GOOD, BAD)
    state = tmp_path / "state.json"
    assert main(["run", "--input", str(path), "--strict", "--state-file", str(state)]) == 3
    assert [d["status"] for d in stdout_documents(capsys)] == ["rejected"]
    assert not state.exists()


def test_a_webhook_run_refuses_to_start_without_a_state_file(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("DIGEST_WEBHOOK_URL", URL)
    monkeypatch.setenv("DIGEST_WEBHOOK_TOKEN", WEBHOOK_TOKEN)
    path = write_csv(tmp_path / "orders.csv", GOOD)
    assert main(["run", "--input", str(path), "--sink", "webhook"]) == 2
    assert stdout_documents(capsys) == [{"status": "error", "code": "state_file_required"}]


def test_a_webhook_over_plain_http_is_refused_and_no_secret_is_printed(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("DIGEST_WEBHOOK_URL", "http://hooks.example.test/digest")
    monkeypatch.setenv("DIGEST_WEBHOOK_TOKEN", WEBHOOK_TOKEN)
    path = write_csv(tmp_path / "orders.csv", GOOD)
    state = tmp_path / "state.json"
    code = main(["run", "--input", str(path), "--sink", "webhook", "--state-file", str(state)])
    assert code == 2
    output = capsys.readouterr()
    assert documents(output.out) == [{"status": "error", "code": "webhook_requires_https"}]
    assert WEBHOOK_TOKEN not in output.out + output.err


def test_a_serve_without_a_service_token_exits_two_before_listening(
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert main(["serve"]) == 2
    assert stdout_documents(capsys) == [{"status": "error", "code": "service_token_missing"}]


def test_an_unexpected_failure_reports_a_generic_code_and_leaks_no_message(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    def explode() -> object:
        raise RuntimeError(f"row ord-9 with {WEBHOOK_TOKEN}")

    monkeypatch.setattr(bootstrap, "build_clock", explode)
    path = write_csv(tmp_path / "orders.csv", GOOD)
    assert main(["check", "--input", str(path)]) == 1
    output = capsys.readouterr()
    assert documents(output.out) == [{"status": "error", "code": "internal"}]
    assert "ord-9" not in output.out + output.err
    assert WEBHOOK_TOKEN not in output.out + output.err
