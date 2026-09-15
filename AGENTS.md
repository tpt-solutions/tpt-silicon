# AGENTS.md

## What this is

TPT Silicon + TPT Silica — an open-source EDA tool suite (Apache 2.0). Two projects in one Cargo workspace:

- **TPT Silica** (`silica-*` crates): HDL that compiles to Verilog-2005 and a native IR.
- **TPT Silicon** (`tpt-*` crates): EDA tools (lint, format, doc, synth, sim, test, place, drc) consuming Verilog and the shared IR.

Source-of-truth design docs: `spec.txt` (Silicon) and `verilog.txt` (Silica). `TODO.md` tracks build progress.

## Build and verify

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check   # CI checks formatting
cargo clippy --workspace --all-targets -- -D warnings  # CI denies warnings
```

CI runs in this order: fmt → clippy → build → test. All must pass.

## Workspace layout (30 crates)

**Silica frontend** (built first — produces Verilog + TPT IR consumed by Silicon tools):

| Crate | Role |
|---|---|
| `silica-parse` | Lexer (logos) + recursive-descent parser → AST |
| `silica-typecheck` | Bidirectional type checker |
| `silica-ir` | Typed flattened IR (signals/instances/processes) |
| `silica-verilog` | IR → Verilog-2005 codegen |
| `silica-tptir` | Silica IR → TPT IR (shared interchange format) |
| `silica-cli` | Unified binary: `silica parse|check|build` |

**Silicon tools** (consume Verilog/TPT IR):

| Crate | Role |
|---|---|
| `tpt-parse` | Verilog/SystemVerilog subset parser |
| `tpt-ir` | Shared TPT IR types + bincode serialization |
| `tpt-lint` | Lint rule engine (50 rules, `--json` output) |
| `tpt-fmt` | Verilog formatter (`--check`/`--write`, `install-git-hook`) |
| `tpt-doc` | Documentation generator (Markdown) |
| `tpt-synth` | RTL → netlist: elaboration, const-fold, bool-simplify, tech-map (sky130) |
| `tpt-sim` | Event-driven 4-state interpreter (0/1/X/Z), VCD output |
| `tpt-test` | Testbench generation + toggle-coverage tracking |
| `tpt-wave` | Waveform viewer (stub — Tauri/WebGPU deferred) |
| `tpt-pdk` | SkyWater 130nm PDK data (cell library, design rules, layer map) |
| `tpt-layout` | Physical layout model (geometry, placement, routing, GDSII I/O) |
| `tpt-place` | Placement & routing engine (floorplan, global/local place, CTS, power grid) |
| `tpt-drc` | Design rule checker (R-tree spatial index, width/spacing/enclosure/antenna/density, LVS) |
| `tpt-plugin` | Plugin system: `Pass`/`PlacePass`/`LintRule` traits, `PluginRegistry`, built-in specialized optimizers |
| `tpt-dft` | DFT insertion (mux-D scan on elaborated IR, bit-blasted vector registers) + good-machine scan pattern generation via tpt-sim; emits the tpt-ate handoff JSON |
| `tpt-interposer` | RFC-001 §7 interposer/chiplet layout model, validation, JSON I/O (placement reference for tpt-ate-assembly) |
| `tpt-mfg-schema` | RFC-002 §4 outcome schema (OutcomeReport/ManufacturingTrack/ConsentScope + RFC-003 TestOutcome) — the portfolio-shared types |
| `tpt-ai` | Optional AI integration: `AIProvider` trait, Ollama/OpenAI/OpenRouter/Anthropic/MCP clients |
| `benches` | Criterion benchmarks for synth/sim on example designs |

## Key dependency chains

```
silica-parse → silica-typecheck → silica-ir → silica-verilog
                                                silica-tptir → tpt-ir → tpt-synth → tpt-sim → tpt-test
                                                                          ↓
                                                                tpt-pdk → tpt-layout → tpt-place → tpt-drc
                                                                          ↓
                                                                    tpt-plugin (Pass/PlacePass traits, specialized optimizers)
```

`tpt-synth` is the central hub — it depends on `tpt-ir` and `tpt-plugin`, and feeds `tpt-sim` and `tpt-test`.
`tpt-place` depends on `tpt-plugin` for extensible placement passes.
`tpt-plugin` depends on `tpt-ir`, `tpt-pdk`, and `tpt-layout` for the trait definitions and built-in passes.
`tpt-pdk` is a pure-data crate (no internal deps) consumed by `tpt-layout`, `tpt-place`, `tpt-drc`, and `tpt-plugin`.
`tpt-layout` defines the physical layout model shared between `tpt-place`, `tpt-drc`, and `tpt-plugin`.

`tpt-ai` is **optional** and feature-gated. Enable per-crate via `features = ["ai"]` or per-provider via `features = ["ollama"]` / `features = ["openai"]` / etc. All tools work without it.

## Entry points

- **`silica-cli`** (`silica` binary): the main Silica frontend. Subcommands: `parse`, `check`, `build --backend verilog|tptir`.
- Each `tpt-*` tool crate also has its own `main.rs` binary.
- `silica build --backend tptir` produces `.tptir` bincode files consumed by `tpt-synth`/`tpt-sim`/`tpt-test`.
- `tpt-place` takes synthesized `.tptir` and produces a physical layout (with `--layout-out` for GDSII).
- `tpt-drc` checks a layout against PDK design rules.

## Testing

- **123 inline tests** across 18 files using `#[cfg(test)]` modules — no separate `tests/` directories except one integration test.
- **Integration test**: `silica-verilog/tests/examples.rs` — compiles all three example `.silica` programs end-to-end to Verilog.
- **Benchmarks**: `benches/benches/pipeline.rs` — criterion benchmarks on `examples/*.silica` (counter, fifo, uart_tx). Uses `include_str!` for source. External comparison via `hyperfine` against Yosys/Verilator (not repo dependencies).
- Run a single crate's tests: `cargo test -p tpt-synth` (or any crate name).
- Run a single test: `cargo test -p tpt-synth const_fold::tests::test_name`.

## Formatting and linting

- `rustfmt.toml`: edition 2021, `max_width = 100`, `use_small_heuristics = "Max"`.
- Workspace clippy: `clippy::all = "warn"` in `Cargo.toml`. CI promotes to `-D warnings`.
- Always run `cargo fmt --all` before committing.

## Gotchas

- `tpt-wave` is a **stub** — `src/lib.rs` has a design note but no implementation. Don't expect it to compile meaningful code.
- `tpt-sim` has an optional **Cranelift JIT** feature (`--features jit`). Off by default — pulls heavy deps. The interpreter works without it.
- `silica-tptir` lower is the bridge between Silica's internal IR and the shared TPT IR. Changes to either IR format require updating this crate.
- Benchmarks reference `examples/*.silica` via `include_str!` — moving those files breaks bench compilation.
- `Silica.toml` manifest support is parsed but dependency resolution is deferred (per TODO.md Backlog).
- `tpt-pdk` uses `LazyLock` for static cell data (Rust edition 2021 — `static` items can't call non-const functions).
- `tpt-drc` uses `rstar` crate (v0.13) for R-tree spatial indexing — `AABB::from_corners` not `from_min_max`.
- `tpt-place` and `tpt-drc` both depend on `tpt-layout` but are independent of each other.
