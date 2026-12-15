"""Settings from DIGEST_* variables. Fail closed: a bad value stops the program before any work."""

from dataclasses import dataclass, field
from pathlib import Path
from typing import Literal
from urllib.parse import urlsplit

from pydantic import Field, SecretStr, ValidationError
from pydantic_settings import BaseSettings, SettingsConfigDict

from digest.domain.errors import ConfigError

MIN_WEBHOOK_TOKEN_LENGTH = 16
MIN_SERVICE_TOKEN_LENGTH = 32
_WORLD_WRITABLE = 0o002


class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_prefix="DIGEST_", frozen=True, env_ignore_empty=True)

    log_level: Literal["DEBUG", "INFO", "WARNING", "ERROR"] = "INFO"
    max_input_bytes: int = Field(default=5_000_000, gt=0, le=100_000_000)
    max_input_rows: int = Field(default=10_000, gt=0, le=1_000_000)
    state_file: Path | None = None

    webhook_url: str | None = None
    webhook_token: SecretStr | None = None
    # Plain http is refused unless this is set on purpose (a private network, TLS elsewhere).
    allow_insecure: bool = False
    webhook_connect_timeout: float = Field(default=5.0, gt=0, le=60)
    webhook_read_timeout: float = Field(default=10.0, gt=0, le=120)
    webhook_attempts: int = Field(default=3, ge=1, le=5)
    webhook_backoff_seconds: float = Field(default=1.0, ge=0, le=60)

    service_token: SecretStr | None = None
    service_host: str = "127.0.0.1"
    service_port: int = Field(default=8080, ge=1, le=65535)
    service_max_body_bytes: int = Field(default=1_000_000, gt=0, le=10_000_000)
    service_max_orders: int = Field(default=10_000, gt=0, le=100_000)

    def webhook_target(self) -> WebhookTarget:
        if not self.webhook_url or self.webhook_token is None:
            raise ConfigError(
                "webhook_not_configured", "DIGEST_WEBHOOK_URL and DIGEST_WEBHOOK_TOKEN"
            )
        token = self.webhook_token.get_secret_value()
        if len(token) < MIN_WEBHOOK_TOKEN_LENGTH:
            raise ConfigError(
                "webhook_token_too_short", f"at least {MIN_WEBHOOK_TOKEN_LENGTH} chars"
            )
        try:
            parts = urlsplit(self.webhook_url)
            parts.port  # noqa: B018 - reading it validates the port
        except ValueError:
            raise ConfigError("webhook_url_invalid") from None
        if parts.scheme not in ("http", "https") or not parts.hostname:
            raise ConfigError("webhook_url_invalid")
        if parts.username is not None or parts.password is not None:
            raise ConfigError("webhook_url_has_credentials")
        if parts.scheme == "http" and not self.allow_insecure:
            raise ConfigError("webhook_requires_https", "set DIGEST_ALLOW_INSECURE=true to opt out")
        return WebhookTarget(url=self.webhook_url, token=token)

    def service_token_value(self) -> str:
        if self.service_token is None:
            raise ConfigError("service_token_missing", "DIGEST_SERVICE_TOKEN")
        token = self.service_token.get_secret_value()
        if len(token) < MIN_SERVICE_TOKEN_LENGTH:
            raise ConfigError(
                "service_token_too_short", f"at least {MIN_SERVICE_TOKEN_LENGTH} chars"
            )
        return token


@dataclass(frozen=True, slots=True)
class WebhookTarget:
    url: str
    token: str = field(repr=False)


def checked_state_file(path: Path) -> Path:
    """The state folder must exist and must not be world-writable: anyone there could swap it."""
    if path.is_dir():
        raise ConfigError("state_file_is_directory")
    directory = path.parent
    if not directory.is_dir():
        raise ConfigError("state_dir_missing")
    if directory.stat().st_mode & _WORLD_WRITABLE:
        raise ConfigError("state_dir_world_writable")
    return path


def invalid_fields(error: ValidationError) -> str:
    """Field names only: pydantic's messages can echo the input, which may be a secret."""
    names = {
        ".".join(str(part) for part in item["loc"]) for item in error.errors(include_input=False)
    }
    return ", ".join(sorted(names))
