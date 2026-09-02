# Deployment

This covers producing distributable artifacts from the workspace: release binaries for the CLI
tools, and a bundled installer for the desktop IDE.

## Automated releases

Pushing a `v*` tag (e.g. `v0.2.0`) triggers `.github/workflows/release.yml`, which:

- Builds CLI tool binaries (`cli-binaries` job) on Linux, macOS, and Windows via
  `cargo build --release --workspace`, packages them as `tpt-silicon-cli-<target>.tar.gz`/`.zip`,
  and attaches them to a draft GitHub Release.
- Builds the desktop IDE installer (`desktop-bundle` job) natively on each OS via
  [`tauri-apps/tauri-action`](https://github.com/tauri-apps/tauri-action), producing the same NSIS/
  `.dmg`/`.deb`+AppImage artifacts described below, also attached to the draft release.

Releases are created as **drafts** — review and publish them manually from the GitHub Releases
page once the workflow finishes. `.github/workflows/ci.yml` additionally runs a `desktop-app-smoke`
job on every push/PR that actually launches `cargo tauri dev` headlessly (via `xvfb`) and checks it
stays up, to catch runtime-only startup failures that a plain build can't see.

Everything below is the manual, local equivalent of what that pipeline automates — useful for
building a one-off binary without cutting a release.

## Building release binaries

```sh
cargo build --release --workspace
```

Binaries land in `target/release/`. Crates that produce a binary: `tpt-silica-cli` (binary name
`tpt-silica`), `tpt-silicon-parse`, `tpt-silicon-lint`, `tpt-silicon-fmt`, `tpt-silicon-doc`, `tpt-silicon-synth`, `tpt-silicon-sim`, `tpt-silicon-test`,
`tpt-silicon-place`, `tpt-silicon-drc`, and `tpt-silicon-pkg` (binary name `tpt`). Build a single one with
`cargo build --release -p <crate>`.

## Installing a single tool

```sh
cargo install --path tpt-silica-cli
```

Installs to `~/.cargo/bin` (make sure that's on `PATH`). Use `--force` to reinstall/upgrade after
pulling new changes. Repeat for any other tool crate you want available globally.

## Building the desktop app (Tauri bundle)

The desktop IDE (`tpt-app/`) is a Tauri 2 app: Rust backend in `tpt-silicon-app/src-tauri/`, Vite/React
frontend in `tpt-silicon-app/ui/`.

### Prerequisites

- Node.js/npm, for the frontend build (`tpt-silicon-app/src-tauri/tauri.conf.json`'s
  `beforeBuildCommand` runs `npm run build` in `tpt-silicon-app/ui`).
- The Tauri CLI, matching the `tauri = "2"` dependency in `tpt-silicon-app/src-tauri/Cargo.toml`:
  ```sh
  cargo install tauri-cli --version "^2"
  ```

### Build

```sh
cd tpt-silicon-app/src-tauri
cargo tauri build
```

### Output artifacts

Per `tpt-silicon-app/src-tauri/tauri.conf.json`'s `bundle` config (`targets: "all"`):

| OS | Artifact |
|---|---|
| Windows | NSIS installer (`.exe`), with a language selector; WiX (`.msi`) is disabled |
| macOS | `.app` / `.dmg` (minimum OS version 10.15) |
| Linux | `.deb` (depends on `libwebkit2gtk-4.1-0`, `libgtk-3-0`, `libappindicator3-1`) and AppImage |

**Tauri bundles are built natively on each target OS** — there's no cross-compilation for
installers, so producing all three requires running `cargo tauri build` on Windows, macOS, and
Linux separately. `.github/workflows/release.yml`'s `desktop-bundle` job automates exactly this
via a three-OS matrix; see [Automated releases](#automated-releases) above.

## Choosing a starter template

Deployment is about distributing the tools themselves; if you're looking for how to scaffold a
*project* with them, see [Getting started](getting-started.md).
