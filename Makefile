# One entry point for humans and CI. Needs: Rust stable, uv, Node 22 + pnpm.
PY := bindings/python
NODE := bindings/node
UV := cd $(PY) && uv run --no-sync
export PYO3_PYTHON := $(CURDIR)/$(PY)/.venv/bin/python

.PHONY: dev cli python node test test-rust test-python test-node lint typecheck vectors \
	bench stats stats-check demo walkthrough site docker clean

dev: cli python node ## Build the CLI and both bindings

cli:
	cargo build --release -p tailor-cli

python:
	cd $(PY) && uv sync --no-install-project
	$(UV) maturin develop --release --quiet

node:
	cd $(NODE) && pnpm install --frozen-lockfile && pnpm run build

test: test-rust test-python test-node ## Every test suite

test-rust:
	cargo test --release -p tailor-core -p tailor-cli

test-python: python
	$(UV) pytest

test-node: node
	cd $(NODE) && pnpm test

lint: python ## Formatting and lints, all languages
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	$(UV) ruff check . ../../bench ../../examples ../../scripts ../../tests/vectors
	$(UV) ruff format --check . ../../bench ../../examples ../../scripts ../../tests/vectors
	cd $(NODE) && pnpm install --frozen-lockfile && pnpm run lint

typecheck: python node ## Type checks, all languages
	cargo check --workspace --all-targets
	$(UV) pyright
	cd $(NODE) && pnpm run typecheck

vectors: ## Rewrite the expected output of the shared test vectors (review the diff)
	python3 tests/vectors/generate_inputs.py
	BLESS=1 cargo test -p tailor-core --test vectors

bench: python ## Time per fit at 1k messages; writes bench/results/bench.json
	cd $(PY) && PYTHONPATH=../../bench uv run --no-sync python ../../bench/run.py

stats: python ## Regenerate the "By the numbers" table in the README
	$(UV) python ../../scripts/stats.py

stats-check: python ## Fail if the README table is out of date
	$(UV) python ../../scripts/stats.py --check

demo: cli ## Regenerate assets/demo.gif and assets/demo.png
	PATH=$(CURDIR)/target/release:$$PATH vhs demo/demo.tape

walkthrough: cli python node ## Regenerate docs/walkthrough.mp4
	PATH=$(CURDIR)/target/release:$(CURDIR)/$(PY)/.venv/bin:$$PATH vhs demo/walkthrough.tape

site: ## Build the static site into site/dist
	python3 scripts/build_site.py

docker:
	docker build -t llm-context-fit .

clean:
	cargo clean
	rm -rf $(NODE)/dist $(NODE)/native/*.node site/dist
