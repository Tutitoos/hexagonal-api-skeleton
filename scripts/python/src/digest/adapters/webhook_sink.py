"""Webhook delivery: timeouts, retry on 5xx and timeouts, no redirects, no secrets in errors."""

import json
import time
from collections.abc import Callable

import httpx

from digest.domain.delivery import Digest, envelope
from digest.domain.errors import SinkError


def make_client(*, connect_timeout: float, read_timeout: float) -> httpx.Client:
    """The only HTTP client the sink uses: no redirects, no proxy or netrc from the environment."""
    return httpx.Client(
        timeout=httpx.Timeout(read_timeout, connect=connect_timeout, pool=connect_timeout),
        follow_redirects=False,
        trust_env=False,
    )


class WebhookSink:
    # shortcut: backoff has no jitter, add it when many workers share one receiver.
    def __init__(
        self,
        client: httpx.Client,
        *,
        url: str,
        token: str,
        max_attempts: int,
        backoff_seconds: float,
        sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        self._client = client
        self._url = url
        self._token = token
        self._max_attempts = max_attempts
        self._backoff = backoff_seconds
        self._sleep = sleep

    def deliver(self, digest: Digest) -> None:
        body = json.dumps(envelope("delivered", digest), sort_keys=True).encode("utf-8")
        headers = {
            "Authorization": f"Bearer {self._token}",
            # Same key on every retry: the receiver can drop duplicates of one run.
            "Idempotency-Key": digest.run_key,
            "Content-Type": "application/json",
        }
        for attempt in range(self._max_attempts):
            if attempt:
                self._sleep(self._backoff * 2 ** (attempt - 1))
            status = self._send(body, headers)
            if status is not None and 200 <= status < 300:
                return
            if status is not None and status < 500:
                raise SinkError(f"http_{status}")
        raise SinkError("unavailable")

    def _send(self, body: bytes, headers: dict[str, str]) -> int | None:
        """The status code, or None for a timeout. The response body is never read."""
        try:
            with self._client.stream("POST", self._url, content=body, headers=headers) as response:
                return response.status_code
        except httpx.TimeoutException:
            return None
        except httpx.HTTPError:
            # The exception text can carry the URL; the code alone is what callers may see.
            raise SinkError("transport") from None
