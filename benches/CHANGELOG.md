# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `pipeline` criterion benchmark target (`benches/pipeline.rs`, `harness = false`) covering the
  `counter`, `fifo`, and `uart_tx` example designs via `include_str!`.
- `tpt-silicon-synth` benchmark group timing full synthesis of each example, with the
  parse → typecheck → Silica IR → TPT IR frontend run once outside the timed loop.
- `tpt-silicon-sim/1000-cycles` benchmark group timing 1000 `clk` ticks of an elaborated,
  interpreter-driven `Simulator` per example.
- Optional `jit` feature (forwards to `tpt-silicon-sim/jit`) adding a
  `tpt-silicon-sim-jit/1000-cycles` group that exercises the Cranelift JIT tick path.
- Documented external comparison protocol against Yosys/Verilator via `hyperfine` on the
  `examples/*.v` outputs (both tools intentionally kept out of the repo's dependency graph).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/benches-v0.1.0
