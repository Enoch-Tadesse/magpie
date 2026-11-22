SHELL := bash
.SHELLFLAGS := -euo pipefail -c

# Uses ./.sysroot if scripts/setup-sysroot.sh created one.
CARGO := source scripts/env.sh && cargo

.PHONY: build frontend install uninstall package \
	check check-rust check-frontend check-extension check-scripts

build: frontend
	$(CARGO) build --release -p cpy --features tauri/custom-protocol

frontend: node_modules/.package-lock.json
	npx vite build

node_modules/.package-lock.json: package-lock.json
	npm ci
	touch $@

install:
	scripts/install.sh

uninstall:
	scripts/uninstall.sh

# Builds a deb and an rpm in target/release/bundle. tauri.conf.json takes the
# extension with its compiled schemas from target/package.
package: node_modules/.package-lock.json
	rm -rf target/package/extension
	mkdir -p target/package
	cp -r extension target/package/extension
	glib-compile-schemas --strict target/package/extension/schemas
	source scripts/env.sh && npx tauri build

check: check-frontend check-rust check-extension check-scripts

# Tauri reads dist/ at compile time.
check-rust: frontend
	cargo fmt --all --check
	$(CARGO) clippy --workspace --all-targets -- -D warnings
	$(CARGO) test --workspace

check-frontend: node_modules/.package-lock.json
	npx tsc
	npm run lint
	npm test

check-extension: node_modules/.package-lock.json
	npx eslint --config scripts/eslint-extension.config.js extension scripts/set-extension.js
	glib-compile-schemas --strict --dry-run extension/schemas

check-scripts:
	for script in scripts/*.sh; do bash -n "$$script"; done
	! command -v shellcheck >/dev/null || shellcheck -x -P SCRIPTDIR scripts/*.sh
	! command -v desktop-file-validate >/dev/null || \
		desktop-file-validate data/app.cpy.Cpy.desktop data/autostart/app.cpy.Cpy.desktop
