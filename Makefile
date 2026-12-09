# Shape Setter plugin protocol. Needs only Rust (rust-toolchain.toml).
SHELL := /bin/bash
CARGO ?= cargo

.DEFAULT_GOAL := help
.PHONY: help check fmt lint test schemas schemas/check

help: ## List targets
	@grep -E '^[a-zA-Z/_-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-16s %s\n", $$1, $$2}'

check: lint test schemas/check ## Everything CI runs

fmt: ## Format the code
	$(CARGO) fmt --all

lint: ## rustfmt check and clippy with warnings as errors
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --quiet -- -D warnings

test: ## Tests, including conformance against the example plugin
	$(CARGO) test --workspace --quiet

schemas: ## Regenerate schemas/ from the Rust types
	$(CARGO) run --quiet -p shapesetter-protocol --bin shapesetter-protocol-schemas

schemas/check: ## Fail when schemas/ is out of date
	$(CARGO) run --quiet -p shapesetter-protocol --bin shapesetter-protocol-schemas -- --check
