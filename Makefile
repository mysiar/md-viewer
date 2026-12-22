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
	check clippy fmt test clean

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
