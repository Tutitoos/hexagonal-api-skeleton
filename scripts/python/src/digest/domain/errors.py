"""Expected failures. Every error has a stable `code` that is safe to log, print or return."""


class DigestError(Exception):
    """Base of every failure the program handles on purpose.

    `code` is a stable snake_case identifier. `detail` is optional context that must never hold a
    secret, a URL, a header or a row value: nothing else goes into the message.
    """

    def __init__(self, code: str, detail: str = "") -> None:
        super().__init__(f"{code}: {detail}" if detail else code)
        self.code = code
        self.detail = detail


class ConfigError(DigestError):
    """Configuration or usage is wrong (exit 2). Lives here so every failure maps by type."""


class InputRejectedError(DigestError):
    """The input as a whole is unacceptable: over a limit, wrong header, not decodable (exit 3)."""


class SourceError(DigestError):
    """The input could not be read (exit 1)."""


class SinkError(DigestError):
    """Delivery failed (exit 1)."""


class StateError(DigestError):
    """The run state is unreadable, corrupt or unwritable (exit 1)."""


class AlreadyRunningError(StateError):
    """Another run holds the state lock (exit 1)."""
