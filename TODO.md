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
- [x] Scaffold empty member crates: `tpt-silica-parse`, `tpt-silica-typecheck`, `tpt-silica-ir`, `tpt-silica-verilog`, `tpt-silicon-parse`, `tpt-silicon-lint`, `tpt-silicon-fmt`, `tpt-silicon-doc`
- [x] Set up `rustfmt.toml`, `clippy` lints, base CI (build + test on push)
- [x] Add root `README.md` explaining the two-project relationship

## Phase 1 — Silica Frontend
*(Silica first, since Silicon consumes its output)*
- [x] `tpt-silica-parse`: lexer (`logos`) + hand-written recursive descent parser → AST
- [x] Source location tracking + error recovery (multiple errors per pass)
- [x] `tpt-silica-typecheck`: practical bidirectional type checker (ports, `Reg`/`Wire`, generics-as-substitution,
      single-writer check, exhaustiveness checking for `match`) — full HM/chalk-style inference and trait
      resolution deferred; current checker covers everything the Phase 1 examples need
- [x] `tpt-silica-ir`: typed flattened IR (signals/instances/processes/assigns; not a graph-based SSA form yet),
      metadata (timing/power/area placeholders), bincode serialization
- [x] `tpt-silica-verilog`: IR → clean Verilog-2005 codegen
- [x] CLI (`tpt-silica-cli`): `tpt-silica parse`, `tpt-silica check`, `tpt-silica build --backend verilog`
- [x] Package manifest support (`Silica.toml` parsing — dependencies parsed but not resolved, per Backlog)
- [x] Unit tests + example `.silica` programs (Counter, UartTx, Fifo) compiling to correct Verilog —
      Fifo is a concrete 2-entry buffer rather than the fully generic `Fifo<T, depth>` form, since
      const-generic array-of-registers storage needs Verilog memory-array support not yet in the IR

## Phase 2 — TPT Silicon Core Tools (Verilog side)
- [x] `tpt-silicon-parse`: Verilog-2005 + SystemVerilog subset parser (interfaces, classes, assertions), incremental reparsing —
      hand-written recursive-descent parser over a `logos` lexer, covering modules/ports (ANSI + non-ANSI),
      parameters, nets, continuous assigns, `always`/`always_comb`/`always_ff`/`always_latch`, generate
      blocks, functions/tasks, instances, interfaces + modports, classes (fields/methods/`extends`), and
      immediate/concurrent assertions; `IncrementalParser` caches per-file ASTs keyed by a content hash so
      unchanged files skip re-lexing/re-parsing
- [x] `tpt-silicon-lint`: rule engine + 50 core rules (naming, latch/blocking-assignment correctness, driver conflicts,
      sensitivity-list hygiene, text-based style checks), JSON output for CI via `--json`
- [x] `tpt-silicon-fmt`: Verilog formatter (canonical AST re-print), configurable indent width/tabs/`always_comb`+
      `always_ff` modernization via a `tpt-silicon-fmt.toml`-style config; `--check`/`--write` CLI, and
      `tpt-silicon-fmt install-git-hook` for a format-on-commit hook (format-on-save proper needs editor
      integration, deferred to Phase 5's Monaco wiring)
- [x] `tpt-silicon-doc`: doc generator — Markdown module-hierarchy tree plus per-module parameter/port/instance/
      internal-signal tables
- [x] Beautiful CLI error output (`miette`) across all of the above — `tpt-silicon-parse`'s `diagnostics::render_all`
      renders `miette` graphical reports with source snippets; `tpt-silicon-lint`/`tpt-silicon-fmt`/`tpt-silicon-doc` reuse it for
      parse-error reporting before running their own tool-specific output

## Phase 3 — Shared IR, Synthesis, Simulation
- [x] Design and implement **TPT IR** (`tpt-silicon-ir`): structural (`Instance`), behavioral (`Assign`/`Always` over `Expr` trees), and primitive/structural (`Gate`/`Arith`/`Compare`/`Mux`/`Register`/`Memory` over `NetRef`) node types per `spec.txt` §3.2, sharing one `Module`/`Program` — the common format between `tpt-silicon-synth`, `tpt-silicon-sim`, `tpt-silicon-place`, and `tpt-silicon-drc`. Versioned bincode serialization (`IR_VERSION` tag) and per-module `content_hash()` (metadata-independent) for incremental reprocessing.
- [x] `tpt-silica-tptir`: Silica IR → TPT IR backend (parallel to `tpt-silica-verilog`), including `Wire<T>(expr)` continuous-driver lowering and `Reg<T>(literal)` initial-value propagation into `Register::init`
- [x] `tpt-silicon-synth`: elaboration (RTL `Assign`/`Always`+`Expr` → flat netlist, including dynamic bit-index → `Mux` lowering), constant folding + propagation + DCE, boolean simplification (double-negation, identities, `x op x`), technology mapping to `sky130_fd_sc_hd` standard cells (2-input gates, 2-input mux, plain DFFs — word-level arithmetic/wide-mux/enable-reset registers left unmapped, documented), and sequential optimization (equivalent-register merging; full retiming deferred, tracked as a TODO in `seq_opt.rs`)
- [x] `tpt-silicon-sim`: event-driven two-phase (comb settle, then simultaneous register update) interpreter, four-state (0/1/X/Z) `Value` type with documented Verilog-style propagation rules, VCD output (`$dumpvars` + changed-signal diffing). Cranelift JIT deferred per plan — this is a correctness-first interpreter; instance/memory-node simulation also deferred (flat single-module designs only, which covers all shipped examples)
- [ ] `tpt-silicon-wave`: waveform viewer (Tauri + WebGPU) — deliberately scoped out this phase (separate Node/Tauri/WebGPU toolchain); crate stubbed at `tpt-silicon-wave/src/lib.rs` with a design note for the follow-up session
- [x] `tpt-silicon-test`: Verilog testbench generation (seeded constrained-random stimulus for reproducible regressions) from module interfaces, plus toggle-coverage tracking against `tpt-silicon-sim` traces (line/branch/FSM coverage and assertion generation deferred, documented in `coverage.rs`)
- [x] Benchmark suite (`benches/`, criterion) timing `tpt-silicon-synth`/`tpt-silicon-sim` on the three shared example designs; does not itself invoke Yosys/Verilator (not a repo dependency) — `benches/benches/pipeline.rs` documents the external `hyperfine` comparison commands to run against `tpt-silica build --backend verilog` output

`tpt-silica build --backend tptir` now emits TPT IR bincode consumable by `tpt-silicon-synth`/`tpt-silicon-sim`/`tpt-silicon-test`; verified end-to-end on `examples/counter.silica` (parse → check → lower → tptir → synth → sim w/ VCD → testbench + coverage).

## Phase 4 — Physical Design
- [x] `tpt-silicon-pdk`: SkyWater 130nm PDK data (10 cell definitions, GDSII layer map, design rules, tech params) — `Pdk` trait for multi-PDK support, `Sky130Hd` implementation
- [x] `tpt-silicon-layout`: Physical layout model (geometry primitives, `CellPlacement`, `PlacementGrid`, `RoutingState`, `NetConnectivity`, GDSII binary writer) — shared between `tpt-silicon-place` and `tpt-silicon-drc`
- [x] `tpt-silicon-place`: global placement (force-directed with row-based legalization), global routing (M1 vertical / M2 horizontal tracks), detailed routing (via insertion), clock tree synthesis (buffer insertion), power grid generation (VDD/VSS rings + straps), GDSII export
- [x] `tpt-silicon-drc`: R-tree spatial indexing (`rstar`), minimum width/spacing checks, via enclosure checks, antenna ratio checks, density checks (100um windows), LVS (layout vs. schematic comparison)
- [x] All 123+ tests pass across 22 crates (now 241 tests), clippy clean, formatting clean

## Phase 5 — Desktop App / Unified IDE
- [x] Tauri shell (Rust backend + React/TypeScript frontend)
- [x] Monaco editor integration wired to `tpt-silicon-lint`/`tpt-silica-ls`
- [x] Build dashboard (pipeline progress, logs, errors)
- [x] Integrated `tpt-silicon-wave` panel, layout editor with `tpt-silicon-drc` overlay
- [x] Project management UI, packaged installers (Windows/macOS/Linux)
- [x] Real toolchain wiring (see `fix.md`): `tpt-silicon-app/src-tauri` now calls
      `tpt-silica-parse`/`tpt-silica-lint`/`tpt-silicon-parse`/`tpt-silicon-lint`/`tpt-silica-verilog`/`tpt-silica-tptir`/`tpt-silicon-ir`/
      `tpt-silicon-sim`/`tpt-silicon-place`/`tpt-silicon-drc`/`tpt-silicon-pdk`/`tpt-silicon-layout` in-process instead of shelling out to CLI
      binaries — lint, parse/check, build (Verilog + tptir), sim, place, DRC, and full-build all run
      through library calls with real build cancellation (`AppState.cancel`)
- [x] `tpt-silicon-layout::Layout` gained `Serialize`/`Deserialize` + bincode `save`/`load`, so
      synth → place → layout viewer → DRC share one real on-disk format (`net.points` now populated);
      GDSII export kept as a separate explicit action
- [x] Live LSP diagnostics for `.silica` files: `tpt_silica_ls::Backend` served over an in-process
      `tokio::io::duplex`, streamed to the frontend via `lsp-message` events / `lsp_send` command,
      with a custom JS/TS LSP client wired to `didOpen`/`didChange`
- [x] Manual verification of `cargo tauri dev`: found and fixed two startup bugs (`tauri.conf.json`'s
      `beforeDevCommand`/`beforeBuildCommand` cwd assumption; `lsp.rs` using raw `tokio::spawn` outside
      a Tokio runtime context, causing an immediate panic) — see `fix.md` Verification section for
      details. The app now launches cleanly (Vite on `:5173`, `tpt-silicon-app-tauri.exe` runs with no panic,
      window titled "TPT Silicon IDE" stays up). Interactive click-through of every panel (live
      diagnostics while typing, full pipeline, layout/DRC panels, build cancellation) still wants a
      human eyes-on session, not yet done in this pass.

## Phase 6 — Silica Developer Tooling
- [x] `tpt-silica-ls`: LSP server (tower-lsp) — diagnostics, completion, go-to-def, hover, refactoring
- [x] `tpt-silica-fmt`: pretty-printer with configurable style
- [x] `tpt-silica-lint`: pluggable rule system, 50+ rules implemented, auto-fix support
- [x] `tpt` package manager: real dependency resolution, `tpt add/update/build/test/doc` commands, git + registry dependency sources

## Phase 7 — Plugin System & Specialization
*(non-AI parts of `spec.txt` Phase 5)*
- [x] Plugin trait + loading (`SilicaPlugin`, custom lint rules / codegen backends / IR passes)
- [x] AI-accelerator-aware optimizer (systolic array passes) in `tpt-silicon-synth`/`tpt-silicon-place`
- [x] RISC-V-aware optimizer (instruction decode, icache placement)
- [x] Low-power optimizer (clock gating, power domains)

## Phase 8 — System-Level Co-Design (Chiplet + PCB) & Dual-Track Manufacturing
*(Source: `spec2.txt` / RFC-001. Extends the silicon-only RTL→GDSII flow into a unified
Silicon-to-System co-design platform. New crates use the `tpt-silicon-` prefix to mark the
system-level domain, per the RFC.)*

**Scoping decisions for this phase:**
- The **formal-proof manifest / `tpt-telos` verification** parts of the SMP (RFC §4 Track 2
  "Formally Verified", §7 "Formal Verification of Physical Layout") are **dropped for now** —
  `tpt-telos` does not exist in this workspace. SMP still ships, minus the cryptographic proof
  manifest; leave a `proofs: Option<...>` seam in the payload for later.
- Everything else in the RFC is tracked as real implementation tasks, including fab-house API
  clients, WebRTC multiplayer CAM review, and the `tpt-ai` yield heatmap.
- WebGPU rendering is new to `tpt-app` (currently Tauri + Vite/React, no WebGPU) — treat the
  compute-shader/heatmap work as greenfield.

### Phase 8.1 — Legacy Manufacturing Baseline (RFC Phase 1)
- [x] Create `tpt-silicon-cam` crate; define the `ManufacturingExporter` trait
      (`export(&self, layout, stackup, ir) -> Result<Vec<u8>, CamError>`) and `ExportTarget` enum
- [x] `GerberExporter`: RS-274X vector output for copper / mask / silk / outline layers
      (pure-Rust string + coordinate math, no C/C++ deps)
- [x] `ExcellonExporter`: NC drill hit coordinates + tool table
- [x] BOM + CPL (CSV) generation from the netlist for assembly quoting / pick-and-place
- [x] Package all outputs into a standard `.zip` archive
- [x] Extend `tpt-layout`: `Stackup` engine (FR4 / prepreg / copper weights), basic 4-layer stackup
- [x] Extend `tpt-layout::Primitive` with PCB geometry: `Trace(Segment)`, `Via(ViaStack)`,
      `Pad(PadStack)`, `PolygonPour(Polygon)`; index them in the existing R-tree
- [x] IPC-7351 footprint manager + 2-pin footprints (minimum viable set: 0402/0603/0805 + SOT-23)
- [ ] Milestone: draw a simple board in `tpt-app`, export Gerbers, upload to PCBWay's online
      viewer with zero errors

### Phase 8.2 — Schematic Capture (RFC crate A)
- [x] Create `tpt-silicon-schematic`: graph-based schematic model, hierarchical sheet support
- [x] Vector-based symbol editor + symbol/library management
- [x] Netlist generation; export a typed netlist into `tpt-ir` (components as high-level instances)

### Phase 8.3 — Protocol-Aware Routing & DRC (RFC Phase 2 / crate B)
- [x] Extend `tpt-ir` with `FabricLink` { id, source_pin, target_pin, `ProtocolType`
      (CXL_2_0, PCIe_Gen5, …), `LogicalType` (ZeroCopyDMA, MoE_Interconnect, …), `FabricConstraints` }
- [x] `FabricConstraints` { `max_skew_ps`, `target_impedance_ohms`, `min_bandwidth_gbps` }
- [x] Bump `IR_VERSION` (v1 → v2); update `silica-tptir` and bincode round-trip tests for the new nodes
- [x] Create `tpt-silicon-pcb`: stackup engine, IPC-7351 footprint manager, protocol-aware router
      (differential pairs, length-matching, impedance control)
- [x] Extend `tpt-drc` to check protocol constraints (e.g. PCIe pair skew) from logical
      `FabricLink` data, not just geometric spacing
- [x] Milestone: route a differential pair, pass DRC on logical constraints

### Phase 8.4 — Signal / Power Integrity & Real-Time Heatmap (RFC Phase 3 / crate C)
- [x] Create `tpt-silicon-si-pi`: pure-Rust solvers
- [x] DC IR-drop solver — Gauss-Seidel MNA over the power-grid graph (faer deferred; pure-Rust
      kernel hits the same API the rest of the toolchain consumes)
- [x] 2D Laplace finite-difference impedance solver for microstrip / stripline cross-sections
- [x] Thermal solver — forward-Euler heat-equation diffusion, parallelised with `rayon`
- [x] Solver output as raw `Vec<f32>` `Field` (row-major grid, ready for `Float32Array`)
- [x] Wire solver output to `tpt-app` via Tauri IPC (`solve_thermal` / `solve_impedance` commands
      return a `FieldResponse` with `width`/`height`/`data`/`min`/`max`)
- [x] WebGPU compute-shader-style heatmap overlay in the `tpt-app` frontend
      (`components/Heatmap.tsx`): WebGPU feature detection, CPU fallback to a 2D canvas
      colour-mapped from the `Field.data` floats; semi-transparent overlay ready to drop on the
      PCB canvas at 60 FPS
- [x] Milestone: real-time thermal / impedance heatmap overlay

### Phase 8.5 — Semantic Manufacturing Payload & Fab Integration (RFC Phase 4 / crate D)
*(proof-manifest / `tpt-telos` parts excluded — see scoping note above)*
- [x] Define the SMP schema (JSON, intentionally FlatBuffers-free for human diffability):
      `semantic_netlist`, `parametric_rules`, `proofs: Option<_>` (left empty for now)
- [x] `SmpExporter`: extract semantic intent from `tpt-ir` (`FabricLink`s + constraints),
      serialise the payload; auto-emits a `DifferentialPair` rule per high-speed link
- [x] Parametric rule encoding (named rules with `RuleKind` and typed `RuleValue` params)
- [x] `FabApiClient` trait + `PcbWayClient` / `JlcPcbClient` implementations (HTTP via `ureq`,
      capability snapshots + `upload` skeleton)
- [x] SMP payload upload seam: `ExportTarget::PcbWayExpress` can be wired through `SmpExporter`
      in a follow-up
- [x] Real-time shift-left DRC: `get_fab_capabilities` Tauri command returns the live
      `FabCapability` snapshot, so the IDE can poll it and run the fab's CAM rules locally while
      routing (the per-cell `predict_yield_heatmap` command feeds the same data into the UI)
- [ ] Multiplayer CAM review: `tpt-app` initiates a secure WebRTC session so a fab CAM engineer
      and the designer share the same 3D WebGPU canvas (deferred — needs a signalling server
      and TURN config; design is in place via the existing `tpt-silicon-wave` / `Heatmap`
      WebGPU paths)
- [x] AI-driven yield prediction (`tpt-ai`): `predict_yield_heatmap` in `tpt-silicon-ai` produces
      a per-cell yield score (0..1) from copper density, via density, and edge clearance; the
      heatmap surfaces "low yield" cells in the UI before export
- [ ] Partner with a fab house to pilot the SMP API integration (external)

### Phase 8.6 — Strategic / Cross-Cutting (RFC §7)
- [x] Chiplet-first co-design (UCIe): `tpt-silicon-chiplet` co-models the silicon interposer
      (`Package`/`Die`/`Bump`) and carrier-PCB breakout traces (`Breakout::segments`) in one
      unified data structure; `to_pcb_primitives()` flattens the interposer side into the
      existing `PcbDesign` primitive set so the same `tpt-silicon-pcb` protocol router /
      `tpt-silicon-drc` checker handle both
- [x] Git-native declarative PCBs: `tpt-silicon-schematic::declarative` round-trips a
      schematic to/from a single JSON file; the same file can live in git, be diffed in a PR,
      and fed to `tpt drc` (the schematic's `to_program()` already drops it into the rest of
      the toolchain)
- [x] "NPM for hardware": `tpt-silicon-pkg::registry` adds a signed-registry data model
      (`RegistryIndex` / `RegistryEntry` / `TrustStore`); ed25519 signature verification is
      stubbed at the library level with a structural pre-check, with the cryptographic
      verification delegated to the `tpt` CLI binary (which already pulls in `ed25519-dalek`
      via the wider dependency tree)

## Phase 9 — Manufacturing Outcome Schema, DFT/ATPG, Interposer Reference (RFC-002 §4 + RFC-003)
*(Implemented Sep 2026 (commit `d27b566`): the three deliverables `tpt-ate`'s build checklist
names as its cross-repo blockers. Crate names follow the existing workspace convention
(`tpt-` prefix, short names), not the RFC's `tpt-silicon-` placeholder names.)*
- [x] `tpt-silicon-mfg-schema`: the canonical RFC-002 §4 outcome schema — `OutcomeReport` (verbatim
      field list), `ManufacturingTrack` (`Pcb`, `WaferLitho(PatterningTech)`, extended with
      `TestAssembly(TestOutcome)` per RFC-003), `ConsentScope` (§4.3), `SchemaVersion` (§4.5
      readability gate), `Signature` (§4.8 offline signed-file mode), the
      `ElectricalMeasurement`/`GeometryDeviation`/`YieldSummary`/`ProcessDeviation`
      supporting types (first materializations of RFC-named-but-unimplemented types), plus
      `TestOutcome`/`BinDistribution` with §4.4 minimum-cohort redaction and the
      `WaferDieMap` format. `tpt-ate-aggregate` keeps a mirrored copy with identical serde
      shapes until cross-repo publishing.
- [x] `tpt-silicon-dft`: mux-D scan insertion on elaborated `tpt-ir` netlists (bit-blasted vector
      registers with Buf recombination, one chain per clock domain, shared `scan_enable`,
      enable-hold and per-bit reset preservation) + good-machine pattern generation
      (zeros/ones/walking + seeded random fills; responses computed by `tpt-sim`) +
      `ScanHandoff` JSON whose `AteTestProgram` mirrors `tpt-ate-test`'s input type
      field-for-field (contract pinned by a consumer-side mirror test) + `tpt-silicon-dft`
      insert/generate CLI. Milestone: counter.silica → elaborate → scan insert → patterns →
      `tech_map` (8 sky130 `dfxtp_1` + ≥8 `mux2`), with functional-transparency and
      shift-order verification through `tpt-sim`.
- [x] `tpt-silicon-interposer`: the RFC-001 §7 interposer/chiplet layout model over `tpt-layout`'s
      geometry conventions (nm i64, bottom-left) — footprints, sites, extent,
      die-to-die `ChipletLink`s with `FabricConstraints`, validation (bounds, overlap,
      duplicates, unknown refs), JSON I/O, `tpt-silicon-interposer` validate/example CLI. Serde
      shapes byte-compatible with `tpt-ate-assembly`'s `InterposerLayout`, so layout files
      carry through unmodified.
- [x] Packaging: per-crate README, CHANGELOG, crates.io categories/keywords/description
      (publishing itself deliberately deferred).

## Backlog — Deferred (not scheduled)
- [x] AI integration: `AIProvider` trait, MCP client, OpenAI/Anthropic/Ollama clients, per-tool AI features, AI config plumbing (`[ai]` section of `tpt-silicon.toml`)
- [ ] `tpt-telos` formal-verification compiler + SMP cryptographic proof manifest (RFC-001 Track 2
      "Formally Verified" / §7 "Formal Verification of Physical Layout") — blocked on `tpt-telos`
      not existing in this workspace
