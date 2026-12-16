# Every check lives here. CI and the pre-commit hooks call these targets, so a
# command only ever changes in one place.

.PHONY: help setup check fmt fmt-check lint typecheck test doc deny unused-deps

help: ## Show this help
	@awk -F ':.*## ' '/^[a-z-]+:.*## / {printf "%-12s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install the extra cargo tools and the git hooks
	cargo install --locked cargo-deny cargo-hack cargo-machete cargo-nextest
	pre-commit install

check: fmt-check lint typecheck test doc deny unused-deps ## Run everything CI runs

fmt: ## Format the code
	cargo fmt

fmt-check: ## Check formatting without changing files
	cargo fmt --check

lint: ## Clippy, with warnings as errors
	cargo clippy --locked --all-targets --all-features -- -D warnings

typecheck: ## Type-check every combination of features
	cargo hack check --locked --feature-powerset

test: ## Run the tests
	cargo nextest run --locked --all-features

doc: ## Build the docs, with broken links as errors
	RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features

deny: ## Check dependencies for advisories, licenses, bans and sources
	cargo deny --all-features check --hide-inclusion-graph

unused-deps: ## Find dependencies that nothing uses
	cargo machete
