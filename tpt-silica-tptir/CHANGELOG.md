# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `lower_program` bridging a Silica `IrProgram` into a `tpt-silicon-ir` `TptProgram` with
  `top` left for the caller to choose.
- Net-indexed signal/port lowering with widths and signedness resolved from Silica types and
  enum layouts; `Reg` initializers const-evaluated to `ConstValue`.
- Body ordering that places wire drivers before readers, matching `tpt-silicon-sim`'s single
  forward pass over combinational nodes.
- Statement/expression mapping: `If`, `Case` with discriminant arms, operators, `Cond`,
  `Slice`, `Concat`, `Cast`, and `Index`.
- Net-only instance connection subset with a hard error (`LowerError::InvalidNetRef`) on
  richer expressions, plus `LowerError::UndeclaredSignal` for unknown nets.
- Metadata passthrough into the TPT IR's timing/power/area slots.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-tptir-v0.1.0
