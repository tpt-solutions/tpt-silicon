//! SMP schema — on-disk JSON shape.
//!
//! The format is intentionally schema-light: a flat top-level object with
//! three sections (`semantic_netlist`, `parametric_rules`, optional
//! `proofs`). Downstream consumers (PcbWay, JLCPCB) parse this and merge
//! it with the Gerbers. We avoid a real FlatBuffers / Protobuf IDL here
//! because JSON is human-inspectable, version-tolerant, and easy to
//! extend in-place when a new fab asks for a new field.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Smp {
    pub version: u32,
    pub design_name: String,
    pub semantic_netlist: SemanticNetlist,
    pub parametric_rules: Vec<crate::ParametricRule>,
    /// Placeholder for the RFC-001 §4 Track 2 formal-proof manifest.
    /// `None` for now — `tpt-telos` doesn't exist in this workspace.
    pub proofs: Option<ProofsRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticNetlist {
    pub components: Vec<ComponentIntent>,
    pub nets: Vec<NetIntent>,
    pub fabric_links: Vec<crate::schema::FabricLinkEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentIntent {
    pub ref_des: String,
    pub footprint: String,
    pub value: String,
    pub placement: PlacementIntent,
    pub thermal: Option<ThermalIntent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacementIntent {
    pub x_mm: f64,
    pub y_mm: f64,
    pub side: BoardSide,
    pub rotation_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoardSide {
    Top,
    Bottom,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalIntent {
    pub max_junction_c: f64,
    pub power_w: f64,
    pub thermal_pad: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetIntent {
    pub name: String,
    pub net_class: NetClass,
    /// Net-class-specific rules are looked up from the design's
    /// `parametric_rules` list.
    pub rule_ref: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NetClass {
    Power,
    Ground,
    Signal,
    HighSpeed,
    Differential,
    Clock,
}

/// Flattened re-export of [`crate::FabricLink`] for SMP transport — the
/// link data is already serialisable, but wrapping it here means a fab
/// can parse `smp.proof.semantic_netlist.fabric_links[]` without
/// depending on the TPT IR crate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricLinkEntry {
    pub id: String,
    pub source_pin: String,
    pub target_pin: String,
    pub protocol: String,
    pub constraints: FabricConstraintsEntry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricConstraintsEntry {
    pub max_skew_ps: f64,
    pub target_impedance_ohms: f64,
    pub min_bandwidth_gbps: f64,
    pub max_length_mm: f64,
    pub diff_pair_pitch_um: u32,
    pub trace_width_um: u32,
}

impl From<&tpt_silicon_ir::FabricLink> for FabricLinkEntry {
    fn from(l: &tpt_silicon_ir::FabricLink) -> Self {
        Self {
            id: l.id.clone(),
            source_pin: l.source_pin.clone(),
            target_pin: l.target_pin.clone(),
            protocol: format!("{:?}", l.protocol),
            constraints: FabricConstraintsEntry {
                max_skew_ps: l.constraints.max_skew_ps,
                target_impedance_ohms: l.constraints.target_impedance_ohms,
                min_bandwidth_gbps: l.constraints.min_bandwidth_gbps,
                max_length_mm: l.constraints.max_length_mm,
                diff_pair_pitch_um: l.constraints.diff_pair_pitch_um,
                trace_width_um: l.constraints.trace_width_um,
            },
        }
    }
}

/// Placeholder for the formal-proof manifest. Kept as `Option` so adding
/// the field later doesn't break on-disk compatibility.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProofsRef {
    pub telos_version: u32,
    /// External reference to the proof (CID, URL, …) — content lives
    /// outside the SMP.
    pub uri: String,
}

pub type SmpPayload = Smp;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smp_round_trips() {
        let s = Smp {
            version: 1,
            design_name: "demo".into(),
            semantic_netlist: SemanticNetlist {
                components: vec![],
                nets: vec![],
                fabric_links: vec![],
            },
            parametric_rules: vec![],
            proofs: None,
        };
        let j = serde_json::to_string(&s).unwrap();
        let back: Smp = serde_json::from_str(&j).unwrap();
        assert_eq!(s, back);
    }
}
