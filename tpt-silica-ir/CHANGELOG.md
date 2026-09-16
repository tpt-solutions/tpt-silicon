# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `lower` function turning a type-checked Silica program into the flattened `IrProgram`
  (signals, instances, processes, assigns per module).
- IR type model: `IrType` with bit-width resolution and signedness, `IrPort`, `IrSignal`
  (`Reg`/`Wire` kinds with init/driving expressions), `IrInstance`, `IrProcess`, `IrAssign`.
- Expression IR `IrExpr` with typed literals, operators, casts, indexing, bit slices,
  concatenation, and `when` expressions; statement IR `IrStmt` with `Assign`, `If`, and
  discriminant-based `Case` (the lowering of `match`).
- Enum bit layouts (`EnumLayout`): leading discriminant plus payload region sized to the
  largest variant, with per-field bit offsets.
- Bincode serialization of the IR via `to_bytes`/`from_bytes` for incremental-build caching.
- Per-module `Metadata` slots (timing, power, area).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-ir-v0.1.0
