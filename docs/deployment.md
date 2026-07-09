# Deployment

This covers producing distributable artifacts from the workspace: release binaries for the CLI
tools, and a bundled installer for the desktop IDE. There is currently no automated release
pipeline — CI (`.github/workflows/ci.yml`) only runs `fmt`/`clippy`/`build`/`test` on
`ubuntu-latest`, with no artifact upload or cross-platform matrix. Everything below is a manual,
local process for now.

## Building release binaries

```sh
cargo build --release --workspace
```

Binaries land in `target/release/`. Crates that produce a binary: `silica-cli` (binary name
`silica`), `tpt-parse`, `tpt-lint`, `tpt-fmt`, `tpt-doc`, `tpt-synth`, `tpt-sim`, `tpt-test`,
`tpt-place`, `tpt-drc`, and `tpt-pkg` (binary name `tpt`). Build a single one with
`cargo build --release -p <crate>`.

## Installing a single tool

```sh
cargo install --path silica-cli
```

Installs to `~/.cargo/bin` (make sure that's on `PATH`). Use `--force` to reinstall/upgrade after
pulling new changes. Repeat for any other tool crate you want available globally.

## Building the desktop app (Tauri bundle)

The desktop IDE (`tpt-app/`) is a Tauri 2 app: Rust backend in `tpt-app/src-tauri/`, Vite/React
frontend in `tpt-app/ui/`.

### Prerequisites

- Node.js/npm, for the frontend build (`tpt-app/src-tauri/tauri.conf.json`'s
  `beforeBuildCommand` runs `cd ../ui && npm run build`).
- The Tauri CLI, matching the `tauri = "2"` dependency in `tpt-app/src-tauri/Cargo.toml`:
  ```sh
  cargo install tauri-cli --version "^2"
  ```

### Build

```sh
cd tpt-app/src-tauri
cargo tauri build
```

### Output artifacts

Per `tpt-app/src-tauri/tauri.conf.json`'s `bundle` config (`targets: "all"`):

| OS | Artifact |
|---|---|
| Windows | NSIS installer (`.exe`), with a language selector; WiX (`.msi`) is disabled |
| macOS | `.app` / `.dmg` (minimum OS version 10.15) |
| Linux | `.deb` (depends on `libwebkit2gtk-4.1-0`, `libgtk-3-0`, `libappindicator3-1`) and AppImage |

**Tauri bundles are built natively on each target OS** — there's no cross-compilation for
installers, so producing all three requires running `cargo tauri build` on Windows, macOS, and
Linux separately. Automating this (e.g. a GitHub Actions release matrix) is not set up yet.

## Choosing a starter template

Deployment is about distributing the tools themselves; if you're looking for how to scaffold a
*project* with them, see [Getting started](getting-started.md).
