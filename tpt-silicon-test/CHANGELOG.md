# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `generate_verilog_testbench`: self-contained Verilog testbench generation from a module's
  port interface (DUT instantiation, clock driving, random stimulus on non-clock inputs) with
  `TestbenchOptions` for cycles, seed, and clock period.
- `Rng`: dependency-free xorshift64* PRNG giving seed-reproducible stimulus
  (`next_u64`, `next_bits`).
- `ToggleCoverage`/`SignalCoverage`/`CoverageReport`: per-bit 0-and-1 toggle tracking sampled
  from `tpt-silicon-sim` state, with percentage and per-signal reporting.
- `tpt-silicon-test` CLI with `generate` (write `<module>_tb.v`) and `coverage` (randomized
  simulation + toggle report) subcommands.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-test-v0.1.0
