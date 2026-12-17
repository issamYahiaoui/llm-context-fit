# One entry point for humans and CI. Needs: Rust stable, uv, Node 22 + pnpm.
PY := bindings/python
NODE := bindings/node
UV := cd $(PY) && uv run --no-sync
export PYO3_PYTHON := $(CURDIR)/$(PY)/.venv/bin/python

.PHONY: dev cli python node test test-rust test-features test-python test-node lint typecheck vectors \
	bench stats stats-check demo walkthrough wasm wasm-test test-wasm site playground-test docker clean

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
	cargo test --release -p tailor-core -p tailor-cli -p llm-context-fit-wasm

test-features: ## Core and CLI tests with each encoding left out (the smaller builds)
	cargo test --release -q -p tailor-core -p tailor-cli --no-default-features
	cargo test --release -q -p tailor-core -p tailor-cli --no-default-features --features o200k
	cargo test --release -q -p tailor-core -p tailor-cli --no-default-features --features cl100k
	cargo clippy -p tailor-core -p tailor-cli --no-default-features --all-targets -- -D warnings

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

WASM_OUT := target/site-wasm

wasm: ## Build the WebAssembly core the playground runs (needs wasm-bindgen-cli)
	# Keep the target_features section wasm-bindgen reads; it strips the output itself.
	CARGO_PROFILE_RELEASE_STRIP=false cargo build --release -p llm-context-fit-wasm --target wasm32-unknown-unknown
	wasm-bindgen --target web --no-typescript --out-dir $(WASM_OUT) \
		target/wasm32-unknown-unknown/release/llm_context_fit_wasm.wasm

WASM_TEST_OUT := target/wasm-test

wasm-test: ## The same WebAssembly build with exact o200k counts, for the shared vectors
	CARGO_PROFILE_RELEASE_STRIP=false cargo build --release -p llm-context-fit-wasm \
		--target wasm32-unknown-unknown --features o200k
	wasm-bindgen --target web --no-typescript --out-dir $(WASM_TEST_OUT) \
		target/wasm32-unknown-unknown/release/llm_context_fit_wasm.wasm

test-wasm: wasm-test ## Shared vectors under Node through the WebAssembly build
	node --test bindings/wasm/test/*.test.mjs

site: wasm ## Build the static site and the playground into site/dist
	python3 scripts/build_site.py

playground-test: site ## Drive the playground in a browser (BASE_URL tests a deployed site)
	cd site && pnpm install --frozen-lockfile && pnpm exec playwright test

docker:
	docker build -t llm-context-fit .

clean:
	cargo clean
	rm -rf $(NODE)/dist $(NODE)/native/*.node site/dist site/node_modules site/test-results
