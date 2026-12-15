import os
from pathlib import Path

import pytest

from digest import bootstrap
from digest.config import Settings, checked_state_file
from digest.domain.errors import ConfigError

URL = "https://hooks.example.test/digest"
TOKEN = "w" * 20
SERVICE_TOKEN = "s" * 40


def settings(**env: str) -> Settings:
    for name, value in env.items():
        os.environ[f"DIGEST_{name.upper()}"] = value
    try:
        return bootstrap.load_settings()
    finally:
        for name in env:
            os.environ.pop(f"DIGEST_{name.upper()}", None)


def code_of(callable_: object) -> str:
    assert callable(callable_)
    with pytest.raises(ConfigError) as caught:
        callable_()
    return caught.value.code


def test_defaults_are_safe_and_nothing_is_configured() -> None:
    current = settings()
    assert current.webhook_url is None
    assert current.allow_insecure is False
    assert current.webhook_attempts == 3


def test_a_webhook_needs_both_url_and_token() -> None:
    assert code_of(settings(webhook_url=URL).webhook_target) == "webhook_not_configured"


def test_a_short_webhook_token_is_refused() -> None:
    current = settings(webhook_url=URL, webhook_token="x" * 15)
    assert code_of(current.webhook_target) == "webhook_token_too_short"


def test_plain_http_is_refused_unless_explicitly_allowed() -> None:
    url = "http://hooks.example.test/digest"
    assert code_of(settings(webhook_url=url, webhook_token=TOKEN).webhook_target) == (
        "webhook_requires_https"
    )
    allowed = settings(webhook_url=url, webhook_token=TOKEN, allow_insecure="true")
    assert allowed.webhook_target().url == url


def test_https_with_a_valid_token_is_accepted() -> None:
    target = settings(webhook_url=URL, webhook_token=TOKEN).webhook_target()
    assert target.url == URL
    assert target.token == TOKEN


@pytest.mark.parametrize(
    "url",
    [
        "ftp://hooks.example.test/digest",
        "https://",
        "https://hooks.example.test:99999/digest",
        "https://user:pass@hooks.example.test/digest",
    ],
)
def test_malformed_or_credential_bearing_urls_are_refused(url: str) -> None:
    current = settings(webhook_url=url, webhook_token=TOKEN, allow_insecure="true")
    assert code_of(current.webhook_target) in {"webhook_url_invalid", "webhook_url_has_credentials"}


def test_the_webhook_token_never_appears_in_its_repr() -> None:
    target = settings(webhook_url=URL, webhook_token=TOKEN).webhook_target()
    assert TOKEN not in repr(target)


def test_the_service_needs_a_token_of_at_least_32_characters() -> None:
    assert code_of(settings().service_token_value) == "service_token_missing"
    short = settings(service_token="s" * 31)
    assert code_of(short.service_token_value) == "service_token_too_short"
    assert settings(service_token=SERVICE_TOKEN).service_token_value() == SERVICE_TOKEN


def test_an_invalid_setting_is_named_but_its_value_and_neighbours_are_not_printed() -> None:
    with pytest.raises(ConfigError) as caught:
        _ = settings(max_input_rows="0", service_token=SERVICE_TOKEN, service_port="abc")
    assert caught.value.code == "invalid_settings"
    rendered = str(caught.value)
    assert "max_input_rows" in rendered
    assert SERVICE_TOKEN not in rendered
    assert "abc" not in rendered


def test_the_env_example_lists_exactly_the_settings_fields() -> None:
    example = Path(__file__).resolve().parent.parent / ".env.example"
    documented = {
        line.split("=", 1)[0]
        for line in example.read_text(encoding="utf-8").splitlines()
        if line.startswith("DIGEST_")
    }
    fields = {f"DIGEST_{name.upper()}" for name in Settings.model_fields}
    assert documented == fields


def test_the_state_file_folder_must_exist(tmp_path: Path) -> None:
    with pytest.raises(ConfigError) as caught:
        _ = checked_state_file(tmp_path / "missing" / "state.json")
    assert caught.value.code == "state_dir_missing"


def test_a_world_writable_state_folder_is_refused(tmp_path: Path) -> None:
    folder = tmp_path / "shared"
    folder.mkdir()
    folder.chmod(0o777)
    with pytest.raises(ConfigError) as caught:
        _ = checked_state_file(folder / "state.json")
    assert caught.value.code == "state_dir_world_writable"


def test_a_private_state_folder_is_accepted(tmp_path: Path) -> None:
    folder = tmp_path / "private"
    folder.mkdir()
    folder.chmod(0o700)
    assert checked_state_file(folder / "state.json") == folder / "state.json"


def test_a_directory_cannot_be_the_state_file(tmp_path: Path) -> None:
    with pytest.raises(ConfigError) as caught:
        _ = checked_state_file(tmp_path)
    assert caught.value.code == "state_file_is_directory"
