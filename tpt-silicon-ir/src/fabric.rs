//! Fabric / protocol-aware data model for high-speed links.
//!
//! A `FabricLink` captures the *logical* and *physical* requirements of a
//! point-to-point serial link (PCIe, CXL, UCIe, etc.) that can't be expressed
//! with a plain PCB net. The router (`tpt-silicon-pcb::router`) reads these
//! to enforce length matching, impedance control, and differential-pair
//! spacing; the DRC extension (`tpt-silicon-drc::protocol`) reads them to
//! verify the routed design actually meets the constraints.
//!
//! Stored in TPT IR (the `Fabric` node) so a single source of truth flows
//! from HDL → synth → place → route → DRC → CAM without each tool needing
//! its own protocol metadata parser.

use serde::{Deserialize, Serialize};

/// The high-speed protocol a link uses — selects the *kind* of constraints
/// checked (PCIe needs skew matching, CXL needs flit alignment, UCIe needs
/// bump pitch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProtocolType {
    PcieGen5,
    Cxl2_0,
    Ucie,
    Ddr5,
    Ethernet100G,
    Custom,
}

/// Logical / functional classification of a link — informs the router
/// about QoS, ordering, and error-recovery semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogicalType {
    ZeroCopyDma,
    MoeInterconnect,
    CoherentMemory,
    StreamingIo,
    Control,
}

/// Physical / electrical constraints for a link. The router tries to
/// satisfy all of these simultaneously; the DRC extension reports which
/// ones are violated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricConstraints {
    /// Maximum intra-pair skew in picoseconds.
    pub max_skew_ps: f64,
    /// Target differential impedance (ohms). 85 / 90 / 100 are common.
    pub target_impedance_ohms: f64,
    /// Minimum aggregate bandwidth (Gbps). The router uses this as a hint
    /// to keep traces short when many parallel links are in flight.
    pub min_bandwidth_gbps: f64,
    /// Maximum stub length (millimetres) for breakouts.
    pub max_stub_mm: f64,
    /// Maximum total length (millimetres).
    pub max_length_mm: f64,
    /// Differential-pair inner spacing (micrometres).
    pub diff_pair_pitch_um: u32,
    /// Single-ended trace width (micrometres) for impedance targeting.
    pub trace_width_um: u32,
}

impl FabricConstraints {
    /// Sensible default for a generic PCIe Gen 5 x1 link.
    pub fn pcie_gen5() -> Self {
        Self {
            max_skew_ps: 5.0,
            target_impedance_ohms: 85.0,
            min_bandwidth_gbps: 32.0,
            max_stub_mm: 0.5,
            max_length_mm: 200.0,
            diff_pair_pitch_um: 200,
            trace_width_um: 100,
        }
    }
}

/// A fabric link between two pins. `source_pin` / `target_pin` are
/// reference designators or instance-port names — the router is responsible
/// for resolving them to physical coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricLink {
    pub id: String,
    pub source_pin: String,
    pub target_pin: String,
    pub protocol: ProtocolType,
    pub logical: LogicalType,
    pub constraints: FabricConstraints,
    /// For differential links: the net name of the P trace; the N trace
    /// is conventionally the same name with `_n` appended. `None` for
    /// single-ended.
    pub diff_p_net: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcie_gen5_defaults_are_reasonable() {
        let c = FabricConstraints::pcie_gen5();
        assert!(c.max_skew_ps > 0.0);
        assert_eq!(c.target_impedance_ohms, 85.0);
    }

    #[test]
    fn fabric_link_round_trip() {
        let l = FabricLink {
            id: "L0".into(),
            source_pin: "U1.P1".into(),
            target_pin: "U2.P1".into(),
            protocol: ProtocolType::PcieGen5,
            logical: LogicalType::ZeroCopyDma,
            constraints: FabricConstraints::pcie_gen5(),
            diff_p_net: Some("PCIe_TX_P".into()),
        };
        let s = serde_json::to_string(&l).unwrap();
        let back: FabricLink = serde_json::from_str(&s).unwrap();
        assert_eq!(l, back);
    }
}
