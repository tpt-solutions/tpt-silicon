# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Core traits: `Pass` (synthesis transformation), `PlacePass` (placement-pipeline step over
  module/layout/PDK), and `LintRule` with `Severity`/`Finding`; `FnPass` closure wrapper and
  `PluginError`.
- `Plugin` trait bundling synth passes, place passes, and lint rules behind an
  id/display_name/version identity, plus `PluginRegistry` for registration, pass
  collection, and id lookup.
- Built-in `SpecializedPlugin` (`specialized-optimizers`) with four passes.
- `SystolicArrayPass`: AI-accelerator detection (name + MAC/PE instance signatures), grid
  inference, register-chain balancing with pipeline-stage padding.
- `RiscvDecodePass`: heuristic RISC-V core detection (name signatures, XLEN from port
  widths, ISA extensions) with decode-ROM and regfile-banking annotations.
- `ClockGatingPass` and `PowerDomainPass`: low-power enable scaffolding and power-domain
  metadata annotation.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-plugin-v0.1.0
