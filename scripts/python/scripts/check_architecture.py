"""Architecture gate for src/digest: dependency direction and forbidden patterns. Stdlib only.

Each violation prints `path:line [rule] message`; any violation exits 1. Tests plant one violation
per rule in tests/test_architecture_gate.py, so a rule that stops firing fails the suite.

Import names are resolved through each file's own aliases, so `from datetime import datetime`
followed by `datetime.now()` is caught the same as `datetime.datetime.now()`.
"""

import ast
import sys
from dataclasses import dataclass
from pathlib import Path

PACKAGE = "digest"
SRC = Path(__file__).resolve().parent.parent / "src"

FORBIDDEN_NAMES = frozenset(
    {"utils", "helpers", "common", "misc", "models", "controllers", "services", "managers"}
)
# Standard library modules the pure layers may use. Anything else (os, pathlib, logging, ...) is IO.
PURE_STDLIB = frozenset(
    {
        "__future__",
        "collections",
        "contextlib",
        "dataclasses",
        "datetime",
        "decimal",
        "enum",
        "functools",
        "hashlib",
        "itertools",
        "json",
        "re",
        "typing",
    }
)
PURE_LAYERS = frozenset({"domain", "app"})

# Which digest layers each layer may import. Adapters, the service and config are only reached
# from the composition root (bootstrap) and the CLI; nothing reaches back into the core.
LAYER_IMPORTS: dict[str, frozenset[str]] = {
    "root": frozenset(),
    "__main__": frozenset({"cli"}),
    "domain": frozenset({"domain"}),
    "app": frozenset({"domain", "app"}),
    "adapters": frozenset({"domain", "app", "adapters"}),
    "service": frozenset({"domain", "app", "service"}),
    "config": frozenset({"domain", "config"}),
    "logging": frozenset({"logging"}),
    "cli": frozenset({"domain", "app", "bootstrap", "config", "logging", "cli"}),
    "bootstrap": frozenset(
        {"domain", "app", "adapters", "service", "config", "logging", "bootstrap"}
    ),
}

# Third-party packages and the only layers allowed to import each one.
THIRD_PARTY_HOMES: dict[str, frozenset[str]] = {
    "httpx": frozenset({"adapters"}),
    "fastapi": frozenset({"service", "bootstrap"}),
    "starlette": frozenset({"service"}),
    "uvicorn": frozenset({"bootstrap"}),
    "pydantic": frozenset({"config", "bootstrap"}),
    "pydantic_settings": frozenset({"config"}),
}
FORBIDDEN_IMPORTS = frozenset(
    {"subprocess", "pickle", "marshal", "shelve", "yaml", "requests", "urllib3"}
)
DANGEROUS_CALLS = frozenset(
    {
        "eval",
        "exec",
        "os.system",
        "os.popen",
        "tempfile.mktemp",
        "yaml.load",
        "marshal.loads",
        "pickle.loads",
    }
)
NONDETERMINISTIC_CALLS = frozenset(
    {
        "time.time",
        "time.monotonic",
        "time.perf_counter",
        "datetime.datetime.now",
        "datetime.datetime.utcnow",
        "datetime.datetime.today",
        "datetime.date.today",
        "uuid.uuid1",
        "uuid.uuid4",
        "secrets.token_hex",
        "secrets.token_urlsafe",
    }
)
MUTABLE_CONSTRUCTORS = frozenset({"list", "dict", "set", "collections.defaultdict"})
ENVIRONMENT = frozenset({"os.environ", "os.getenv"})


RULES = frozenset(
    {
        "layout",
        "forbidden-name",
        "layer-import",
        "stdlib-allowlist",
        "third-party-home",
        "relative-import",
        "forbidden-import",
        "dangerous-call",
        "nondeterministic-call",
        "print-outside-cli",
        "tls-verify-disabled",
        "bare-except",
        "mutable-default",
        "module-state",
        "env-outside-bootstrap",
        "config-outside-bootstrap",
    }
)


@dataclass(frozen=True, slots=True)
class Violation:
    path: str
    line: int
    rule: str
    message: str


def layer_of(relative: Path) -> str:
    parts = _parts(relative)
    return "root" if len(parts) == 1 else parts[1]


def module_of(relative: Path) -> str:
    return ".".join(_parts(relative))


def _parts(relative: Path) -> list[str]:
    parts = list(relative.with_suffix("").parts)
    return parts[:-1] if parts[-1] == "__init__" else parts


def check_tree(src: Path = SRC) -> list[Violation]:
    violations: list[Violation] = []
    for path in sorted(src.rglob("*.py")):
        relative = path.relative_to(src)
        violations.extend(_folder_violations(relative))
        violations.extend(check_source(relative, path.read_text(encoding="utf-8")))
    return violations


def check_source(relative: Path, text: str) -> list[Violation]:
    tree = ast.parse(text, filename=str(relative))
    layer = layer_of(relative)
    module = module_of(relative)
    path = relative.as_posix()
    aliases = _aliases(tree)
    found: list[tuple[int, str, str]] = []
    if _parts(relative)[0] != PACKAGE:
        found.append((1, "layout", f"code lives under the '{PACKAGE}' package only"))
    elif layer not in LAYER_IMPORTS:
        found.append(
            (1, "layout", f"'{layer}' is not a known layer; add it to the gate on purpose")
        )
    for node in ast.walk(tree):
        found.extend(_import_findings(node, layer))
        found.extend(_call_findings(node, aliases, layer, module))
        found.extend(_access_findings(node, aliases, module))
        found.extend(_definition_findings(node))
    if layer in PURE_LAYERS:
        found.extend(_module_state_findings(tree, aliases))
    return [Violation(path, line, rule, message) for line, rule, message in sorted(found)]


def _folder_violations(relative: Path) -> list[Violation]:
    return [
        Violation(
            relative.as_posix(),
            1,
            "forbidden-name",
            f"'{part}/' is a vague name; name it by what it does",
        )
        for part in _parts(relative)
        if part in FORBIDDEN_NAMES
    ]


def _aliases(tree: ast.Module) -> dict[str, str]:
    aliases: dict[str, str] = {}
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for item in node.names:
                aliases[item.asname or item.name.split(".")[0]] = (
                    item.name if item.asname else item.name.split(".")[0]
                )
        elif isinstance(node, ast.ImportFrom) and node.module and node.level == 0:
            for item in node.names:
                aliases[item.asname or item.name] = f"{node.module}.{item.name}"
    return aliases


def qualified(node: ast.expr, aliases: dict[str, str]) -> str | None:
    attributes: list[str] = []
    current = node
    while isinstance(current, ast.Attribute):
        attributes.append(current.attr)
        current = current.value
    if not isinstance(current, ast.Name):
        return None
    head = aliases.get(current.id, current.id)
    return ".".join([head, *reversed(attributes)])


def _import_findings(node: ast.AST, layer: str) -> list[tuple[int, str, str]]:
    if isinstance(node, ast.ImportFrom) and node.level > 0:
        return [
            (
                node.lineno,
                "relative-import",
                "use the absolute 'digest.' path, not a relative import",
            )
        ]
    if isinstance(node, ast.ImportFrom):
        names = (
            [f"digest.{item.name}" for item in node.names]
            if node.module == PACKAGE
            else [node.module or ""]
        )
        return [finding for name in names for finding in _module_findings(node.lineno, name, layer)]
    if isinstance(node, ast.Import):
        return [
            finding
            for item in node.names
            for finding in _module_findings(node.lineno, item.name, layer)
        ]
    return []


def _module_findings(line: int, name: str, layer: str) -> list[tuple[int, str, str]]:  # noqa: PLR0911 - one early return per rule reads better than a table
    top = name.split(".", maxsplit=1)[0]
    if top in FORBIDDEN_IMPORTS:
        return [(line, "forbidden-import", f"'{top}' is not allowed in this stack; see the README")]
    if top == PACKAGE:
        target = name.split(".")[1] if "." in name else "root"
        if layer not in LAYER_IMPORTS or target not in LAYER_IMPORTS.get(layer, frozenset()):
            return [(line, "layer-import", f"layer '{layer}' may not import '{name}'")]
        return []
    if top in sys.stdlib_module_names:
        if layer in PURE_LAYERS and top not in PURE_STDLIB:
            return [
                (
                    line,
                    "stdlib-allowlist",
                    f"{layer}/ may not import the standard module '{top}' (I/O)",
                )
            ]
        return []
    homes = THIRD_PARTY_HOMES.get(top, frozenset())
    if layer not in homes:
        return [
            (
                line,
                "third-party-home",
                f"'{top}' may only be imported from {sorted(homes) or 'nowhere'}",
            )
        ]
    return []


def _call_findings(
    node: ast.AST, aliases: dict[str, str], layer: str, module: str
) -> list[tuple[int, str, str]]:
    if not isinstance(node, ast.Call):
        return []
    found: list[tuple[int, str, str]] = []
    name = qualified(node.func, aliases) or ""
    if name == "print" and module != "digest.cli":
        found.append(
            (
                node.lineno,
                "print-outside-cli",
                "only digest.cli may print; log through digest.logging",
            )
        )
    if name in DANGEROUS_CALLS:
        found.append((node.lineno, "dangerous-call", f"'{name}' is not allowed"))
    if layer in PURE_LAYERS and (name in NONDETERMINISTIC_CALLS or name.startswith("random.")):
        found.append(
            (node.lineno, "nondeterministic-call", f"'{name}' in {layer}/: inject a Clock or an id")
        )
    if name == "digest.config.Settings" and module not in {"digest.bootstrap", "digest.config"}:
        found.append(
            (node.lineno, "config-outside-bootstrap", "build Settings only in digest.bootstrap")
        )
    found.extend(
        (node.lineno, "tls-verify-disabled", "certificate verification must stay on")
        for keyword in node.keywords
        if keyword.arg == "verify"
        and isinstance(keyword.value, ast.Constant)
        and keyword.value.value is False
    )
    return found


def _access_findings(
    node: ast.AST, aliases: dict[str, str], module: str
) -> list[tuple[int, str, str]]:
    if not isinstance(node, ast.Attribute | ast.Name) or module == "digest.bootstrap":
        return []
    name = qualified(node, aliases)
    if name in ENVIRONMENT:
        return [
            (node.lineno, "env-outside-bootstrap", f"'{name}' is read only in digest.bootstrap")
        ]
    return []


def _definition_findings(node: ast.AST) -> list[tuple[int, str, str]]:
    if isinstance(node, ast.ExceptHandler) and node.type is None:
        return [(node.lineno, "bare-except", "catch a named exception type")]
    if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef | ast.Lambda):
        defaults = [*node.args.defaults, *(d for d in node.args.kw_defaults if d is not None)]
        return [
            (default.lineno, "mutable-default", "use None and build the value inside the function")
            for default in defaults
            if _is_mutable(default, {})
        ]
    return []


def _module_state_findings(tree: ast.Module, aliases: dict[str, str]) -> list[tuple[int, str, str]]:
    return [
        (
            statement.lineno,
            "module-state",
            "module-level mutable state is not allowed in domain/ or app/",
        )
        for statement in tree.body
        if isinstance(statement, ast.Assign | ast.AnnAssign)
        and statement.value is not None
        and _is_mutable(statement.value, aliases)
    ]


def _is_mutable(node: ast.expr, aliases: dict[str, str]) -> bool:
    if isinstance(node, ast.List | ast.Dict | ast.Set | ast.ListComp | ast.DictComp | ast.SetComp):
        return True
    return isinstance(node, ast.Call) and qualified(node.func, aliases) in MUTABLE_CONSTRUCTORS


def main() -> int:
    violations = check_tree(SRC)
    for violation in violations:
        print(
            f"{violation.path}:{violation.line} [{violation.rule}] {violation.message}",
            file=sys.stderr,
        )
    print("architecture: ok" if not violations else f"architecture: {len(violations)} violation(s)")
    return 0 if not violations else 1


if __name__ == "__main__":
    raise SystemExit(main())
