# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.2.0] - 2027-01-02

### Added

- Reload button in the toolbar that rereads the current file from disk (same as `Ctrl/Cmd+R`)
- `make ghci` runs the GitHub Actions pull request checks locally

### Fixed

- "Discard" in the unsaved changes dialog now discards the changes and continues instead of reopening the dialog
- A failed reload (e.g. the file was deleted) now keeps the document open and reports the error instead of closing it and showing "Reloaded"

### Security

- Updated `zbus` and `zvariant` (RUSTSEC-2026-0740, RUSTSEC-2026-0741, RUSTSEC-2026-0752)

## [1.1.0] - 2026-12-23

### Added

- Rendered tables now draw column separator lines between columns and an underline below the header row

## [1.0.0] - 2026-12-19

### Added

- Markdown viewing powered by `egui_commonmark` (CommonMark + GFM tables, task lists, footnotes)
- True bold rendering: `egui_commonmark` is vendored with a patch that renders strong text with a bundled Ubuntu Bold face (egui itself has no font-weight support)
- Bare URLs are turned into clickable links; relative images resolve against the document's folder
- Open documents via file dialog, command-line argument, drag & drop, or `Ctrl/Cmd+O`
- Recent files list, with configurable limit and option to remember the last folder
- Rendered view plus an Edit mode with basic editing (undo/redo, selection, clipboard)
- Edit helpers: bold, italic, code, link, list, heading (applied to the selection)
- Save / Save As / Revert, with confirmation before discarding unsaved changes
- Zoom in / out / reset for the document text, `Ctrl/Cmd +/-/0`
- Reload the current document from disk (`Ctrl/Cmd+R`)
- Printing support (document printed as plain text)
- Settings and window state persisted between runs
- Built-in third-party license viewer (generated at compile time from `Cargo.lock`)
- Cross-platform support: Linux, macOS, and Windows
- Makefile with dependency setup, build, run, and install/uninstall targets
- Linux install target: app to `/usr/local/bin` and a desktop entry for the application menu
- GitHub Actions CI (fmt, clippy, build + tests on Linux/macOS/Windows), release, audit, and typos workflows
- Dependabot updates for Cargo dependencies and GitHub Actions
