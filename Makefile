# md-viewer Makefile
# Cross-platform Rust Markdown viewer (Linux / macOS / Windows)
#
# Typical Linux setup:
#   make deps-ubuntu
#   make install-rust-unix
#   # then restart shell or: . "$HOME/.cargo/env"
#   make build
#   make run MD=/path/to/file.md
#   sudo make install     # optional: system-wide install + desktop entry

SHELL := /bin/bash
MD ?=
CARGO ?= cargo
PREFIX ?= /usr/local
SUDO ?= sudo
BINDIR := $(PREFIX)/bin
APPDIR := $(PREFIX)/share/applications
UNAME_S := $(shell uname -s 2>/dev/null || echo Windows)
ifeq ($(OS),Windows_NT)
UNAME_S := Windows
endif

.PHONY: help \
	install-rust-unix install-rust-windows \
	deps-ubuntu \
	build release run run-md run-linux run-macos run-windows \
	install uninstall \
	check clippy fmt test clean \
	ghci ghci-tools ghci-tool-typos ghci-tool-deny ghci-typos ghci-audit ghci-snapshot ghci-lint ghci-test

help:
	@echo "Targets:"
	@echo "  install-rust-unix      Install Rust via rustup (Linux/macOS)"
	@echo "  install-rust-windows   Install Rust via winget (Windows PowerShell)"
	@echo "  deps-ubuntu            Install Linux build deps (Ubuntu/Debian)"
	@echo "  build                  Build release binary"
	@echo "  run                    Run with no file (file dialog)"
	@echo "  run-md                 Run with a file: make run-md MD=/path/to/file.md"
	@echo "  run-linux              Run on Linux. Use: make run-linux MD=/path/to/file.md"
	@echo "  run-macos              Run on macOS. Use: make run-macos MD=/path/to/file.md"
	@echo "  run-windows            Run on Windows (PowerShell). Use: make run-windows MD=C:\\path\\file.md"
	@echo "  install                Install to $(PREFIX) (binary, desktop entry) - Linux, uses sudo"
	@echo "  uninstall              Remove installed files from $(PREFIX) - Linux, uses sudo"
	@echo "  check                  Cargo check"
	@echo "  clippy                 Cargo clippy with -D warnings"
	@echo "  fmt                    Format code"
	@echo "  test                   Run tests"
	@echo "  clean                  Remove build artifacts"
	@echo "  ghci-tools             Install the tools used by ghci (ghci does it as well)"
	@echo "  ghci                   Run the GitHub Actions pull request checks locally"
	@echo "  ghci-typos             Only the typos check"
	@echo "  ghci-audit             Only the cargo-deny check"
	@echo "  ghci-lint              Only the format and clippy checks"
	@echo "  ghci-test              Only the release build and tests"

# --- Rust toolchain ---

install-rust-unix:
	curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
	@echo ""
	@echo "Rust installed. Run: source \"$$HOME/.cargo/env\""

install-rust-windows:
	powershell -NoProfile -Command "winget install Rustlang.Rustup"

# --- System dependencies ---

deps-ubuntu:
	sudo apt-get update
	sudo apt-get install -y \
		build-essential \
		pkg-config \
		libxkbcommon-dev \
		libwayland-dev \
		libx11-dev \
		libxcursor-dev \
		libxrandr-dev \
		libxi-dev \
		libgl1-mesa-dev \
		libegl1-mesa-dev \
		libfontconfig1-dev

# --- Build / run ---

build:
	$(CARGO) build --release

release: build

check:
	$(CARGO) check

clippy:
	$(CARGO) clippy --all-targets --locked -- -D warnings

fmt:
	$(CARGO) fmt

test:
	$(CARGO) test

run:
	$(CARGO) run --release

run-md:
	@if [ -n "$(MD)" ]; then \
		$(CARGO) run --release -- "$(MD)"; \
	else \
		$(CARGO) run --release; \
	fi

run-linux:
	@if [ -n "$(MD)" ]; then \
		$(CARGO) run --release -- "$(MD)"; \
	else \
		$(CARGO) run --release; \
	fi

run-macos:
	@if [ -n "$(MD)" ]; then \
		$(CARGO) run --release -- "$(MD)"; \
	else \
		$(CARGO) run --release; \
	fi

run-windows:
	powershell -NoProfile -Command "if ('$(MD)' -ne '') { cargo run --release -- '$(MD)' } else { cargo run --release }"

# --- Local GitHub Actions checks ---
#
# Keep in sync with .github/workflows (ci.yml, audit.yml, typos.yml).
# Lint and tests run on a copy of the tracked files, including uncommitted changes,
# so files that are missing from git fail here just like they do on GitHub.
# New files have to be added with "git add" first.

TYPOS_VERSION := 1.53.0
CARGO_DENY_VERSION := 0.22.2
GHCI_DIR := $(CURDIR)/target/ghci
GHCI_CARGO = cd "$(GHCI_DIR)/src" && CARGO_TARGET_DIR="$(GHCI_DIR)/target" $(CARGO)

# Installs the tools that are missing or have another version than on GitHub
ghci-tools: ghci-tool-typos ghci-tool-deny

ghci-tool-typos:
	@[ "$$(typos --version 2>/dev/null)" = "typos-cli $(TYPOS_VERSION)" ] || \
		$(CARGO) install --locked typos-cli --version $(TYPOS_VERSION)

ghci-tool-deny:
	@[ "$$(cargo-deny --version 2>/dev/null)" = "cargo-deny $(CARGO_DENY_VERSION)" ] || \
		$(CARGO) install --locked cargo-deny --version $(CARGO_DENY_VERSION)

# Runs every check even if one fails, then reports failure
ghci:
	@$(MAKE) --no-print-directory -k ghci-typos ghci-audit ghci-lint ghci-test
	@echo "All GitHub Actions checks passed."

ghci-typos: ghci-tool-typos
	typos

ghci-audit: ghci-tool-deny
	$(CARGO) deny --log-level warn --all-features check

ghci-snapshot:
	@rm -rf "$(GHCI_DIR)/src" && mkdir -p "$(GHCI_DIR)/src"
	@set -o pipefail; ref=$$(git stash create) && \
		git archive "$${ref:-HEAD}" | tar -xmf - -C "$(GHCI_DIR)/src"

ghci-lint: ghci-snapshot
	$(GHCI_CARGO) fmt --all -- --check
	$(GHCI_CARGO) clippy --all-targets --locked -- -D warnings

ghci-test: ghci-snapshot
	$(GHCI_CARGO) build --release --locked
	$(GHCI_CARGO) test --locked

# --- System install (Linux) ---

install: build
	$(SUDO) install -d "$(BINDIR)" "$(APPDIR)"
	$(SUDO) install -m 755 target/release/md-viewer "$(BINDIR)/md-viewer"
	$(SUDO) install -m 644 md-viewer.desktop "$(APPDIR)/md-viewer.desktop"
	@echo "Installed. Launch 'md-viewer' or use the Markdown Viewer entry in the application menu."

uninstall:
	$(SUDO) rm -f "$(BINDIR)/md-viewer" "$(APPDIR)/md-viewer.desktop"

clean:
	$(CARGO) clean
