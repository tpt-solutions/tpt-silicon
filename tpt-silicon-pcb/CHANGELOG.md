# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- IPC-7351-style parametric `Footprint` library with `PackageCode` values `R0402`, `R0603`,
  `R0805` and `SOT23`; `primitives()` emits SMD pad stacks plus silkscreen body outline.
- `ProtocolRouter::plan_link`: protocol-aware differential-pair planning from TPT IR
  `FabricLink` / `FabricConstraints` (trace width, target impedance, max skew/length).
- Manhattan length-matching with serpentine allowance added to the shorter trace of a pair.
- Skew estimation from a ps/mm propagation model scaled by target impedance, with `RouteStatus`
  verdicts (`Routed`, `TooLong`, `SkewViolation`, `UnresolvedPins`) and `RouteError`.
- `RoutedLink` / `PinLocation` result types (serde-serializable) feeding `tpt-silicon-place`,
  `tpt-silicon-cam`, and the `tpt-silicon-drc` protocol checks.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-pcb-v0.1.0
