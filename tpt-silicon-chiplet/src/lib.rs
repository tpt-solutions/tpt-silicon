//! Chiplet-first co-design (UCIe).
//!
//! A chiplet package contains one or more die sitting on a silicon
//! interposer. The interposer carries the die-to-die micro-bumps and
//! also the bumps that fan out to the carrier PCB's BGA pads. This
//! crate models the whole stack — die, bumps, interposer, and the
//! carrier-PCB breakout — as one data structure so a single DRC /
//! routing pass can reason about both silicon and PCB in the same loop.
//!
//! The model is deliberately simple: a [`Package`] is a list of
//! [`Die`]s, each with a grid of [`Bump`]s. The [`Bump`]s link to
//! PCB [`tpt_silicon_layout::pcb::Segment`]s when they fan out to the
//! carrier. The carrier-side breakout routing is provided by the
//! caller (typically the result of `tpt-silicon-pcb`'s protocol router).
//!
//! The data structure is serialisable so a chiplet layout can be
//! stored in the same git-native declarative format as the carrier
//! PCB (see phase 8.6 RFC §7).

use serde::{Deserialize, Serialize};
use tpt_silicon_ir::FabricLink;
use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::pcb::{CopperLayer, PcbPrimitive, Segment};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub interposer: Interposer,
    pub dies: Vec<Die>,
    /// Optional: high-speed links between die bumps that must be
    /// length-matched on the interposer. Re-uses the TPT IR
    /// `FabricLink` so the same DRC rules apply.
    pub fabric_links: Vec<FabricLink>,
    /// Breakout traces from interposer-edge bumps to carrier BGA pads.
    /// The carrier itself is described in a separate
    /// `PcbDesign`; this list is the interposer→carrier bridge.
    pub breakouts: Vec<Breakout>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Interposer {
    pub size_um: (u32, u32),
    pub metal_layers: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Die {
    pub name: String,
    pub position_um: (i64, i64),
    pub size_um: (u32, u32),
    pub bumps: Vec<Bump>,
    pub bump_pitch_um: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bump {
    /// Logical name within the die (e.g. "TX_P_0").
    pub name: String,
    /// (x, y) in nanometres on the die's local coordinate frame.
    pub position: Point,
    /// True for differential pair partners; both P and N bumps are
    /// listed and the router length-matches them together.
    pub diff_partner: Option<String>,
    /// Bump physical layer (typically "BUMP").
    pub layer: BumpLayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BumpLayer {
    Bump,
    RdL,
    InterposerMetal(u8),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Breakout {
    pub bump_name: String,
    /// Carrier-side BGA pad position (PCB coordinates, nanometres).
    pub bga_position: Point,
    pub layer: CopperLayer,
    /// Trace segments that route the bump to the BGA pad. May be
    /// empty if the breakout hasn't been routed yet — in which case
    /// downstream DRC will flag an `UNROUTED_BREAKOUT` violation.
    pub segments: Vec<Segment>,
}

impl Package {
    /// Flatten all interposer-layer routes into the carrier PCB's
    /// primitive set. This is the integration point with the existing
    /// `PcbDesign` model — the carrier router treats these as
    /// pre-routed segments and just runs the protocol DRC on them.
    pub fn to_pcb_primitives(&self) -> Vec<PcbPrimitive> {
        let mut out = Vec::new();
        for b in &self.breakouts {
            for s in &b.segments {
                out.push(PcbPrimitive::Trace(s.clone()));
            }
        }
        out
    }

    /// Number of bumps in the package that are part of a differential
    /// pair. Useful for the protocol router to know how many
    /// length-matched segments to plan.
    pub fn diff_pair_bump_count(&self) -> usize {
        self.dies.iter().flat_map(|d| d.bumps.iter()).filter(|b| b.diff_partner.is_some()).count()
    }

    /// List of un-routed breakouts — i.e. those without any
    /// `segments`. Used by the carrier-side DRC to emit
    /// `UNROUTED_BREAKOUT` violations.
    pub fn un_routed_breakouts(&self) -> Vec<&Breakout> {
        self.breakouts.iter().filter(|b| b.segments.is_empty()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bump(name: &str, x: i64, y: i64) -> Bump {
        Bump {
            name: name.into(),
            position: Point::new(x, y),
            diff_partner: None,
            layer: BumpLayer::Bump,
        }
    }

    #[test]
    fn un_routed_breakouts_are_detected() {
        let p = Package {
            name: "demo".into(),
            interposer: Interposer { size_um: (10_000_000, 10_000_000), metal_layers: 4 },
            dies: vec![Die {
                name: "D1".into(),
                position_um: (0, 0),
                size_um: (5_000_000, 5_000_000),
                bump_pitch_um: 50,
                bumps: vec![bump("a", 0, 0)],
            }],
            fabric_links: vec![],
            breakouts: vec![Breakout {
                bump_name: "a".into(),
                bga_position: Point::new(0, 0),
                layer: CopperLayer::Top,
                segments: vec![],
            }],
        };
        assert_eq!(p.un_routed_breakouts().len(), 1);
    }

    #[test]
    fn diff_pair_bumps_counted_correctly() {
        let mut b1 = bump("p", 0, 0);
        b1.diff_partner = Some("n".into());
        let b2 = bump("n", 0, 100);
        let p = Package {
            name: "demo".into(),
            interposer: Interposer { size_um: (1, 1), metal_layers: 1 },
            dies: vec![Die {
                name: "D1".into(),
                position_um: (0, 0),
                size_um: (1, 1),
                bump_pitch_um: 50,
                bumps: vec![b1, b2],
            }],
            fabric_links: vec![],
            breakouts: vec![],
        };
        // The P bump has a diff_partner; the N bump does not (it's the
        // partner, not a partner-of-something-else). So we count 1.
        assert_eq!(p.diff_pair_bump_count(), 1);
    }

    #[test]
    fn pcb_primitives_are_emitted_for_breakouts() {
        let p = Package {
            name: "p".into(),
            interposer: Interposer { size_um: (1, 1), metal_layers: 1 },
            dies: vec![],
            fabric_links: vec![],
            breakouts: vec![Breakout {
                bump_name: "x".into(),
                bga_position: Point::new(0, 0),
                layer: CopperLayer::Top,
                segments: vec![Segment {
                    layer: CopperLayer::Top,
                    width_um: 100,
                    start: Point::new(0, 0),
                    end: Point::new(1_000, 0),
                    net: "N".into(),
                }],
            }],
        };
        assert_eq!(p.to_pcb_primitives().len(), 1);
    }
}
