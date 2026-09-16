# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `OutcomeReport` per RFC-002 §4.1's verbatim field list, with `Uuid`
  `payload_manifest_id` and an optional detached `Signature` for the §4.8 offline
  signed-file mode.
- `ManufacturingTrack` (`Pcb`, `WaferLitho(PatterningTech)` per RFC-002, extended with
  `TestAssembly(TestOutcome)` per RFC-003) and the `PatterningTech` backend list.
- `ConsentScope` (§4.3) and `SchemaVersion` (§4.5) with the readability gate
  (`is_readable_by`: same major, minor ≤ supported).
- Supporting types first materialized here from the RFC prose: `ElectricalMeasurement`
  (+ `MeasurementQuantity`), `GeometryDeviation`, `YieldSummary`, `ProcessDeviation`.
- `TestOutcome`, `BinDistribution`, and `BinCount` per RFC-003 §2C, including the §4.4
  minimum-cohort redaction (`redact_below_cohort`, `publishable_count`).
- `WaferDieMap` (RFC-003's wafer-map format deliverable): die-index coordinates carried
  through unmodified from layout output, JSON exchanged as `{coord, state}` entries
  (serde_json has no tuple map keys), with bin-count helpers.
- This crate is the canonical home of the schema; `tpt-ate-aggregate` keeps a mirrored
  copy with identical serde shapes until cross-repo publishing lands.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-mfg-schema-v0.1.0
