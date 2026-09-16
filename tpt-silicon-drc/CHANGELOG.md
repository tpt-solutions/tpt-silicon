# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `check` entry point running all geometric DRC checks over a `Layout` + `Pdk`, returning a
  `DrcResult` with per-violation severity, location, message, and optional `AutoFix`.
- R-tree spatial index (`SpatialIndex`, `rstar`) for fast same-layer proximity queries.
- Rule checks: minimum width, minimum spacing (index-accelerated), via enclosure, antenna
  ratio, and metal density windows (100 um, 20–80%).
- LVS: instance-level layout-vs-schematic comparison with matched/extra/missing cell counts.
- Protocol-aware DRC (`check_protocol`): post-route skew, max length, and differential pair
  pitch verification against IR `FabricLink` constraints.
- Text and JSON report formatting (`DrcResult::fmt_text` / `fmt_json`) and the
  `tpt-silicon-drc` CLI with `--json` output.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-drc-v0.1.0
