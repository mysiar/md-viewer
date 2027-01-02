# md-viewer

Simple cross-platform Markdown viewer written in Rust (`eframe/egui` + `egui_commonmark`).

## Features

- Open a Markdown file via dialog, CLI arg, drag & drop, or `Ctrl/Cmd+O`
- Rendered view plus an Edit mode with basic editing (undo/redo, selection, clipboard)
- Edit helpers: bold, italic, code, link, list, heading (applied to the selection)
- Save / Save As / Revert, with confirmation before discarding unsaved changes
- Zoom in / out / reset for the document text
- Recent files list, with configurable limit and option to remember the last folder
- Reload the file from disk (toolbar button or `Ctrl/Cmd+R`)
- Printing (document printed as plain text)
- Keyboard: `Ctrl/Cmd+O` open, `Ctrl/Cmd+S` save, `Ctrl/Cmd+Shift+S` save as,
  `Ctrl/Cmd+E` toggle edit, `Ctrl/Cmd+P` print, `Ctrl/Cmd+R` reload, `Ctrl/Cmd +/-/0` zoom
- Runs on Linux, macOS, and Windows (same codebase)

## Quick start (Linux x64)

```bash
make deps-ubuntu        # system build packages (Ubuntu/Debian)
make install-rust-unix  # Rust via rustup
source "$HOME/.cargo/env"
make build
make run MD=/path/to/file.md
```

## Prerequisites

### 1) Rust toolchain

Install Rust via rustup (Linux/macOS):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Windows (PowerShell, install rustup from https://rustup.rs first) or:

```powershell
winget install Rustlang.Rustup
```

Verify:

```bash
cargo --version
rustc --version
```

### 2) System build dependencies (Linux only)

`eframe` (glutin/winit) needs common X11/Wayland dev packages. On Debian/Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config \
  libxkbcommon-dev libwayland-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
  libgl1-mesa-dev libegl1-mesa-dev \
  libfontconfig1-dev
```

(Other distros: install the equivalent `libxkbcommon`, `wayland`, `X11`, `mesa`, `fontconfig` dev packages. Or run `make deps-ubuntu`.)

macOS: Xcode Command Line Tools (`xcode-select --install`).  
Windows: Visual Studio Build Tools (C++ workload) / MSVC toolchain.

## Build

```bash
cargo build --release
```

or via the Makefile:

```bash
make build      # same as cargo build --release
make check      # cargo check
make clippy     # cargo clippy -D warnings
make test       # cargo test
make fmt        # cargo fmt
make clean      # cargo clean
make ghci       # run the GitHub Actions checks locally (installs typos and cargo-deny if needed)
```

Binary: `target/release/md-viewer` (or `md-viewer.exe` on Windows).

## Run

```bash
# with dialog
cargo run --release

# open a file directly
cargo run --release -- /path/to/file.md
```

With the Makefile:

```bash
make run                          # file dialog
make run MD=/path/to/file.md      # open a file
make run-md MD=/path/to/file.md   # same, explicit target
```

## Cross-platform notes

- The code is platform-agnostic (no OS-specific APIs beyond printing helpers).
- Build natively on each target OS for the most reliable result (Linux/macOS/Windows).
- Cross-compiling GUI apps is possible but needs target toolchains/SDKs; native builds are recommended.
- Printing uses `lp` on Unix and PowerShell on Windows; on other platforms it is disabled.
- Relative image links in documents are resolved against the document's folder.

## Project layout

```
.
├── Cargo.toml / Cargo.lock
├── Makefile                    # convenience targets (deps, build, run, install)
├── build.rs                    # generates the embedded third-party license catalog
├── LICENSE
├── README.md
├── md-viewer.desktop           # Linux desktop entry
├── deny.toml / _typos.toml     # cargo-deny and typos configuration
├── assets/fonts/               # bundled Ubuntu Bold face (for **strong** text)
├── licenses/                   # bundled font license texts
├── vendor/                     # patched egui_commonmark renderer (true bold support)
├── .github/                    # CI, release, audit, typos workflows, dependabot
└── src
    └── main.rs
```

The app shows all bundled license texts in its "Third-Party Library Licenses" window (generated at compile time from `Cargo.lock` and `licenses/`).

### Vendored renderer

`egui_commonmark` is vendored under `vendor/` with a small patch: bold (`**strong**`)
text is rendered with a dedicated `bold` font family (backed by the bundled
`Ubuntu-Bold.ttf`) instead of only a color change, because egui's text system has
no font-weight concept of its own.

## Known limitations / next steps

- Full document is re-rendered each frame (fine for typical Markdown files; `egui_commonmark`'s scrollable mode could be used for very large documents)
- No text search or outline sidebar yet
- Edit helpers are basic (no live syntax highlighting while editing)
- Syntax highlighting inside code blocks is basic (no extra highlighting theme configured)
- Printing sends the raw Markdown text to the printer

## Credits

This application was written by [OpenCode](https://opencode.ai/), an AI coding agent, following prompts given through the command line interface.
