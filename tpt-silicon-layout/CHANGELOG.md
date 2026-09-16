# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `Layout` container with die area, row height, placements, routing state, net connectivity,
  and computed `LayoutMetadata` (utilisation, routed/unrouted nets).
- `geometry` module: `Point`, `Rect` with overlap/containment/distance queries, and
  axis-aligned `Polygon` with GDSII layer/datatype.
- `placement` module: `CellPlacement`, `Orientation` (R0/MX/MY/R180), and row-based
  `PlacementGrid`/`PlacementRow` for standard-cell designs.
- `routing` module: `Wire`, `Via`/`ViaType`, `RoutingState`, and `RoutingGrid`/`Track`
  pre-computed from sky130 metal pitches.
- `net` module: `NetConnectivity`/`PinLocation` mapping nets to pin access points for
  routing and DRC.
- `gdsii` module: minimal binary GDSII writer (`GdsiiWriter`) emitting die boundary, cell
  SREFs, and wire boundaries.
- `pcb` module: PCB stackup (`Stackup`, FR4 4-layer baseline), `ViaStack`, `PadStack`,
  trace `Segment`s, `PolygonPour`s, and the unified `PcbPrimitive` enum with Gerber layer
  mapping.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-layout-v0.1.0
