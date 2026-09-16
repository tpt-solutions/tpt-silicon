# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-09-17

### Added

- `FabricLink`, `FabricConstraints`, `ProtocolType`, and `LogicalType` for protocol-aware
  die-to-die and PCB co-design (RFC-001), exported from the new `fabric` module.

### Changed

- Bumped `IR_VERSION` 1 → 2 for the new fabric-link node shapes; readers reject
  mismatched versions before deserializing.

## [0.1.0] - 2026-09-17

### Added

- Two-layer `Module` bodies: behavioral (`Assign`/`Always` over `Expr` trees) and
  structural primitives (`Gate`/`Arith`/`Compare`/`Mux`/`Register`/`Memory` over
  `NetRef`s) in one program format.
- `Program`/`Module`/`Signal`/`Port` model with a net arena (`NetId`) and `NetRef`
  structural references (net, const, slice, concat).
- Versioned bincode serialization (`to_bytes`/`from_bytes` with the `IR_VERSION` tag).
- Per-module `content_hash()` — FNV-1a over meaning-bearing fields, excluding metadata —
  for incremental reprocessing in synth and sim.
- Metadata placeholders (`TimingInfo`, `PowerInfo`, `AreaInfo`, `SourceLocation`).

[0.2.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-ir-v0.2.0
[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-ir-v0.1.0
