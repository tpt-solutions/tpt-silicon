# tpt-silicon-app

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The workspace member for the TPT Silicon unified desktop IDE. The crate itself is a documented
shell — the actual Tauri backend lives in the sibling [`tpt-silicon-app-tauri`](src-tauri)
crate, with the React/Monaco front end in [`ui/`](ui).

## What it implements

- Library target `tpt_silicon_app` whose module docs designate the workspace slot for the
  Tauri-based IDE and point to `src-tauri/` for the implementation.
- An intentionally empty `[dependencies]` table — this crate carries no code of its own yet.

## Installation

Workspace-internal and not published to crates.io. It builds as part of the workspace:

```sh
cargo build -p tpt-silicon-app
```

To run the IDE itself, see the backend crate: `tpt-silicon-app/src-tauri` (Tauri shell, started
via the Tauri CLI, which launches the Vite dev server for `ui/` per `tauri.conf.json`).

## Usage

Nothing to call from Rust yet. The desktop application entry point is
`tpt-silicon-app/src-tauri` (`tpt-silicon-app-tauri`), which hosts the Silica frontend and the
Silicon toolchain (lint, synth, sim, place, drc, si-pi, smp) behind the GUI.

## Position in tpt-silicon

`tpt-silicon-app` is the front-end counterpart to the headless tool crates: where `tpt-silica-cli`
and the per-tool binaries expose the pipeline on the command line, this crate reserves the
workspace slot for the unified desktop IDE that drives the same crates in process. The IDE
implementation is split between the Tauri backend (`src-tauri/`) and the TypeScript UI (`ui/`).

## Scope and limitations

- Documented scope is a placeholder: "this crate serves as the workspace member for the
  Tauri-based IDE; the actual Tauri backend lives in `src-tauri/`" (module docs).
- No library API, binaries, or dependencies yet.

## Testing

No tests — the crate compiles an empty library. It is covered by the workspace CI gates
(fmt → clippy → build → test) via `cargo build --workspace` / `cargo test --workspace`.

## License

Apache-2.0 — see `LICENSE` in the repository root.
