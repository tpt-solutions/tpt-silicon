# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `place_and_route` pipeline (floorplan → global place → legalize → CTS → power grid →
  route) over any `Pdk`, plus `place_and_route_with_plugins` for injecting `PlacePass`
  extensions between legalization and routing.
- `PlaceOptions`: target utilisation, optional clock period enabling CTS, and
  placement-only `no_route` mode.
- Floorplanning from summed PDK cell widths and target utilisation, snapped to the site
  grid with power-ring margins.
- Force-directed global placement with site-grid snapping, row-based legalization with
  alternating MY/R0 row orientations, and first-cut clock tree synthesis (`buf_1`
  insertion at clock-sink branching points).
- Power grid generation: VDD/VSS perimeter rings, M4/M5 power straps at 5 um pitch,
  dedicated power tracks, and per-cell M5→M1 vias.
- Global routing onto M1/M2 track grids with Manhattan pin wires, and detailed routing
  inserting Via1 downlinks at non-M1 wire endpoints.
- `tpt-silicon-place` CLI: `--utilisation`, `--no-route`, `--clock-period`, and
  `--layout-out` GDSII export.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-place-v0.1.0
