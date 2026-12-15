from pathlib import Path

import pytest

from digest.adapters.csv_source import CsvOrderSource
from digest.adapters.json_source import JsonOrderSource
from digest.domain.errors import InputRejectedError, SourceError
from digest.domain.order import RawOrder, RejectedRow, RejectionReason, parse_order

HEADER = "id,customer,amount_cents,currency,status,created_at\n"
GOOD_LINE = "ord-1,Ada,1250,EUR,paid,2026-01-02T10:00:00Z\n"


def write(path: Path, text: str | bytes) -> Path:
    if isinstance(text, bytes):
        path.write_bytes(text)
    else:
        path.write_text(text, encoding="utf-8")
    return path


def csv_source(path: Path, *, max_bytes: int = 1_000_000, max_rows: int = 1000) -> CsvOrderSource:
    return CsvOrderSource(path, max_bytes=max_bytes, max_rows=max_rows)


def json_source(path: Path, *, max_bytes: int = 1_000_000, max_rows: int = 1000) -> JsonOrderSource:
    return JsonOrderSource(path, max_bytes=max_bytes, max_rows=max_rows)


def reject_code(source: CsvOrderSource | JsonOrderSource) -> str:
    with pytest.raises(InputRejectedError) as caught:
        _ = list(source.read())
    return caught.value.code


class TestCsvSource:
    def test_reads_rows_with_their_line_numbers_and_skips_the_byte_order_mark(
        self, tmp_path: Path
    ) -> None:
        path = write(
            tmp_path / "o.csv", "\ufeff" + HEADER + GOOD_LINE + GOOD_LINE.replace("1", "2")
        )
        rows = list(csv_source(path).read())
        assert [r.row for r in rows] == [2, 3]
        assert rows[0].fields is not None
        assert rows[0].fields["id"] == "ord-1"

    def test_a_missing_required_column_rejects_the_whole_input(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", "id,customer\nord-1,Ada\n")
        assert reject_code(csv_source(path)) == "missing_columns"

    def test_an_empty_file_has_no_header_and_is_rejected(self, tmp_path: Path) -> None:
        assert reject_code(csv_source(write(tmp_path / "o.csv", ""))) == "missing_columns"

    def test_more_rows_than_the_limit_reject_the_whole_input(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", HEADER + GOOD_LINE * 3)
        assert reject_code(csv_source(path, max_rows=2)) == "too_many_rows"

    def test_exactly_the_row_limit_is_accepted(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", HEADER + GOOD_LINE * 2)
        assert len(list(csv_source(path, max_rows=2).read())) == 2

    def test_a_file_over_the_byte_limit_is_rejected_before_it_is_read(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", HEADER + GOOD_LINE)
        assert reject_code(csv_source(path, max_bytes=10)) == "too_large"

    def test_a_short_row_is_a_missing_field_not_a_crash(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", HEADER + "ord-1,Ada\n")
        (raw,) = csv_source(path).read()
        assert parse_order(raw) == RejectedRow(2, RejectionReason.MISSING_FIELD, "amount_cents")

    def test_a_row_with_extra_cells_is_malformed(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", HEADER + GOOD_LINE.rstrip("\n") + ",extra\n")
        (raw,) = csv_source(path).read()
        assert raw.fields is None
        assert parse_order(raw) == RejectedRow(2, RejectionReason.MALFORMED_ROW)

    def test_a_broken_record_is_reported_and_the_next_row_still_arrives(
        self, tmp_path: Path
    ) -> None:
        huge = "x" * 200_000
        path = write(tmp_path / "o.csv", HEADER + f"ord-1,{huge},1,EUR,paid,x\n" + GOOD_LINE)
        rows = list(csv_source(path).read())
        assert [r.fields is None for r in rows] == [True, False]
        assert rows[1].fields is not None
        assert rows[1].fields["id"] == "ord-1"

    def test_bytes_that_are_not_utf8_reject_the_whole_input(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.csv", HEADER.encode() + b"ord-1,\xff\xfe,1,EUR,paid,x\n")
        assert reject_code(csv_source(path)) == "not_utf8"

    def test_a_missing_file_is_a_source_error(self, tmp_path: Path) -> None:
        with pytest.raises(SourceError) as caught:
            _ = list(csv_source(tmp_path / "absent.csv").read())
        assert caught.value.code == "unreadable"


class TestJsonSource:
    def test_reads_an_array_of_objects_numbered_from_one(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.json", '[{"id": "a"}, {"id": "b"}]')
        rows = list(json_source(path).read())
        assert [r.row for r in rows] == [1, 2]
        assert rows[1].fields == {"id": "b"}

    def test_an_item_that_is_not_an_object_is_malformed_not_fatal(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.json", '[1, {"id": "b"}]')
        rows = list(json_source(path).read())
        assert rows[0] == RawOrder(1, None)
        assert rows[1].fields == {"id": "b"}

    @pytest.mark.parametrize("text", ['{"id": "a"}', "not json", "[", '"\\ud800"'])
    def test_anything_but_a_valid_array_rejects_the_input(self, tmp_path: Path, text: str) -> None:
        path = write(tmp_path / "o.json", text)
        assert reject_code(json_source(path)) in {"not_an_array", "invalid_json"}

    def test_invalid_utf8_is_invalid_json(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.json", b'[{"id": "\xff"}]')
        assert reject_code(json_source(path)) == "invalid_json"

    def test_a_file_over_the_byte_limit_is_rejected(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.json", '[{"id": "a"}]')
        assert reject_code(json_source(path, max_bytes=5)) == "too_large"

    def test_more_items_than_the_limit_reject_the_input(self, tmp_path: Path) -> None:
        path = write(tmp_path / "o.json", '[{"id": "a"}, {"id": "b"}, {"id": "c"}]')
        assert reject_code(json_source(path, max_rows=2)) == "too_many_rows"
