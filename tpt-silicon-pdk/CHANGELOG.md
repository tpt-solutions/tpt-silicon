# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `Pdk` trait for PDK-agnostic cell, layer, rule, and tech-parameter lookup, implemented by
  the built-in `Sky130Hd` (sky130_fd_sc_hd).
- 10-cell `sky130_fd_sc_hd` standard-cell library (`CellDef`/`PinDef`/`PowerPinDef` with
  nanometer geometry, port shapes, sites, and timing-arc slots) in a `LazyLock` static.
- Sky130 GDSII layer map: `LayerId` constants and `LayerDef`/`LayerPurpose` table with
  real sky130 layer numbers and datatypes.
- `DesignRule` enum (min width/spacing/enclosure/area/extension, via size/spacing, antenna
  ratio) with a simplified sky130 rule table.
- `TechParams`/`MetalDir` technology parameters: site dimensions, per-metal pitch and
  preferred routing direction, via sizes/spacings, database units.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-pdk-v0.1.0
