//! Component Placement List (pick-and-place) CSV exporter.
//!
//! Outputs `design.CPL.csv` with one row per placed part: designator, X, Y, side,
//! rotation. Columns match the JLCPCB / PCBWay convention.

use std::fmt::Write;

use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::pcb::PcbPrimitive;

use crate::{ManufacturingBundle, PcbDesign};

const HEADER: &str = "Designator,Val,Package,MidX,MidY,Rotation,Side\n";

/// Pick-and-place hit. Origin is in nanometres; rotation in degrees.
#[derive(Debug, Clone)]
pub struct Placement {
    pub ref_des: String,
    pub value: String,
    pub footprint: String,
    pub midpoint: Point,
    pub rotation_deg: f64,
    pub side: Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
}

impl Side {
    pub fn as_str(&self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }
}

/// Compute one placement per pad cluster that has 2+ pads with the same net prefix.
pub fn collect(design: &PcbDesign) -> Vec<Placement> {
    // Simple heuristic: for every pair of pads sharing a net prefix like "R1." or
    // "U3." we emit a single placement row at the midpoint. This is a stand-in
    // for proper part-graph integration — production would parse parts[] and
    // emit one row per designator.
    let mut by_prefix: std::collections::BTreeMap<String, Vec<(Point, String)>> =
        std::collections::BTreeMap::new();
    for p in &design.primitives {
        if let PcbPrimitive::Pad { position, stack, .. } = p {
            if let Some((prefix, _)) = stack.name.split_once('.') {
                by_prefix
                    .entry(prefix.to_string())
                    .or_default()
                    .push((*position, prefix.to_string()));
            }
            let _ = (position, stack);
        }
    }

    let mut out = Vec::new();
    for (prefix, pads) in by_prefix {
        if pads.len() < 2 {
            continue;
        }
        let n = pads.len() as i64;
        let cx = pads.iter().map(|p| p.0.x).sum::<i64>() / n;
        let cy = pads.iter().map(|p| p.0.y).sum::<i64>() / n;
        let value = design.parts.get(&prefix).map(|p| p.value.clone()).unwrap_or_default();
        let footprint = design.parts.get(&prefix).map(|p| p.footprint.clone()).unwrap_or_default();
        out.push(Placement {
            ref_des: prefix.clone(),
            value,
            footprint,
            midpoint: Point::new(cx, cy),
            rotation_deg: 0.0,
            side: Side::Top,
        });
    }
    out
}

pub fn export(design: &PcbDesign) -> String {
    let placements = collect(design);
    let mut out = String::new();
    out.push_str(HEADER);
    for pl in placements {
        let x_mm = pl.midpoint.x as f64 / 1_000_000.0;
        let y_mm = pl.midpoint.y as f64 / 1_000_000.0;
        let _ = writeln!(
            out,
            "{},{},{},{:.4},{:.4},{},{}",
            pl.ref_des,
            pl.value,
            pl.footprint,
            x_mm,
            y_mm,
            pl.rotation_deg,
            pl.side.as_str()
        );
    }
    out
}

pub fn export_all(design: &PcbDesign) -> ManufacturingBundle {
    let mut b = ManufacturingBundle::default();
    b.push(format!("{}.CPL.csv", design.name), export(design));
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;
    use tpt_silicon_layout::pcb::{PadStack, Stackup};

    #[test]
    fn emits_one_row_per_designator() {
        let s = Stackup::fr4_4layer();
        let mut d = PcbDesign::new("b", s, Rect::new(0, 0, 10_000_000, 10_000_000));
        d.add_primitive(PcbPrimitive::Pad {
            position: Point::new(1_000_000, 1_000_000),
            stack: PadStack::smd("R1.1", 500, 300),
            net: "VCC".into(),
        });
        d.add_primitive(PcbPrimitive::Pad {
            position: Point::new(2_000_000, 1_000_000),
            stack: PadStack::smd("R1.2", 500, 300),
            net: "GND".into(),
        });
        let csv = export(&d);
        let body: Vec<&str> = csv.lines().skip(1).collect();
        assert_eq!(body.len(), 1);
        assert!(csv.contains("R1"));
    }

    #[test]
    fn empty_design_yields_header() {
        let d = PcbDesign::new(
            "b",
            tpt_silicon_layout::pcb::Stackup::fr4_4layer(),
            tpt_silicon_layout::geometry::Rect::new(0, 0, 10_000_000, 10_000_000),
        );
        let csv = export(&d);
        assert_eq!(csv, HEADER);
    }
}
