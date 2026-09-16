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
| `tpt-silica-parse` | Lexer (logos) + recursive-descent parser → AST |
| `tpt-silica-typecheck` | Bidirectional type checker |
| `tpt-silica-ir` | Typed flattened IR (signals/instances/processes) |
| `tpt-silica-verilog` | IR → Verilog-2005 codegen |
| `tpt-silica-tptir` | Silica IR → TPT IR (shared interchange format) |
| `tpt-silica-cli` | Unified binary: `tpt-silica parse|check|build` |

**Silicon tools** (consume Verilog/TPT IR):

| Crate | Role |
|---|---|
| `tpt-silicon-parse` | Verilog/SystemVerilog subset parser |
| `tpt-silicon-ir` | Shared TPT IR types + bincode serialization |
| `tpt-silicon-lint` | Lint rule engine (50 rules, `--json` output) |
| `tpt-silicon-fmt` | Verilog formatter (`--check`/`--write`, `install-git-hook`) |
| `tpt-silicon-doc` | Documentation generator (Markdown) |
| `tpt-silicon-synth` | RTL → netlist: elaboration, const-fold, bool-simplify, tech-map (sky130) |
| `tpt-silicon-sim` | Event-driven 4-state interpreter (0/1/X/Z), VCD output |
| `tpt-silicon-test` | Testbench generation + toggle-coverage tracking |
| `tpt-silicon-wave` | Waveform viewer (stub — Tauri/WebGPU deferred) |
| `tpt-silicon-pdk` | SkyWater 130nm PDK data (cell library, design rules, layer map) |
| `tpt-silicon-layout` | Physical layout model (silicon + PCB primitives: geometry, placement, routing, GDSII I/O, stackup, traces/vias/pads/pours) |
| `tpt-silicon-pcb` | PCB stackup engine, IPC-7351 footprint library, parametric 2-pin/SOT footprints |
| `tpt-silicon-cam` | Manufacturing exporters: Gerber (RS-274X), Excellon drill, BOM/CPL CSV, zip packaging, `ManufacturingExporter` trait |
| `tpt-silicon-place` | Placement & routing engine (floorplan, global/local place, CTS, power grid) |
| `tpt-silicon-drc` | Design rule checker (R-tree spatial index, width/spacing/enclosure/antenna/density, LVS) |
| `tpt-silicon-plugin` | Plugin system: `Pass`/`PlacePass`/`LintRule` traits, `PluginRegistry`, built-in specialized optimizers |
| `tpt-silicon-ai` | Optional AI integration: `AIProvider` trait, Ollama/OpenAI/OpenRouter/Anthropic/MCP clients |
| `benches` | Criterion benchmarks for synth/sim on example designs |
| `tpt-silicon-dft` | DFT insertion (mux-D scan on elaborated IR, bit-blasted vector registers) + good-machine scan pattern generation via tpt-silicon-sim; emits the tpt-ate handoff JSON |
| `tpt-silicon-interposer` | RFC-001 §7 interposer/chiplet layout model, validation, JSON I/O (placement reference for tpt-ate-assembly) |
| `tpt-silicon-mfg-schema` | RFC-002 §4 outcome schema (OutcomeReport/ManufacturingTrack/ConsentScope + RFC-003 TestOutcome) — the portfolio-shared types |

## Key dependency chains

```
tpt-silica-parse → tpt-silica-typecheck → tpt-silica-ir → tpt-silica-verilog
                                                tpt-silica-tptir → tpt-silicon-ir → tpt-silicon-synth → tpt-silicon-sim → tpt-silicon-test
                                                                          ↓
                                                                tpt-silicon-pdk → tpt-silicon-layout → tpt-silicon-place → tpt-silicon-drc
                                                                          ↓
                                                                    tpt-silicon-plugin (Pass/PlacePass traits, specialized optimizers)
```

`tpt-silicon-synth` is the central hub — it depends on `tpt-silicon-ir` and `tpt-silicon-plugin`, and feeds `tpt-silicon-sim` and `tpt-silicon-test`.
`tpt-silicon-place` depends on `tpt-silicon-plugin` for extensible placement passes.
`tpt-silicon-plugin` depends on `tpt-silicon-ir`, `tpt-silicon-pdk`, and `tpt-silicon-layout` for the trait definitions and built-in passes.
`tpt-silicon-pdk` is a pure-data crate (no internal deps) consumed by `tpt-silicon-layout`, `tpt-silicon-place`, `tpt-silicon-drc`, and `tpt-silicon-plugin`.
`tpt-silicon-layout` defines the physical layout model shared between `tpt-silicon-place`, `tpt-silicon-drc`, and `tpt-silicon-plugin`.

`tpt-silicon-ai` is **optional** and feature-gated. Enable per-crate via `features = ["ai"]` or per-provider via `features = ["ollama"]` / `features = ["openai"]` / etc. All tools work without it.

## Entry points

- **`tpt-silica-cli`** (`tpt-silica` binary): the main Silica frontend. Subcommands: `parse`, `check`, `build --backend verilog|tptir`.
- Each `tpt-*` tool crate also has its own `main.rs` binary.
- `tpt-silica build --backend tptir` produces `.tptir` bincode files consumed by `tpt-silicon-synth`/`tpt-silicon-sim`/`tpt-silicon-test`.
- `tpt-silicon-place` takes synthesized `.tptir` and produces a physical layout (with `--layout-out` for GDSII).
- `tpt-silicon-drc` checks a layout against PDK design rules.

## Testing

- **123 inline tests** across 18 files using `#[cfg(test)]` modules — no separate `tests/` directories except one integration test.
- **Integration test**: `tpt-silica-verilog/tests/examples.rs` — compiles all three example `.silica` programs end-to-end to Verilog.
- **Benchmarks**: `benches/benches/pipeline.rs` — criterion benchmarks on `examples/*.silica` (counter, fifo, uart_tx). Uses `include_str!` for source. External comparison via `hyperfine` against Yosys/Verilator (not repo dependencies).
- Run a single crate's tests: `cargo test -p tpt-silicon-synth` (or any crate name).
- Run a single test: `cargo test -p tpt-silicon-synth const_fold::tests::test_name`.

## Formatting and linting

- `rustfmt.toml`: edition 2021, `max_width = 100`, `use_small_heuristics = "Max"`.
- Workspace clippy: `clippy::all = "warn"` in `Cargo.toml`. CI promotes to `-D warnings`.
- Always run `cargo fmt --all` before committing.

## Gotchas

- `tpt-silicon-wave` is a **stub** — `src/lib.rs` has a design note but no implementation. Don't expect it to compile meaningful code.
- `tpt-silicon-sim` has an optional **Cranelift JIT** feature (`--features jit`). Off by default — pulls heavy deps. The interpreter works without it.
- `tpt-silica-tptir` lower is the bridge between Silica's internal IR and the shared TPT IR. Changes to either IR format require updating this crate.
- Benchmarks reference `examples/*.silica` via `include_str!` — moving those files breaks bench compilation.
- `Silica.toml` manifest support is parsed but dependency resolution is deferred (per TODO.md Backlog).
- `tpt-silicon-pdk` uses `LazyLock` for static cell data (Rust edition 2021 — `static` items can't call non-const functions).
- `tpt-silicon-drc` uses `rstar` crate (v0.13) for R-tree spatial indexing — `AABB::from_corners` not `from_min_max`.
- `tpt-silicon-place` and `tpt-silicon-drc` both depend on `tpt-silicon-layout` but are independent of each other.
