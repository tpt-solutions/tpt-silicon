# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `insert_scan`: mux-D scan-chain insertion on elaborated `tpt-silicon-ir` netlists — 2:1
  `scan_enable` mux in front of every `Register`, chained per (clock, edge) domain with
  per-domain `scan_in`/`scan_out` ports and one shared `scan_enable`; bitwise enable
  semantics preserved via hold muxes; resets carried per bit; single-module programs with
  `top: None` (the `tpt_silicon_synth::elaborate` shape) accepted.
- Vector-register bit-blasting: wide registers split into single-bit scan flops with a
  `Buf`-over-concat recombination driving the original wide net, so downstream full-width
  and sliced references are unchanged; power-on init values sliced per bit.
- `generate_patterns`: good-machine scan patterns — all-zeros/all-ones, walking
  ones/zeros through the chain (PI pattern following the walk), seeded xorshift64* random
  fills, plus a shift-only chain-flush pattern; responses computed by `tpt-silicon-sim` on the
  scan netlist (shift-in → capture → read captured flop state), with explicit
  `response_unknown` flags for X bits.
- `ScanHandoff` JSON export: chain summaries, the `AteTestProgram` mirroring
  `tpt-ate-test`'s `patterns::TestProgram` input field-for-field (cross-repo contract
  pinned by a consumer-side mirror test), and the full replayable vectors.
- `tpt-silicon-dft` CLI: `insert` (netlist → DFT netlist) and `generate` (netlist → DFT netlist +
  handoff JSON with configurable seed/vector count and lot/part/sublot ids).
- Milestone tests: `examples/counter.silica` through elaborate → scan insert → patterns →
  `tech_map` (8 sky130 `dfxtp_1` scan flops, ≥8 `mux2` scan muxes); golden capture
  responses; functional transparency and shift-order verification through `tpt-silicon-sim`;
  fifo vector-register bit-blasting; multi-domain insertion with pattern-generation
  refusal.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-dft-v0.1.0
