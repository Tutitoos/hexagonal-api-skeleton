"""FastAPI app: GET /health (public) and POST /digests (bearer token, bounded body, summary only).

Thin on purpose: it parses the body, calls the app use case and returns the summary. It never
delivers to a sink and never writes state.
"""

import hmac
import json
from collections.abc import Iterator
from typing import Final

from fastapi import FastAPI, Request
from fastapi.responses import JSONResponse
from starlette.exceptions import HTTPException as StarletteHTTPException

from digest.app.use_cases import preview_digest
from digest.domain.delivery import digest_payload
from digest.domain.errors import ConfigError
from digest.domain.order import RawOrder
from digest.domain.ports import Clock

MIN_TOKEN_LENGTH: Final = 32
_BEARER: Final = "Bearer "


class ApiError(Exception):
    """A failure the client may see: a stable code and an HTTP status, never internals."""

    def __init__(self, status: int, code: str) -> None:
        super().__init__(code)
        self.status = status
        self.code = code


class _ParsedRows:
    """Adapts the already-parsed request rows to the OrderSource port."""

    def __init__(self, rows: list[RawOrder]) -> None:
        self._rows = rows

    def read(self) -> Iterator[RawOrder]:
        yield from self._rows


# shortcut: no rate limiting in the process, put the service behind a gateway that limits callers,
# and add a limiter here once it is exposed without one.
def create_app(*, token: str, max_body_bytes: int, max_orders: int, clock: Clock) -> FastAPI:
    if len(token) < MIN_TOKEN_LENGTH:
        raise ConfigError("service_token_too_short", f"at least {MIN_TOKEN_LENGTH} chars")
    expected = token.encode("utf-8")
    app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None)

    @app.exception_handler(ApiError)
    async def api_error(_request: Request, error: ApiError) -> JSONResponse:
        headers = {"WWW-Authenticate": "Bearer"} if error.status == 401 else None
        return _error(error.status, error.code, headers)

    @app.exception_handler(StarletteHTTPException)
    async def http_error(_request: Request, error: StarletteHTTPException) -> JSONResponse:
        code = "not_found" if error.status_code == 404 else "method_not_allowed"
        return _error(error.status_code, code)

    @app.exception_handler(Exception)
    async def unexpected(_request: Request, _exc: Exception) -> JSONResponse:
        return _error(500, "internal_error")

    @app.get("/health")
    async def health() -> dict[str, str]:
        return {"status": "ok"}

    @app.post("/digests")
    async def create_digest(request: Request) -> dict[str, object]:
        _authorize(request, expected)
        body = await _bounded_body(request, max_body_bytes)
        rows = _orders(body, max_orders)
        return digest_payload(preview_digest(_ParsedRows(rows), clock).digest)

    return app


def _authorize(request: Request, expected: bytes) -> None:
    header = request.headers.get("authorization", "")
    presented = header[len(_BEARER) :].encode("utf-8") if header.startswith(_BEARER) else b""
    # Constant-time comparison; a missing or malformed header compares as an empty token.
    if not hmac.compare_digest(presented, expected):
        raise ApiError(401, "unauthorized")


async def _bounded_body(request: Request, max_bytes: int) -> bytes:
    declared = request.headers.get("content-length")
    if declared is not None and declared.isdigit() and int(declared) > max_bytes:
        raise ApiError(413, "payload_too_large")
    chunks: list[bytes] = []
    received = 0
    async for chunk in request.stream():
        received += len(chunk)
        if received > max_bytes:
            raise ApiError(413, "payload_too_large")
        chunks.append(chunk)
    return b"".join(chunks)


def _orders(body: bytes, max_orders: int) -> list[RawOrder]:
    try:
        payload: object = json.loads(body)
    except ValueError:
        raise ApiError(422, "invalid_body") from None
    if not isinstance(payload, list):
        raise ApiError(422, "invalid_body")
    if len(payload) > max_orders:
        raise ApiError(422, "too_many_orders")
    return [
        RawOrder(position, item if isinstance(item, dict) else None)
        for position, item in enumerate(payload, start=1)
    ]


def _error(status: int, code: str, headers: dict[str, str] | None = None) -> JSONResponse:
    return JSONResponse({"error": {"code": code}}, status_code=status, headers=headers)
