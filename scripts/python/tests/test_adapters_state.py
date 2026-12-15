import json
import stat
from pathlib import Path

import pytest

from digest.adapters.file_state import FileRunState
from digest.domain.errors import AlreadyRunningError, StateError

KEY_A = "a" * 64
KEY_B = "b" * 64
KEY_C = "c" * 64


def test_a_missing_state_file_remembers_nothing(tmp_path: Path) -> None:
    assert not FileRunState(tmp_path / "state.json").has_delivered(KEY_A)


def test_a_recorded_key_survives_a_new_process_view_of_the_file(tmp_path: Path) -> None:
    path = tmp_path / "state.json"
    FileRunState(path).record_delivered(KEY_A)
    assert FileRunState(path).has_delivered(KEY_A)
    assert not FileRunState(path).has_delivered(KEY_B)


def test_the_state_file_is_private(tmp_path: Path) -> None:
    path = tmp_path / "state.json"
    FileRunState(path).record_delivered(KEY_A)
    assert stat.S_IMODE(path.stat().st_mode) == 0o600


def test_only_the_newest_keys_are_kept(tmp_path: Path) -> None:
    path = tmp_path / "state.json"
    state = FileRunState(path, keep=2)
    for key in (KEY_A, KEY_B, KEY_C):
        state.record_delivered(key)
    assert not state.has_delivered(KEY_A)
    assert state.has_delivered(KEY_B)
    assert state.has_delivered(KEY_C)


def test_recording_the_same_key_twice_keeps_one_entry(tmp_path: Path) -> None:
    path = tmp_path / "state.json"
    state = FileRunState(path)
    state.record_delivered(KEY_A)
    state.record_delivered(KEY_A)
    assert json.loads(path.read_text(encoding="utf-8"))["delivered"] == [KEY_A]


@pytest.mark.parametrize(
    "text",
    [
        "{not json",
        json.dumps({"version": 2, "delivered": []}),
        json.dumps({"version": 1, "delivered": [1]}),
    ],
)
def test_a_corrupt_or_foreign_state_file_is_an_error_not_an_empty_state(
    tmp_path: Path, text: str
) -> None:
    path = tmp_path / "state.json"
    path.write_text(text, encoding="utf-8")
    with pytest.raises(StateError) as caught:
        _ = FileRunState(path).has_delivered(KEY_A)
    assert caught.value.code == "corrupt"


def test_a_crash_between_write_and_replace_leaves_the_old_state_intact(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    path = tmp_path / "state.json"
    state = FileRunState(path)
    state.record_delivered(KEY_A)
    before = path.read_bytes()

    def crash(_self: Path, _target: str | Path) -> Path:
        raise OSError("power cut")

    monkeypatch.setattr(Path, "replace", crash)
    with pytest.raises(StateError) as caught:
        state.record_delivered(KEY_B)
    assert caught.value.code == "unwritable"
    monkeypatch.undo()
    assert path.read_bytes() == before
    assert sorted(p.name for p in tmp_path.iterdir()) == ["state.json"]


def test_a_second_run_is_refused_while_the_first_holds_the_lock(tmp_path: Path) -> None:
    path = tmp_path / "state.json"
    with FileRunState(path).lock(), pytest.raises(AlreadyRunningError), FileRunState(path).lock():
        pass


def test_the_lock_is_released_when_the_run_ends(tmp_path: Path) -> None:
    path = tmp_path / "state.json"
    with FileRunState(path).lock():
        pass
    with FileRunState(path).lock():
        pass
