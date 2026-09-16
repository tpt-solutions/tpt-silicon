# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- SMP JSON schema (`Smp` / `SmpPayload`): `semantic_netlist` (component/net intents,
  `NetClass`es, flattened `FabricLinkEntry` constraint data), `parametric_rules`, and an
  optional `proofs` placeholder for the future `tpt-telos` manifest.
- Parametric rule encoding: `ParametricRule` with `RuleKind` (min trace width/clearance/annular
  ring, thermal relief, impedance target, differential pair, edge copper), `Severity`, and typed
  `RuleValue` parameters.
- `SmpExporter` extracting semantic intent from a TPT IR `Program`, auto-emitting a
  `DifferentialPair` rule and differential net intents per high-speed `FabricLink`.
- `FabApiClient` trait with `PcbWayClient` and `JlcPcbClient` (HTTP via `ureq`) returning
  `FabCapability` CAM-rule snapshots, plus the `FabError`/`FabResult` error surface.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-smp-v0.1.0
