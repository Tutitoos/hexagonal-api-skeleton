import io
import json
import logging

from digest.logging import configure


def captured(action: object) -> list[dict[str, object]]:
    stream = io.StringIO()
    logger = configure("DEBUG", stream)
    assert callable(action)
    action(logger)
    return [json.loads(line) for line in stream.getvalue().splitlines()]


def test_each_record_is_one_json_line_with_its_extra_fields() -> None:
    (record,) = captured(lambda log: log.info("digest run finished", extra={"accepted": 3}))
    assert record["level"] == "INFO"
    assert record["msg"] == "digest run finished"
    assert record["accepted"] == 3
    assert record["logger"] == "digest"


def test_credential_like_keys_are_redacted_whatever_their_case() -> None:
    (record,) = captured(
        lambda log: log.info(
            "x",
            extra={"webhook_token": "abc123", "Authorization": "Bearer zzz", "db_password": "p"},
        )
    )
    assert record["webhook_token"] == "[redacted]"
    assert record["Authorization"] == "[redacted]"
    assert record["db_password"] == "[redacted]"


def test_structured_values_are_logged_by_type_not_by_content() -> None:
    (record,) = captured(lambda log: log.info("x", extra={"rows": [{"customer": "Ada"}]}))
    assert record["rows"] == "list"


def test_an_exception_is_logged_by_type_and_its_message_is_dropped() -> None:
    def fail(log: logging.Logger) -> None:
        def unsafe() -> None:
            raise ValueError("customer Ada at 10 Main Street")

        try:
            unsafe()
        except ValueError:
            log.exception("digest failed")

    (record,) = captured(fail)
    assert record["error_type"] == "ValueError"
    assert "Ada" not in json.dumps(record)


def test_configuring_twice_does_not_duplicate_lines() -> None:
    stream = io.StringIO()
    configure("INFO", stream)
    logger = configure("INFO", stream)
    logger.info("once")
    assert len(stream.getvalue().splitlines()) == 1
