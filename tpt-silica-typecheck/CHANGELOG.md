# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `check` entry point turning a `tpt-silica-parse` AST into a `CheckedProgram` with per-module
  variable environments and program-wide enum/struct tables.
- Bidirectional type inference: expected types flow down from annotations, `Reg<T>`/`Wire<T>`
  instantiations, and write targets; literals and expressions infer upward.
- Variable classification (`VarKind`): ports by direction, registers, wires, module
  instances, and generic parameters.
- Semantic checks: undefined signals, non-`Bit` conditions, non-writable ports, width
  mismatches on writes and instantiation ports, register writes outside clocked blocks.
- Single-writer rule: a signal written by multiple `on` processes is reported as an error.
- `match` exhaustiveness checking against enum variant definitions, with pattern binding of
  tuple/struct variant fields.
- `describe_type` helper rendering types for diagnostics (`u8`, `Fixed<16, 8>`, `Reg<Bit>`).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-typecheck-v0.1.0
