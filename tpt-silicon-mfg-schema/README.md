# tpt-silicon-mfg-schema

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The portfolio-shared manufacturing outcome schema, defined by RFC-002 (`spec3.txt` §4) and
extended by RFC-003 for the test & assembly stage. One schema, no parallel file formats:
every manufacturing stage carries its outcome inside the same
[`OutcomeReport`], discriminated by [`ManufacturingTrack`], exchanged as standalone
(optionally signed) JSON files per spec3 §4.8, and ingested through one `tpt-ai` path.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon). This is the
**canonical home** of these types; the `tpt-ate` repo currently keeps a mirrored copy in
`tpt-ate-aggregate` with identical serde shapes, so outcome files interchange byte-level
until crates publish cross-repo.

## What it implements

- **`OutcomeReport`** — RFC-002 §4.1's verbatim field list: `payload_manifest_id` (ties
  back to the exact outbound payload), `track`, `measured_geometry` (as-built vs.
  as-designed, keyed by *semantic IDs*, not raw coordinates), `electrical_test`,
  `yield_outcome`, `process_notes`, `consent`, `schema_version`, and `signature`.
- **`ManufacturingTrack`** — `Pcb`, `WaferLitho(PatterningTech)` (RFC-002), extended with
  `TestAssembly(TestOutcome)` (RFC-003): the stage's outcome rides inside the track
  variant.
- **`ConsentScope`** — spec §4.3, travelling *inside* the report so the ingestion
  pipeline enforces it automatically instead of relying on policy compliance.
- **`SchemaVersion`** — spec §4.5: simple semver, same major + minor ≤ supported is
  readable, anything else rejected — never silently misinterpreting a changed field.
- **`TestOutcome` / `BinDistribution`** — RFC-003 §2C: per-die bins keyed to the wafer
  map, yield by bin category with §4.4's minimum-cohort rule (buckets smaller than N have
  exact counts withheld at the source), and package-level measurements reusing the
  `ElectricalMeasurement` shape.
- **`WaferDieMap`** — the wafer map format RFC-003's data flow names as a `tpt-silicon`
  deliverable: die-index coordinates carried through unmodified from the layout output.

## Installation

```toml
[dependencies]
tpt-silicon-mfg-schema = "0.1"
```

## Usage

Assemble a test & assembly outcome and round-trip it through the file format:

```rust
use tpt_mfg_schema::{
    ConsentScope, ElectricalMeasurement, ManufacturingTrack, MeasurementQuantity,
    OutcomeReport, SchemaVersion, TestOutcome, WaferDieMap, YieldSummary,
};
use uuid::Uuid;

let report = OutcomeReport {
    payload_manifest_id: Uuid::new_v4(),
    track: ManufacturingTrack::TestAssembly(TestOutcome {
        wafer_map: WaferDieMap::rectangular("W01", 5, 5, 120.0, 160.0),
        bin_summary: Default::default(),
        package_test: vec![ElectricalMeasurement {
            key: "ugi-core-io-link0".into(),
            quantity: MeasurementQuantity::Impedance,
            measured_value: 84.7,
            unit: "ohm".into(),
            passed: true,
        }],
    }),
    measured_geometry: vec![],
    electrical_test: vec![],
    yield_outcome: YieldSummary { total_units: 25, good_units: 23, yield_fraction: 0.92 },
    process_notes: vec![],
    consent: ConsentScope::PrivateBilateral,
    schema_version: SchemaVersion::CURRENT,
    signature: None,
};

let json = serde_json::to_string_pretty(&report)?;
let back: OutcomeReport = serde_json::from_str(&json)?;
assert_eq!(back, report);
```

Applying the §4.4 minimum-cohort rule before the report leaves the fab/OSAT:

```rust
let mut bin_summary = report_outcome.bin_summary;
bin_summary.redact_below_cohort(5);
// Buckets with fewer than 5 dies now publish only a lower bound:
let n = tpt_mfg_schema::BinDistribution::publishable_count(&bin_summary.hard_bins[&10], 5);
```

## Scope and limitations

- Types only — file I/O and ingestion traits live with the producers (`tpt-ate-aggregate`)
  and the `tpt-ai` pipeline; this crate deliberately carries no I/O so every side can
  version its own exchange mechanics against one shared shape.
- `PatterningTech` mirrors RFC-002 §2B's litho backend list; new tracks are additive
  enum variants behind the same schema version gate.

## Testing

`cargo test -p tpt-silicon-mfg-schema` — full-report JSON round-trips (including the
coordinate-entry wafer-map encoding), the schema-version gate, cohort redaction
semantics, and track serialization.

## License

Apache-2.0 — see `LICENSE` in the repository root.

[`OutcomeReport`]: https://docs.rs/tpt-silicon-mfg-schema/latest/tpt_mfg_schema/report/struct.OutcomeReport.html
[`ManufacturingTrack`]: https://docs.rs/tpt-silicon-mfg-schema/latest/tpt_mfg_schema/report/enum.ManufacturingTrack.html
