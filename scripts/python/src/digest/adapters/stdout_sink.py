"""Delivery to a text stream: one JSON document per digest, the same shape as the webhook."""

import json
from typing import TextIO

from digest.domain.delivery import Digest, envelope


class StdoutSink:
    def __init__(self, stream: TextIO) -> None:
        self._stream = stream

    def deliver(self, digest: Digest) -> None:
        self._stream.write(json.dumps(envelope("delivered", digest), sort_keys=True) + "\n")
        self._stream.flush()
