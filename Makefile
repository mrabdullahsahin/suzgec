# Shortcuts for the commands in CONTRIBUTING.md. Run `make` to list them.
# Works with the make that ships with macOS (3.81).

.DEFAULT_GOAL := help
.PHONY: help install dev build check lint test e2e notices site version clean

help: ## List the commands
	@awk -F ':.*## ' '/^[a-z0-9]+:.*## / { printf "  make %-10s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

node_modules: package.json package-lock.json
	npm ci
	@touch node_modules

install: node_modules ## Install the npm packages

dev: node_modules ## Run the app with live reload
	npm run dev

build: node_modules ## Create the installers for this system
	npm run build

check: lint test ## Run the checks of CI, except the end-to-end tests

# Tauri looks for dist/ while it is compiled, so the interface has to be built first.
lint: node_modules ## Check types and common mistakes
	npm run check
	npm run build:ui
	cargo clippy --workspace --all-targets --locked -- -D warnings

test: node_modules ## Run the tests
	npm test
	npm run test:scripts
	npm run build:ui
	cargo test --workspace --locked --features tauri/custom-protocol

e2e: node_modules ## Drive the built app (Linux)
	npm run build:ui
	cargo build -p suzgec --locked --features tauri/custom-protocol
	scripts/headless.sh npm run test:e2e

notices: node_modules ## Update THIRD_PARTY_NOTICES.md after changing dependencies
	@command -v cargo-about >/dev/null || cargo install cargo-about --locked --features cli
	npm run notices

site: ## Build the website into site/dist
	node site/build.mjs

version: ## Set the version: make version V=1.1.0
	node scripts/version.mjs set "$(V)"
	cargo update --workspace
	@echo "Now update CHANGELOG.md and commit."

clean: ## Delete build output and installed packages
	rm -rf dist site/dist e2e/output node_modules target
