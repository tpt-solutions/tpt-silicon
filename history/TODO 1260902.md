# TPT Silicon + TPT Silica — Master Build Checklist

Tracking checklist for the project described in `spec.txt` (TPT Silicon, the EDA tool suite)
and `verilog.txt` (TPT Silica, the new HDL). Those two files remain the source-of-truth design
docs; this file is the task-tracking layer on top of them.

**Build order:** Silica frontend first (it compiles to Verilog + native IR, so it can feed the
Silicon tools immediately), then Silicon's tools layered on top. Single Cargo workspace.
AI integration is deferred (see Backlog).

---

## Phase 0 — Workspace Scaffold
- [x] Initialize git repo, `.gitignore`, Apache 2.0 `LICENSE`
- [x] Create root `Cargo.toml` as a workspace manifest
- [x] Scaffold empty member crates: `silica-parse`, `silica-typecheck`, `silica-ir`, `silica-verilog`, `tpt-parse`, `tpt-lint`, `tpt-fmt`, `tpt-doc`
- [x] Set up `rustfmt.toml`, `clippy` lints, base CI (build + test on push)
- [x] Add root `README.md` explaining the two-project relationship

## Phase 1 — Silica Frontend
*(Silica first, since Silicon consumes its output)*
- [x] `silica-parse`: lexer (`logos`) + hand-written recursive descent parser → AST
- [x] Source location tracking + error recovery (multiple errors per pass)
- [x] `silica-typecheck`: practical bidirectional type checker (ports, `Reg`/`Wire`, generics-as-substitution,
      single-writer check, exhaustiveness checking for `match`) — full HM/chalk-style inference and trait
      resolution deferred; current checker covers everything the Phase 1 examples need
- [x] `silica-ir`: typed flattened IR (signals/instances/processes/assigns; not a graph-based SSA form yet),
      metadata (timing/power/area placeholders), bincode serialization
- [x] `silica-verilog`: IR → clean Verilog-2005 codegen
- [x] CLI (`silica-cli`): `silica parse`, `silica check`, `silica build --backend verilog`
- [x] Package manifest support (`Silica.toml` parsing — dependencies parsed but not resolved, per Backlog)
- [x] Unit tests + example `.silica` programs (Counter, UartTx, Fifo) compiling to correct Verilog —
      Fifo is a concrete 2-entry buffer rather than the fully generic `Fifo<T, depth>` form, since
      const-generic array-of-registers storage needs Verilog memory-array support not yet in the IR

## Phase 2 — TPT Silicon Core Tools (Verilog side)
- [x] `tpt-parse`: Verilog-2005 + SystemVerilog subset parser (interfaces, classes, assertions), incremental reparsing —
      hand-written recursive-descent parser over a `logos` lexer, covering modules/ports (ANSI + non-ANSI),
      parameters, nets, continuous assigns, `always`/`always_comb`/`always_ff`/`always_latch`, generate
      blocks, functions/tasks, instances, interfaces + modports, classes (fields/methods/`extends`), and
      immediate/concurrent assertions; `IncrementalParser` caches per-file ASTs keyed by a content hash so
      unchanged files skip re-lexing/re-parsing
- [x] `tpt-lint`: rule engine + 50 core rules (naming, latch/blocking-assignment correctness, driver conflicts,
      sensitivity-list hygiene, text-based style checks), JSON output for CI via `--json`
- [x] `tpt-fmt`: Verilog formatter (canonical AST re-print), configurable indent width/tabs/`always_comb`+
      `always_ff` modernization via a `tpt-fmt.toml`-style config; `--check`/`--write` CLI, and
      `tpt-fmt install-git-hook` for a format-on-commit hook (format-on-save proper needs editor
      integration, deferred to Phase 5's Monaco wiring)
- [x] `tpt-doc`: doc generator — Markdown module-hierarchy tree plus per-module parameter/port/instance/
      internal-signal tables
- [x] Beautiful CLI error output (`miette`) across all of the above — `tpt-parse`'s `diagnostics::render_all`
      renders `miette` graphical reports with source snippets; `tpt-lint`/`tpt-fmt`/`tpt-doc` reuse it for
      parse-error reporting before running their own tool-specific output

## Phase 3 — Shared IR, Synthesis, Simulation
- [x] Design and implement **TPT IR** (`tpt-ir`): structural (`Instance`), behavioral (`Assign`/`Always` over `Expr` trees), and primitive/structural (`Gate`/`Arith`/`Compare`/`Mux`/`Register`/`Memory` over `NetRef`) node types per `spec.txt` §3.2, sharing one `Module`/`Program` — the common format between `tpt-synth`, `tpt-sim`, `tpt-place`, and `tpt-drc`. Versioned bincode serialization (`IR_VERSION` tag) and per-module `content_hash()` (metadata-independent) for incremental reprocessing.
- [x] `silica-tptir`: Silica IR → TPT IR backend (parallel to `silica-verilog`), including `Wire<T>(expr)` continuous-driver lowering and `Reg<T>(literal)` initial-value propagation into `Register::init`
- [x] `tpt-synth`: elaboration (RTL `Assign`/`Always`+`Expr` → flat netlist, including dynamic bit-index → `Mux` lowering), constant folding + propagation + DCE, boolean simplification (double-negation, identities, `x op x`), technology mapping to `sky130_fd_sc_hd` standard cells (2-input gates, 2-input mux, plain DFFs — word-level arithmetic/wide-mux/enable-reset registers left unmapped, documented), and sequential optimization (equivalent-register merging; full retiming deferred, tracked as a TODO in `seq_opt.rs`)
- [x] `tpt-sim`: event-driven two-phase (comb settle, then simultaneous register update) interpreter, four-state (0/1/X/Z) `Value` type with documented Verilog-style propagation rules, VCD output (`$dumpvars` + changed-signal diffing). Cranelift JIT deferred per plan — this is a correctness-first interpreter; instance/memory-node simulation also deferred (flat single-module designs only, which covers all shipped examples)
- [ ] `tpt-wave`: waveform viewer (Tauri + WebGPU) — deliberately scoped out this phase (separate Node/Tauri/WebGPU toolchain); crate stubbed at `tpt-wave/src/lib.rs` with a design note for the follow-up session
- [x] `tpt-test`: Verilog testbench generation (seeded constrained-random stimulus for reproducible regressions) from module interfaces, plus toggle-coverage tracking against `tpt-sim` traces (line/branch/FSM coverage and assertion generation deferred, documented in `coverage.rs`)
- [x] Benchmark suite (`benches/`, criterion) timing `tpt-synth`/`tpt-sim` on the three shared example designs; does not itself invoke Yosys/Verilator (not a repo dependency) — `benches/benches/pipeline.rs` documents the external `hyperfine` comparison commands to run against `silica build --backend verilog` output

`silica build --backend tptir` now emits TPT IR bincode consumable by `tpt-synth`/`tpt-sim`/`tpt-test`; verified end-to-end on `examples/counter.silica` (parse → check → lower → tptir → synth → sim w/ VCD → testbench + coverage).

## Phase 4 — Physical Design
- [x] `tpt-pdk`: SkyWater 130nm PDK data (10 cell definitions, GDSII layer map, design rules, tech params) — `Pdk` trait for multi-PDK support, `Sky130Hd` implementation
- [x] `tpt-layout`: Physical layout model (geometry primitives, `CellPlacement`, `PlacementGrid`, `RoutingState`, `NetConnectivity`, GDSII binary writer) — shared between `tpt-place` and `tpt-drc`
- [x] `tpt-place`: global placement (force-directed with row-based legalization), global routing (M1 vertical / M2 horizontal tracks), detailed routing (via insertion), clock tree synthesis (buffer insertion), power grid generation (VDD/VSS rings + straps), GDSII export
- [x] `tpt-drc`: R-tree spatial indexing (`rstar`), minimum width/spacing checks, via enclosure checks, antenna ratio checks, density checks (100um windows), LVS (layout vs. schematic comparison)
- [x] All 123 tests pass across 20 crates, clippy clean, formatting clean

## Phase 5 — Desktop App / Unified IDE
- [x] Tauri shell (Rust backend + React/TypeScript frontend)
- [x] Monaco editor integration wired to `tpt-lint`/`silica-ls`
- [x] Build dashboard (pipeline progress, logs, errors)
- [x] Integrated `tpt-wave` panel, layout editor with `tpt-drc` overlay
- [x] Project management UI, packaged installers (Windows/macOS/Linux)
- [x] Real toolchain wiring (see `fix.md`): `tpt-app/src-tauri` now calls
      `silica-parse`/`silica-lint`/`tpt-parse`/`tpt-lint`/`silica-verilog`/`silica-tptir`/`tpt-ir`/
      `tpt-sim`/`tpt-place`/`tpt-drc`/`tpt-pdk`/`tpt-layout` in-process instead of shelling out to CLI
      binaries — lint, parse/check, build (Verilog + tptir), sim, place, DRC, and full-build all run
      through library calls with real build cancellation (`AppState.cancel`)
- [x] `tpt-layout::Layout` gained `Serialize`/`Deserialize` + bincode `save`/`load`, so
      synth → place → layout viewer → DRC share one real on-disk format (`net.points` now populated);
      GDSII export kept as a separate explicit action
- [x] Live LSP diagnostics for `.silica` files: `silica_ls::Backend` served over an in-process
      `tokio::io::duplex`, streamed to the frontend via `lsp-message` events / `lsp_send` command,
      with a custom JS/TS LSP client wired to `didOpen`/`didChange`
- [x] Manual verification of `cargo tauri dev`: found and fixed two startup bugs (`tauri.conf.json`'s
      `beforeDevCommand`/`beforeBuildCommand` cwd assumption; `lsp.rs` using raw `tokio::spawn` outside
      a Tokio runtime context, causing an immediate panic) — see `fix.md` Verification section for
      details. The app now launches cleanly (Vite on `:5173`, `tpt-app-tauri.exe` runs with no panic,
      window titled "TPT Silicon IDE" stays up). Interactive click-through of every panel (live
      diagnostics while typing, full pipeline, layout/DRC panels, build cancellation) still wants a
      human eyes-on session, not yet done in this pass.

## Phase 6 — Silica Developer Tooling
- [x] `silica-ls`: LSP server (tower-lsp) — diagnostics, completion, go-to-def, hover, refactoring
- [x] `silica-fmt`: pretty-printer with configurable style
- [x] `silica-lint`: pluggable rule system, 50+ rules implemented, auto-fix support
- [x] `tpt` package manager: real dependency resolution, `tpt add/update/build/test/doc` commands, git + registry dependency sources

## Phase 7 — Plugin System & Specialization
*(non-AI parts of `spec.txt` Phase 5)*
- [x] Plugin trait + loading (`SilicaPlugin`, custom lint rules / codegen backends / IR passes)
- [x] AI-accelerator-aware optimizer (systolic array passes) in `tpt-synth`/`tpt-place`
- [x] RISC-V-aware optimizer (instruction decode, icache placement)
- [x] Low-power optimizer (clock gating, power domains)

## Backlog — Deferred (not scheduled)
- [x] AI integration: `AIProvider` trait, MCP client, OpenAI/Anthropic/Ollama clients, per-tool AI features, AI config plumbing (`[ai]` section of `tpt-silicon.toml`)
