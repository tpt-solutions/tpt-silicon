# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

TPT Silicon + TPT Silica — an open-source EDA tool suite (Apache 2.0). Two projects in one Cargo workspace:

- **TPT Silica** (`silica-*` crates): HDL that compiles to Verilog-2005 and a native IR.
- **TPT Silicon** (`tpt-*` crates): EDA tools (lint, format, doc, synth, sim, test, place, drc) consuming Verilog and the shared IR.

Source-of-truth design docs: `spec.txt` (Silicon) and `verilog.txt` (Silica). `TODO.md` tracks build progress against them, phase by phase.

## Build and verify

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check   # CI checks formatting
cargo clippy --workspace --all-targets -- -D warnings  # CI denies warnings
```

CI runs in this order: fmt → clippy → build → test. All must pass.

- Run a single crate's tests: `cargo test -p tpt-silicon-synth` (or any crate name).
- Run a single test: `cargo test -p tpt-silicon-synth const_fold::tests::test_name`.
- Always run `cargo fmt --all` before committing.
- `rustfmt.toml`: edition 2021, `max_width = 100`, `use_small_heuristics = "Max"`.
- Workspace clippy: `clippy::all = "warn"` in root `Cargo.toml`; CI promotes to `-D warnings`.

## Workspace layout

See [`AGENTS.md`](AGENTS.md#workspace-layout-27-crates) for the full, kept-up-to-date crate table
(27 tool/library crates plus the `tpt-app` desktop IDE and the `benches` dev-only crate) and the
[key dependency chains](AGENTS.md#key-dependency-chains) between them. Keeping a single source of
truth here avoids the two tables drifting out of sync, as they previously did.

## Entry points

- **`tpt-silica-cli`** (`tpt-silica` binary): the main Silica frontend. Subcommands: `parse`, `check`, `build --backend verilog|tptir`, `new <name> --template counter|fifo|uart|blank`.
- Each `tpt-*` tool crate also has its own `main.rs` binary.
- `tpt-silica build --backend tptir` produces `.tptir` bincode files consumed by `tpt-silicon-synth`/`tpt-silicon-sim`/`tpt-silicon-test`.
- `tpt-silicon-place` takes synthesized `.tptir` and produces a physical layout (with `--layout-out` for GDSII).
- `tpt-silicon-drc` checks a layout against PDK design rules.
- `tpt-app`: `src-tauri/` is the Rust backend, `ui/` is a Vite + React + Tailwind frontend (`npm install`/`npm run dev` inside `tpt-silicon-app/ui`); not yet wired to `tpt-silicon-lint`/an LSP.

## Testing

- **123+ inline tests** across the tool crates using `#[cfg(test)]` modules — no separate `tests/` directories except one integration test.
- **Integration test**: `tpt-silica-verilog/tests/examples.rs` — compiles all three example `.silica` programs end-to-end to Verilog.
- **Benchmarks**: `benches/benches/pipeline.rs` — criterion benchmarks on `examples/*.silica` (counter, fifo, uart_tx). Uses `include_str!` for source. External comparison via `hyperfine` against Yosys/Verilator (not repo dependencies).

## Gotchas

- `tpt-silicon-wave` is a **stub** — `src/lib.rs` has a design note but no implementation. Don't expect it to compile meaningful code.
- `tpt-silicon-sim` has an optional **Cranelift JIT** feature (`--features jit`). Off by default — pulls heavy deps. The interpreter works without it.
- `tpt-silica-tptir` lower is the bridge between Silica's internal IR and the shared TPT IR. Changes to either IR format require updating this crate.
- Benchmarks reference `examples/*.silica` via `include_str!` — moving those files breaks bench compilation.
- `Silica.toml` manifest support is parsed but dependency resolution is deferred (per TODO.md Backlog).
- `tpt-silicon-pdk` uses `LazyLock` for static cell data (Rust edition 2021 — `static` items can't call non-const functions).
- `tpt-silicon-drc` uses `rstar` crate (v0.13) for R-tree spatial indexing — `AABB::from_corners` not `from_min_max`.
- `tpt-silicon-place` and `tpt-silicon-drc` both depend on `tpt-silicon-layout` but are independent of each other.
- `tpt-app` (Phase 5) is a separate Rust/Node toolchain (Tauri 2 + Vite/React) layered on top of the workspace; it is not yet integrated with the lint/format tools it will eventually host.
