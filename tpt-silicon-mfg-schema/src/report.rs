//! The `OutcomeReport` message and its supporting types — RFC-002
//! (`spec3.txt`) §4.1's field list verbatim, with §4.3 consent, §4.5
//! schema versioning, and §4.8's standalone-file signature carried
//! in-report.

use crate::outcome::TestOutcome;
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// The shared manufacturing track discriminator (spec3 §4.1:
/// `Pcb | WaferLitho(PatterningTech)`), extended with RFC-003's test &
/// assembly stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ManufacturingTrack {
    /// PCB fabrication (RFC-001 downstream extension).
    Pcb,
    /// Wafer-level patterning; the payload identifies the litho technology
    /// (RFC-002 §2B's backend list).
    WaferLitho(PatterningTech),
    /// Test & assembly (RFC-003): carries the [`TestOutcome`] inside the
    /// track variant — one schema, one ingestion path.
    TestAssembly(TestOutcome),
}

/// Patterning technology, mirroring `tpt-fab-litho`'s pluggable-backend list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PatterningTech {
    Euv,
    DuvMultiPattern,
    Nil,
    Ebeam,
}

/// As-built vs. as-designed geometry, keyed by a semantic ID. spec3 §4.1:
/// everything is keyed against the same semantic IDs the outbound payload
/// used (`FabricLink.id`, footprint IDs, net names) rather than raw
/// coordinates — that's what makes the loop usable for calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometryDeviation {
    /// Semantic key: `FabricLink.id` at fab stage, placement site ID at the
    /// test & assembly stage.
    pub key: String,
    /// Signed magnitude of the deviation, in the stage's native unit
    /// (nanometers for placement geometry).
    pub deviation: f64,
    pub note: String,
}

/// One electrical measurement (spec3 §4.1's `electrical_test` element):
/// impedance/skew/IR-drop keyed to `FabricLink` IDs at the fab stage;
/// package-level measurements keyed the same way at the test & assembly
/// stage, so ingestion and calibration use is identical.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectricalMeasurement {
    /// Semantic key of the measured path.
    pub key: String,
    pub quantity: MeasurementQuantity,
    pub measured_value: f64,
    pub unit: String,
    pub passed: bool,
}

/// What a measurement measures. spec3 names impedance, skew, IR-drop; the
/// test & assembly stage adds leakage and continuity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MeasurementQuantity {
    Impedance,
    Skew,
    IrDrop,
    Leakage,
    Continuity,
}

/// Lot/run-level yield summary (spec3 §4.1's `yield_outcome`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YieldSummary {
    pub total_units: u32,
    pub good_units: u32,
    /// Good / total over tested units.
    pub yield_fraction: f64,
}

/// A deviation observed in process (spec3 §4.1's `process_notes` element).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessDeviation {
    /// Short machine-readable code (e.g. `PLACEMENT_OFFSET_HIGH`).
    pub code: String,
    pub description: String,
}

/// Consent scope travelling *inside* the report (spec3 §4.3, verbatim), so
/// the ingestion pipeline enforces it automatically instead of relying on
/// policy compliance after the fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConsentScope {
    /// Raw data, shared only between this fab and tpt-solutions.
    PrivateBilateral,
    /// Fab-side aggregation only; feeds the shared public model.
    AggregatedContribution,
    /// Outcome tooling used locally, nothing transmitted.
    NoSharing,
}

/// Semver-style schema version (spec3 §4.5): "explicit version negotiation
/// from day one — the ingestion pipeline rejecting or best-effort-migrating
/// unrecognized minor versions, never silently misinterpreting a field that
/// changed meaning between versions."
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SchemaVersion {
    pub major: u32,
    pub minor: u32,
}

impl SchemaVersion {
    /// The version this crate writes.
    pub const CURRENT: SchemaVersion = SchemaVersion { major: 0, minor: 1 };

    /// Same major and a known-or-older minor is readable; anything else is
    /// rejected up front.
    pub fn is_readable_by(&self, ingestor: &SchemaVersion) -> bool {
        self.major == ingestor.major && self.minor <= ingestor.minor
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Detached signature for the offline signed-file mode (spec3 §4.8): the
/// file is valid standalone; verification happens out of band. The
/// file writers neither add nor strip signatures — they carry the field
/// through untouched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signature {
    /// Signature algorithm identifier (e.g. `ed25519`).
    pub algorithm: String,
    /// Opaque signature value (base64 in the JSON encoding).
    pub value: String,
}

/// The RFC-002 §4.1 outcome report, verbatim field list. The one file
/// format for every stage; [`ManufacturingTrack`] discriminates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutcomeReport {
    /// Ties back to the exact SMP/recipe payload sent out for this run.
    pub payload_manifest_id: Uuid,
    pub track: ManufacturingTrack,
    /// As-built vs. as-designed, keyed by semantic ID.
    pub measured_geometry: Vec<GeometryDeviation>,
    /// Electrical results keyed to the same semantic IDs.
    pub electrical_test: Vec<ElectricalMeasurement>,
    pub yield_outcome: YieldSummary,
    pub process_notes: Vec<ProcessDeviation>,
    pub consent: ConsentScope,
    pub schema_version: SchemaVersion,
    /// Present only when the sender signs its offline exports.
    pub signature: Option<Signature>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn litho_track_roundtrips() {
        let track = ManufacturingTrack::WaferLitho(PatterningTech::Euv);
        let json = serde_json::to_string(&track).unwrap();
        assert_eq!(serde_json::from_str::<ManufacturingTrack>(&json).unwrap(), track);
    }
}
