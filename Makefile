# lanbeam — developer and packaging helpers.

BIN      := lanbeam
PREFIX   ?= /usr/local
DESTDIR  ?=
CARGO    ?= cargo

.PHONY: all build release test fmt lint clean install uninstall dist

all: build

## build: debug binary
build:
	$(CARGO) build

## release: optimized release binary (lto, strip, panic=abort)
release:
	$(CARGO) build --release

## test: run the test suite
test:
	$(CARGO) test

## fmt: check formatting
fmt:
	$(CARGO) fmt --all -- --check

## lint: run clippy with warnings denied
lint:
	$(CARGO) clippy --all-targets -- -D warnings

## install: install the release binary (honours PREFIX and DESTDIR)
install: release
	install -Dm0755 target/release/$(BIN) $(DESTDIR)$(PREFIX)/bin/$(BIN)

## uninstall: remove the installed binary
uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/$(BIN)

## clean: remove build artifacts
clean:
	$(CARGO) clean

.DEFAULT_GOAL := build
