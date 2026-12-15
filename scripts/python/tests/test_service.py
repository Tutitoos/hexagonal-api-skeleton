import hmac
from collections.abc import Iterator

import pytest
from fastapi.testclient import TestClient

from digest.domain.errors import ConfigError
from digest.service import app as service_app
from digest.service.app import create_app
from fakes import NOW, FixedClock

TOKEN = "t" * 40
ORDER = (
    '{"id":"ord-1","customer":"Ada","amount_cents":1250,"currency":"EUR",'
    '"status":"paid","created_at":"2026-01-02T10:00:00Z"}'
)


def client(*, max_body: int = 4096, max_orders: int = 2, raise_server: bool = True) -> TestClient:
    app = create_app(
        token=TOKEN,
        max_body_bytes=max_body,
        max_orders=max_orders,
        clock=FixedClock(NOW),
    )
    return TestClient(app, raise_server_exceptions=raise_server)


def auth(token: str = TOKEN) -> dict[str, str]:
    return {"Authorization": f"Bearer {token}"}


def test_health_is_public() -> None:
    response = client().get("/health")
    assert response.status_code == 200
    assert response.json() == {"status": "ok"}


def test_a_digest_request_without_a_token_is_unauthorized_with_a_challenge() -> None:
    response = client().post("/digests", content=f"[{ORDER}]")
    assert response.status_code == 401
    assert response.headers["WWW-Authenticate"] == "Bearer"
    assert response.json() == {"error": {"code": "unauthorized"}}


@pytest.mark.parametrize(
    "headers",
    [
        {"Authorization": f"Bearer {'x' * 40}"},
        {"Authorization": f"Basic {TOKEN}"},
        {"Authorization": "Bearer "},
        {"Authorization": TOKEN},
    ],
)
def test_wrong_or_malformed_credentials_are_refused(headers: dict[str, str]) -> None:
    assert client().post("/digests", content="[]", headers=headers).status_code == 401


def test_a_token_in_the_query_string_is_not_accepted() -> None:
    response = client().post(f"/digests?token={TOKEN}", content="[]")
    assert response.status_code == 401


def test_the_token_is_compared_in_constant_time(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[tuple[bytes, bytes]] = []
    real = hmac.compare_digest

    def spy(left: bytes, right: bytes) -> bool:
        calls.append((left, right))
        return real(left, right)

    monkeypatch.setattr(hmac, "compare_digest", spy)
    _ = client().post("/digests", content="[]", headers=auth())
    assert calls == [(TOKEN.encode(), TOKEN.encode())]


def test_a_valid_request_returns_the_digest_summary_and_delivers_nothing() -> None:
    response = client().post("/digests", content=f"[{ORDER}]", headers=auth())
    assert response.status_code == 200
    body = response.json()
    assert body["run_date"] == "2026-01-02"
    assert body["summary"]["accepted"] == 1
    assert body["summary"]["totals"] == [{"currency": "EUR", "orders": 1, "total_cents": 1250}]


def test_invalid_json_is_unprocessable_with_a_stable_code() -> None:
    response = client().post("/digests", content="[{", headers=auth())
    assert response.status_code == 422
    assert response.json() == {"error": {"code": "invalid_body"}}


def test_a_body_that_is_not_an_array_is_unprocessable() -> None:
    assert client().post("/digests", content='{"id": 1}', headers=auth()).status_code == 422


def test_more_orders_than_the_limit_are_unprocessable() -> None:
    response = client(max_orders=1).post("/digests", content=f"[{ORDER},{ORDER}]", headers=auth())
    assert response.status_code == 422
    assert response.json() == {"error": {"code": "too_many_orders"}}


def test_a_declared_body_over_the_limit_is_refused_before_it_is_read() -> None:
    response = client(max_body=50).post(
        "/digests",
        content=f"[{ORDER}]",
        headers={**auth(), "Content-Length": "100000"},
    )
    assert response.status_code == 413
    assert response.json() == {"error": {"code": "payload_too_large"}}


def test_a_chunked_body_over_the_limit_is_refused() -> None:
    def chunks() -> Iterator[bytes]:
        for _ in range(10):
            yield b"[" + b" " * 40 + b"]"

    response = client(max_body=100).post("/digests", content=chunks(), headers=auth())
    assert response.status_code == 413


def test_an_unexpected_failure_returns_a_stable_code_and_no_internals(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def explode(*_args: object, **_kwargs: object) -> object:
        raise RuntimeError("internal detail with a secret 999")

    monkeypatch.setattr(service_app, "preview_digest", explode)
    response = client(raise_server=False).post("/digests", content="[]", headers=auth())
    assert response.status_code == 500
    assert response.json() == {"error": {"code": "internal_error"}}
    assert "secret" not in response.text
    assert "Traceback" not in response.text


def test_unknown_paths_and_methods_have_stable_codes() -> None:
    assert client().get("/nope").json() == {"error": {"code": "not_found"}}
    assert client().get("/digests").json() == {"error": {"code": "method_not_allowed"}}


def test_no_documentation_endpoints_are_published() -> None:
    assert client().get("/docs").status_code == 404
    assert client().get("/openapi.json").status_code == 404


def test_the_service_refuses_to_start_with_a_short_token() -> None:
    with pytest.raises(ConfigError) as caught:
        _ = create_app(token="short", max_body_bytes=10, max_orders=1, clock=FixedClock(NOW))
    assert caught.value.code == "service_token_too_short"
