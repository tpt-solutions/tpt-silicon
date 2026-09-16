# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `Simulator`: two-phase event-driven simulation over elaborated `tpt-silicon-ir` modules —
  combinational steady-state evaluation, then simultaneous register update on a named clock
  edge (`tick`), with name-based signal access (`set_bits`/`get`) and register `init` handling.
- Four-state (0/1/X/Z) `Value` bit-vectors up to 128 bits wide with separate
  bits/unknown/high-impedance masks and X/Z propagation through all operations.
- Four-state evaluation semantics for structural primitives: gates, arithmetic, comparisons,
  and muxes (`eval`).
- `VcdWriter` for Value Change Dump traces of simulation state (`dump_initial`/`dump`).
- Optional `jit` feature (off by default) compiling combinational blocks with Cranelift
  (`JitComb`).
- `tpt-silicon-sim` CLI: `.tptir` input with automatic elaboration, `--module` selection,
  `--clock`/`-n` cycle control, and `--vcd` trace output.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-sim-v0.1.0
