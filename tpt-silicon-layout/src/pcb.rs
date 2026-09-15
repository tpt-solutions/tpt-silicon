//! PCB stackup engine and geometry primitives (traces, vias, pads, polygon pours).
//!
//! This sits alongside the silicon layout model — coordinates are still nanometers, but
//! the primitive set is PCB-shaped: traces are segments on a copper layer, vias span a
//! `ViaStack`, pads are `PadStack`s, and polygon pours are filled regions. They're
//! tagged with the `PcbLayer` they live on so downstream CAM exporters (Gerber, drill)
//! can route them into the correct output files.

use serde::{Deserialize, Serialize};

use crate::geometry::{Point, Polygon, Rect};

/// A copper layer in a PCB stackup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CopperLayer {
    Top,
    Inner(u16),
    Bottom,
}

impl CopperLayer {
    pub fn index(&self, total: u16) -> u16 {
        match self {
            CopperLayer::Top => 0,
            CopperLayer::Inner(i) => *i,
            CopperLayer::Bottom => total.saturating_sub(1),
        }
    }

    pub fn name(&self) -> String {
        match self {
            CopperLayer::Top => "F.Cu".into(),
            CopperLayer::Bottom => "B.Cu".into(),
            CopperLayer::Inner(i) => format!("In{i}.Cu"),
        }
    }
}

/// A dielectric or copper layer in the stackup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StackupLayer {
    Copper { layer: CopperLayer, thickness_um: f64, weight_oz: f64 },
    Prepreg { thickness_um: f64, dielectric_constant: f64 },
    Core { thickness_um: f64, dielectric_constant: f64 },
    Soldermask { side: MaskSide, thickness_um: f64 },
    Silkscreen { side: MaskSide },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaskSide {
    Top,
    Bottom,
}

/// A PCB stackup — list of layers top-to-bottom with total dielectric/copper budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stackup {
    pub name: String,
    pub layers: Vec<StackupLayer>,
}

impl Stackup {
    /// 4-layer FR4 baseline: top copper, prepreg, inner copper pair, core, inner copper pair,
    /// prepreg, bottom copper, with top/bottom soldermask + silkscreen.
    pub fn fr4_4layer() -> Self {
        Self {
            name: "FR4 4-layer".into(),
            layers: vec![
                StackupLayer::Soldermask { side: MaskSide::Top, thickness_um: 25.0 },
                StackupLayer::Silkscreen { side: MaskSide::Top },
                StackupLayer::Copper {
                    layer: CopperLayer::Top,
                    thickness_um: 35.0,
                    weight_oz: 1.0,
                },
                StackupLayer::Prepreg { thickness_um: 200.0, dielectric_constant: 4.2 },
                StackupLayer::Copper {
                    layer: CopperLayer::Inner(1),
                    thickness_um: 35.0,
                    weight_oz: 1.0,
                },
                StackupLayer::Core { thickness_um: 1000.0, dielectric_constant: 4.5 },
                StackupLayer::Copper {
                    layer: CopperLayer::Inner(2),
                    thickness_um: 35.0,
                    weight_oz: 1.0,
                },
                StackupLayer::Prepreg { thickness_um: 200.0, dielectric_constant: 4.2 },
                StackupLayer::Copper {
                    layer: CopperLayer::Bottom,
                    thickness_um: 35.0,
                    weight_oz: 1.0,
                },
                StackupLayer::Silkscreen { side: MaskSide::Bottom },
                StackupLayer::Soldermask { side: MaskSide::Bottom, thickness_um: 25.0 },
            ],
        }
    }

    pub fn copper_layers(&self) -> Vec<CopperLayer> {
        self.layers
            .iter()
            .filter_map(|l| match l {
                StackupLayer::Copper { layer, .. } => Some(*layer),
                _ => None,
            })
            .collect()
    }

    pub fn board_thickness_um(&self) -> f64 {
        self.layers
            .iter()
            .map(|l| match l {
                StackupLayer::Copper { thickness_um, .. } => *thickness_um,
                StackupLayer::Prepreg { thickness_um, .. } => *thickness_um,
                StackupLayer::Core { thickness_um, .. } => *thickness_um,
                StackupLayer::Soldermask { thickness_um, .. } => *thickness_um,
                StackupLayer::Silkscreen { .. } => 10.0,
            })
            .sum()
    }
}

/// A through-hole via connecting a set of copper layers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViaStack {
    pub layers: Vec<CopperLayer>,
    pub drill_diameter_um: u32,
    pub pad_diameter_um: u32,
    pub annular_ring_um: u32,
}

impl ViaStack {
    pub fn standard(drill_um: u32, pad_um: u32) -> Self {
        let ring = (pad_um.saturating_sub(drill_um)) / 2;
        Self {
            layers: vec![CopperLayer::Top, CopperLayer::Bottom],
            drill_diameter_um: drill_um,
            pad_diameter_um: pad_um,
            annular_ring_um: ring,
        }
    }
}

/// A surface-mount or through-hole pad defined per layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PadStack {
    pub name: String,
    pub layers: Vec<CopperLayer>,
    pub top_diameter_um: u32,
    pub bottom_diameter_um: u32,
    pub drill_diameter_um: Option<u32>,
}

impl PadStack {
    pub fn smd(name: impl Into<String>, width_um: u32, height_um: u32) -> Self {
        Self {
            name: name.into(),
            layers: vec![CopperLayer::Top],
            top_diameter_um: width_um,
            bottom_diameter_um: height_um,
            drill_diameter_um: None,
        }
    }

    pub fn tht(name: impl Into<String>, pad_um: u32, drill_um: u32) -> Self {
        Self {
            name: name.into(),
            layers: vec![CopperLayer::Top, CopperLayer::Bottom],
            top_diameter_um: pad_um,
            bottom_diameter_um: pad_um,
            drill_diameter_um: Some(drill_um),
        }
    }
}

/// A PCB trace segment on a single copper layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub layer: CopperLayer,
    pub width_um: u32,
    pub start: Point,
    pub end: Point,
    pub net: String,
}

/// A polygon pour (copper region) on a single layer, used for ground/power planes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolygonPour {
    pub layer: CopperLayer,
    pub net: String,
    pub polygon: Polygon,
    pub thermal_relief: bool,
}

/// All PCB primitives live in one enum so callers (CAM exporters, DRC) can iterate a
/// single index. Layer/dataclass use the Gerber-style u16 pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PcbPrimitive {
    Trace(Segment),
    Via { position: Point, stack: ViaStack, net: String },
    Pad { position: Point, stack: PadStack, net: String },
    PolygonPour(PolygonPour),
    Outline(Rect),
}

impl PcbPrimitive {
    /// Gerber layer index (matches KiCad: F.Cu=0, In1.Cu=1, ..., B.Cu=n).
    pub fn gerber_layer(&self, total_copper: u16) -> Option<u16> {
        let cu = match self {
            PcbPrimitive::Trace(s) => s.layer,
            PcbPrimitive::Via { stack, .. } => stack.layers.first().copied()?,
            PcbPrimitive::Pad { stack, .. } => stack.layers.first().copied()?,
            PcbPrimitive::PolygonPour(p) => p.layer,
            PcbPrimitive::Outline(_) => return None,
        };
        Some(cu.index(total_copper))
    }

    /// Reference designator — empty string for traces/vias/pours that aren't tied to a part.
    pub fn designator(&self) -> &str {
        match self {
            PcbPrimitive::Pad { .. } | PcbPrimitive::Via { .. } => "",
            _ => "",
        }
    }

    /// Footprint net name (empty when unassigned).
    pub fn net(&self) -> &str {
        match self {
            PcbPrimitive::Trace(s) => &s.net,
            PcbPrimitive::Via { net, .. } => net,
            PcbPrimitive::Pad { net, .. } => net,
            PcbPrimitive::PolygonPour(p) => &p.net,
            PcbPrimitive::Outline(_) => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr4_4layer_stackup_has_4_copper_layers() {
        let s = Stackup::fr4_4layer();
        assert_eq!(s.copper_layers().len(), 4);
        let thick = s.board_thickness_um();
        assert!(thick > 1500.0 && thick < 2000.0, "got {thick}");
    }

    #[test]
    fn copper_layer_indices() {
        assert_eq!(CopperLayer::Top.index(4), 0);
        assert_eq!(CopperLayer::Inner(2).index(4), 2);
        assert_eq!(CopperLayer::Bottom.index(4), 3);
    }

    #[test]
    fn via_stack_annular_ring() {
        let v = ViaStack::standard(300, 600);
        assert_eq!(v.annular_ring_um, 150);
    }

    #[test]
    fn pad_stack_kinds() {
        let smd = PadStack::smd("A", 500, 300);
        assert!(smd.drill_diameter_um.is_none());
        let tht = PadStack::tht("B", 1500, 800);
        assert_eq!(tht.drill_diameter_um, Some(800));
    }

    #[test]
    fn primitive_gerber_layer_mapping() {
        let total = 4;
        let trace = PcbPrimitive::Trace(Segment {
            layer: CopperLayer::Top,
            width_um: 200,
            start: Point::new(0, 0),
            end: Point::new(1_000_000, 0),
            net: "VCC".into(),
        });
        assert_eq!(trace.gerber_layer(total), Some(0));
        assert_eq!(trace.net(), "VCC");
    }
}
