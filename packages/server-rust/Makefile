# From the repository root, run make -C packages/server-rust <target>.
JOBS ?= 2
CARGO ?= cargo
export CARGO_TARGET_DIR := $(CURDIR)/target
CARGO_FLAGS := --release --locked -j $(JOBS)
BIN := $(CARGO_TARGET_DIR)/release/podlist-server
.PHONY: build run check contracts test changing compatibility stage

build:
	$(CARGO) build $(CARGO_FLAGS)

run: build
	$(BIN)

contracts:
	node generate.mjs
	../../node_modules/.bin/oxfmt --write migrations.json openapi.json schemas.json

check:
	$(CARGO) fmt --check
	$(CARGO) clippy $(CARGO_FLAGS) --all-targets -- -D warnings

test:
	$(CARGO) test $(CARGO_FLAGS) -- --test-threads=1

# First syncs of both kinds from a server that changes meanwhile. A failure prints its seed.
changing: build
	$(CARGO) build $(CARGO_FLAGS) --manifest-path ../core/Cargo.toml --no-default-features --features sync --example catalogue_import
	node tests/changing.mjs $(CARGO_TARGET_DIR)/release/examples/catalogue_import --runs 5

compatibility: build changing
	node generate.mjs --check
	$(CARGO) test $(CARGO_FLAGS) -- --include-ignored --skip rust_native_through_https_proxy --test-threads=1
	$(CARGO) test $(CARGO_FLAGS) --manifest-path ../core/Cargo.toml --no-default-features --features sync --test conformance_vectors --test sync_vectors
	node tests/compat.mjs
	node tests/chapters.mjs

# Only stage a new artifact. Never replace a running release or switch a service.
stage: build
	test -n "$(DESTDIR)" && test ! -e "$(DESTDIR)/bin/podlist-server"
	install -d "$(DESTDIR)/bin"
	install -m 0755 "$(BIN)" "$(DESTDIR)/bin/podlist-server"
