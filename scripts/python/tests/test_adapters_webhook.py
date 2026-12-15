import json
import traceback
from collections.abc import Callable, Iterator
from datetime import date

import httpx
import pytest

from digest.adapters.webhook_sink import WebhookSink, make_client
from digest.domain.delivery import Digest
from digest.domain.errors import SinkError
from digest.domain.summary import classify, summarize

URL = "https://hooks.example.test/digest"
TOKEN = "t" * 40
KEY = "k" * 64
Handler = Callable[[httpx.Request], httpx.Response]


def digest() -> Digest:
    return Digest(run_key=KEY, run_date=date(2026, 1, 2), summary=summarize(classify([])))


def sink_for(
    handler: Handler, *, attempts: int = 3, sleeps: list[float] | None = None
) -> tuple[WebhookSink, list[httpx.Request]]:
    seen: list[httpx.Request] = []

    def record(request: httpx.Request) -> httpx.Response:
        seen.append(request)
        return handler(request)

    client = httpx.Client(transport=httpx.MockTransport(record), follow_redirects=False)
    recorded_sleeps = sleeps if sleeps is not None else []
    sink = WebhookSink(
        client,
        url=URL,
        token=TOKEN,
        max_attempts=attempts,
        backoff_seconds=0.5,
        sleep=recorded_sleeps.append,
    )
    return sink, seen


def status(code: int) -> Handler:
    return lambda _request: httpx.Response(code)


def sequence(*responses: Handler) -> Handler:
    remaining = list(responses)

    def handler(request: httpx.Request) -> httpx.Response:
        return remaining.pop(0)(request)

    return handler


def timeout(_request: httpx.Request) -> httpx.Response:
    raise httpx.ReadTimeout("slow")


def test_the_client_has_explicit_timeouts_and_ignores_redirects_and_environment() -> None:
    client = make_client(connect_timeout=2.0, read_timeout=7.0)
    assert client.timeout.connect == 2.0
    assert client.timeout.read == 7.0
    assert client.timeout.pool == 2.0
    assert client.follow_redirects is False
    assert client.trust_env is False


def test_a_success_sends_the_digest_once_with_the_token_only_in_the_header() -> None:
    sink, seen = sink_for(status(200))
    sink.deliver(digest())
    (request,) = seen
    assert request.headers["Authorization"] == f"Bearer {TOKEN}"
    assert request.headers["Idempotency-Key"] == KEY
    body = json.loads(request.content)
    assert body["status"] == "delivered"
    assert body["run_key"] == KEY
    assert TOKEN.encode() not in request.content


def test_a_server_error_is_retried_with_growing_backoff_then_succeeds() -> None:
    sleeps: list[float] = []
    sink, seen = sink_for(sequence(status(503), status(500), status(200)), sleeps=sleeps)
    sink.deliver(digest())
    assert len(seen) == 3
    assert sleeps == [0.5, 1.0]


def test_retries_are_bounded() -> None:
    sink, seen = sink_for(status(502), attempts=3)
    with pytest.raises(SinkError) as caught:
        sink.deliver(digest())
    assert caught.value.code == "unavailable"
    assert len(seen) == 3


def test_a_timeout_is_retried() -> None:
    sink, seen = sink_for(sequence(timeout, status(200)))
    sink.deliver(digest())
    assert len(seen) == 2


def test_a_client_error_is_not_retried() -> None:
    sink, seen = sink_for(status(400))
    with pytest.raises(SinkError) as caught:
        sink.deliver(digest())
    assert caught.value.code == "http_400"
    assert len(seen) == 1


def test_a_redirect_is_not_followed_and_is_a_failure() -> None:
    sink, seen = sink_for(
        lambda _r: httpx.Response(302, headers={"Location": "https://evil.test/"})
    )
    with pytest.raises(SinkError) as caught:
        sink.deliver(digest())
    assert caught.value.code == "http_302"
    assert len(seen) == 1
    assert all(request.url.host == "hooks.example.test" for request in seen)


def test_a_connection_failure_is_not_retried() -> None:
    def refused(_request: httpx.Request) -> httpx.Response:
        raise httpx.ConnectError(f"connection refused by {URL}")

    sink, seen = sink_for(refused)
    with pytest.raises(SinkError) as caught:
        sink.deliver(digest())
    assert caught.value.code == "transport"
    assert len(seen) == 1


def test_the_response_body_is_never_read() -> None:
    class Unreadable(httpx.SyncByteStream):
        def __iter__(self) -> Iterator[bytes]:
            raise AssertionError("the sink must not read the response body")

    sink, _ = sink_for(lambda _r: httpx.Response(200, stream=Unreadable()))
    sink.deliver(digest())


def test_no_error_text_carries_the_url_or_the_token() -> None:
    def refused(_request: httpx.Request) -> httpx.Response:
        raise httpx.ConnectError(f"connection refused by {URL} with {TOKEN}")

    sink, _ = sink_for(refused)
    with pytest.raises(SinkError) as caught:
        sink.deliver(digest())
    rendered = "".join(traceback.format_exception(caught.value))
    assert URL not in rendered
    assert TOKEN not in rendered
    assert TOKEN not in str(caught.value)
