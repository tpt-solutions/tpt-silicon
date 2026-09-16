//! `tpt-silicon-mfg-schema` — the portfolio-shared manufacturing outcome schema,
//! defined by RFC-002 (`spec3.txt` §4) and extended by RFC-003 for the test
//! & assembly stage.
//!
//! This is the **canonical home** of these types: `OutcomeReport` and its
//! supporting types were specified here (spec3 §4.1) but first materialized
//! as code in the `tpt-ate` repo, which currently keeps a mirrored copy
//! (with identical serde shapes, so outcome files interchange) until crates
//! are published cross-repo.
//!
//! One schema, no parallel file formats: every manufacturing stage carries
//! its outcome inside the same [`OutcomeReport`], discriminated by
//! [`ManufacturingTrack`], exchanged as standalone (optionally signed)
//! files per spec3 §4.8, and ingested through one `tpt-ai` path.

pub mod outcome;
pub mod report;
pub mod wafer;

pub use outcome::{BinCount, BinDistribution, TestOutcome};
pub use report::{
    ConsentScope, ElectricalMeasurement, GeometryDeviation, ManufacturingTrack,
    MeasurementQuantity, OutcomeReport, PatterningTech, ProcessDeviation, SchemaVersion, Signature,
    YieldSummary,
};
pub use wafer::{DieCoord, DieState, DieTestOutcome, WaferDieMap};

#[cfg(test)]
mod tests {
    use super::*;

    /// The full report shape round-trips through JSON — the file format
    /// fabs/OSATs actually send (spec3 §4.8 offline mode).
    #[test]
    fn outcome_report_json_roundtrip() {
        let report = OutcomeReport {
            payload_manifest_id: uuid::Uuid::nil(),
            track: ManufacturingTrack::TestAssembly(TestOutcome::empty()),
            measured_geometry: vec![GeometryDeviation {
                key: "s_core".into(),
                deviation: 12.0,
                note: String::new(),
            }],
            electrical_test: vec![ElectricalMeasurement {
                key: "ugi_link_0".into(),
                quantity: MeasurementQuantity::Impedance,
                measured_value: 84.6,
                unit: "ohm".into(),
                passed: true,
            }],
            yield_outcome: YieldSummary { total_units: 25, good_units: 23, yield_fraction: 0.92 },
            process_notes: vec![],
            consent: ConsentScope::PrivateBilateral,
            schema_version: SchemaVersion::CURRENT,
            signature: None,
        };
        let json = serde_json::to_string_pretty(&report).expect("serialize");
        let back: OutcomeReport = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, report);
    }

    #[test]
    fn schema_version_gate_follows_rfc002_4_5() {
        let current = SchemaVersion::CURRENT;
        // Same major, older or equal minor: readable.
        assert!(SchemaVersion { major: 0, minor: 0 }.is_readable_by(&current));
        assert!(SchemaVersion { major: 0, minor: 1 }.is_readable_by(&current));
        // Newer minor or new major: rejected (never silently misinterpreted).
        assert!(!SchemaVersion { major: 0, minor: 2 }.is_readable_by(&current));
        assert!(!SchemaVersion { major: 1, minor: 0 }.is_readable_by(&current));
    }
}
