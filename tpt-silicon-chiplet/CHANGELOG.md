# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Unified chiplet `Package` model: `Interposer` (size, metal layers), `Die`s with `Bump` grids
  and pitch, differential-pair partner links, and `BumpLayer` (Bump / RdL / interposer metal).
- Carrier-side `Breakout`s binding interposer-edge bumps to BGA pad positions with routed
  trace `Segment`s.
- Die-to-die `fabric_links` re-using the TPT IR `FabricLink` so board-level protocol DRC rules
  apply on the interposer.
- `to_pcb_primitives()` flattening breakout traces into the `PcbDesign` primitive set for the
  `tpt-silicon-pcb` protocol router and `tpt-silicon-drc`.
- Co-design queries `diff_pair_bump_count()` and `un_routed_breakouts()` (`UNROUTED_BREAKOUT`
  feed for DRC).
- Serde serialisation of the whole stack for git-native declarative storage.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-chiplet-v0.1.0
