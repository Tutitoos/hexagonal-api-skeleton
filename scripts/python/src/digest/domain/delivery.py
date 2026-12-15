"""A digest ready to deliver, and the run key that makes re-running the same input deliver once."""

import hashlib
import json
from collections.abc import Iterable
from dataclasses import dataclass
from datetime import date

from digest.domain.order import RawOrder
from digest.domain.summary import Summary, summary_payload

# Bump the version tag when the canonical form changes, so old keys cannot collide with new ones.
_KEY_VERSION = "digest-run-v1"


@dataclass(frozen=True, slots=True)
class Digest:
    run_key: str
    run_date: date
    summary: Summary


def fingerprint(raws: Iterable[RawOrder]) -> str:
    """SHA-256 over the rows in input order. Any changed byte of a field changes it."""
    hasher = hashlib.sha256()
    for raw in raws:
        record = {"row": raw.row, "fields": None if raw.fields is None else dict(raw.fields)}
        line = json.dumps(record, sort_keys=True, separators=(",", ":"), ensure_ascii=True)
        hasher.update(line.encode("ascii") + b"\n")
    return hasher.hexdigest()


def run_key(input_fingerprint: str, run_date: date) -> str:
    """One key per input content and UTC day: the same file delivers at most once a day."""
    material = f"{_KEY_VERSION}|{run_date.isoformat()}|{input_fingerprint}"
    return hashlib.sha256(material.encode("ascii")).hexdigest()


def digest_payload(digest: Digest) -> dict[str, object]:
    return {
        "run_key": digest.run_key,
        "run_date": digest.run_date.isoformat(),
        "summary": summary_payload(digest.summary),
    }


def envelope(status: str, digest: Digest) -> dict[str, object]:
    """The one JSON document a run prints: stdout, the CLI and the webhook all use this shape."""
    return {"status": status, **digest_payload(digest)}
