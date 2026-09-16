# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `InterposerLayout` placement reference model: `DieSpec` footprints, `SiteSpec` sites,
  extent in nm — over `tpt-silicon-layout`'s `Point`/`Orientation` so conventions (bottom-left,
  top/right exclusive) match the rest of the physical-design stack.
- `ChipletLink` with spec2 §2's `FabricConstraints` (`max_skew_ps`,
  `target_impedance_ohms`, `min_bandwidth_gbps`) for UCIe-style die-to-die co-design;
  `#[serde(default)]` keeps older files (without links) loading.
- `inline_row` deterministic builder: chiplets left-to-right with a uniform gap, extent
  sized to fit.
- Validation (`validate` → `LayoutIssue`): unknown chiplet references, duplicate
  site/chiplet ids, negative positions, footprints outside the extent, pairwise overlap,
  and links referencing unknown chiplets.
- Serde shapes byte-compatible with `tpt-ate-assembly`'s `InterposerLayout` (RFC-003's
  cross-repo handoff), plus pretty-JSON file I/O helpers.
- `tpt-silicon-interposer` CLI with `validate` (non-zero exit + issue list) and `example`
  subcommands.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-interposer-v0.1.0
