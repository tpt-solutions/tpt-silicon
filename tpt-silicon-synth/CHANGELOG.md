# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `elaborate`: behavioral RTL (`Assign`/`Always` over expression trees) → flat structural
  netlist of `Gate`/`Arith`/`Compare`/`Mux`/`Register`, with per-register next-state mux-trees
  and procedural-override semantics for clocked processes.
- `const_fold`: fixpoint constant folding, constant-net propagation, and dead-code deletion.
- `bool_simplify`: algebraic gate simplification (double negation, `x op x`, identity and
  annihilator constants).
- `dedupe_registers`: sequential optimization merging equivalent registers and rewriting uses.
- `optimize`/`optimize_with_plugins`: built-in passes to a `content_hash` fixpoint, then
  `tpt_silicon_plugin` registry passes in registration order.
- `tech_map`: bit-blasted mapping to SkyWater 130nm `sky130_fd_sc_hd` cells (AND/OR/XOR/NAND/
  NOR/XNOR/INV/BUF/MUX2/DFF) as `IrNode::Instance` netlists.
- `synthesize`/`synthesize_with_plugins`: the full elaborate → optimize → map pipeline.
- Optional `ai` feature: `ai_suggest_strategy` for provider-suggested optimization strategy.
- `tpt-silicon-synth` CLI: `.tptir` input, `--no-map` optimization-only mode, `-o` output
  path, per-module cell-count reporting.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-synth-v0.1.0
