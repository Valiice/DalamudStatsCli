# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

A Rust CLI tool that fetches and displays download statistics for Dalamud plugins from a custom plugin repository (Valiice/DalamudPluginRepo). It pulls `repo.json` from GitHub, parses plugin metadata, and renders a formatted table to the terminal.

## Build & Run

```bash
cargo build              # Debug build
cargo build --release    # Release build
cargo run                # Build and run (requires internet access to fetch repo.json)
cargo test               # Run tests (none currently)
cargo clippy             # Lint
cargo fmt --check        # Check formatting
```

## Architecture

Single-file application (`src/main.rs`) with no modules. The flow is:

1. Fetch JSON from `https://raw.githubusercontent.com/Valiice/DalamudPluginRepo/master/repo.json`
2. Deserialize into `Vec<Plugin>` using serde (fields use `PascalCase` rename)
3. Build a `comfy-table` with colored headers and a totals row
4. Print to stdout

Uses `reqwest::blocking` (synchronous HTTP) — no async runtime.

## Key Dependencies

- **reqwest** (blocking + json features) — HTTP client
- **serde/serde_json** — JSON deserialization
- **chrono** — Unix timestamp to human-readable date conversion
- **comfy-table** — Terminal table rendering

## CI/CD

GitHub Actions workflow (`.github/workflows/release.yml`) builds release binaries for Linux, Windows, and macOS on published releases. Uses `softprops/action-gh-release` for asset uploads.

## Rust Edition

Uses Rust **2024 edition** — requires a recent nightly or stable toolchain that supports it.
