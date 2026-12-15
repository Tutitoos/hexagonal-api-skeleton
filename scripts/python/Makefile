.PHONY: sync fmt lint typecheck arch test verify
.NOTPARALLEL:

# After `make sync` the environment is exactly what uv.lock pins: never re-resolve while checking.
RUN = uv run --no-sync

sync: ## install exactly what uv.lock pins, including the optional service extra
	uv sync --locked --all-extras

fmt:
	$(RUN) ruff format .
	$(RUN) ruff check --fix .

lint: ## ruff rules and formatting
	$(RUN) ruff check .
	$(RUN) ruff format --check .

typecheck: ## mypy --strict
	$(RUN) mypy

arch: ## the dependency-direction gate, stdlib only
	$(RUN) python scripts/check_architecture.py

test:
	$(RUN) pytest

verify: sync lint typecheck arch test
