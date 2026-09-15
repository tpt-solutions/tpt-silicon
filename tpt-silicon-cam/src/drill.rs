//! Excellon NC drill exporter.
//!
//! One `.drl` file containing every drill hit grouped by tool. Excellon is the
//! long-standing PCB CAM standard: header defines tools (T1, T2, …), then a
//! stream of `X<coord>Y<coord>` hits per tool.

use std::collections::BTreeMap;
use std::fmt::Write;

use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::pcb::PcbPrimitive;

use crate::{CamError, ManufacturingBundle, PcbDesign};

#[derive(Debug, Clone)]
pub struct DrillHit {
    pub point: Point,
    pub diameter_um: u32,
}

pub fn collect_hits(design: &PcbDesign) -> Vec<DrillHit> {
    let mut hits = Vec::new();
    for p in &design.primitives {
        match p {
            PcbPrimitive::Via { position, stack, .. } => {
                hits.push(DrillHit { point: *position, diameter_um: stack.drill_diameter_um });
            }
            PcbPrimitive::Pad { position, stack, .. } => {
                if let Some(drill) = stack.drill_diameter_um {
                    hits.push(DrillHit { point: *position, diameter_um: drill });
                }
            }
            _ => {}
        }
    }
    hits
}

/// Render an Excellon-2 file. Tools are assigned in ascending diameter order
/// (so T1 = smallest).
pub fn export(design: &PcbDesign) -> Result<String, CamError> {
    let hits = collect_hits(design);
    let mut by_diameter: BTreeMap<u32, Vec<Point>> = BTreeMap::new();
    for h in hits {
        by_diameter.entry(h.diameter_um).or_default().push(h.point);
    }

    let mut s = String::new();
    s.push_str("M48\n");
    s.push_str("; Drill file\n");
    s.push_str("FMAT,2\n");
    s.push_str("INCH,LZ\n");
    s.push_str("%\n");

    let mut tool_for_diameter: BTreeMap<u32, u32> = BTreeMap::new();
    for (i, diam) in by_diameter.keys().enumerate() {
        let tool = (i + 1) as u32;
        tool_for_diameter.insert(*diam, tool);
        let inch = *diam as f64 / 25_400.0;
        let _ = writeln!(s, "T{tool}C{inch:.6}");
    }

    s.push_str("%\nG05\n");

    for (diam, points) in &by_diameter {
        let tool = tool_for_diameter[diam];
        let _ = writeln!(s, "T{tool}");
        for p in points {
            // Excellon INCH,LZ uses raw integer 6-decimal inch units = 1e-6 inch.
            // 1 inch = 25_400_000 nm (since 1 inch = 25.4 mm = 25_400_000 nm? no: 25.4mm=25,400,000 nm? no.)
            // Actually: 1 inch = 25.4 mm = 25_400_000 nm? Let's compute: 25.4 mm × 1_000_000 nm/mm = 25_400_000 nm. Yes.
            // So nm → inch*1e6: nm × (1e6/25_400_000) = nm/25.4.
            let x_in = p.x as f64 / 25.4;
            let y_in = p.y as f64 / 25.4;
            let _ = writeln!(s, "X{x_in:.0}Y{y_in:.0}");
        }
    }

    s.push_str("M30\n");
    Ok(s)
}

pub fn export_all(design: &PcbDesign) -> Result<ManufacturingBundle, CamError> {
    let mut bundle = ManufacturingBundle::default();
    let body = export(design)?;
    bundle.push(format!("{}.drl", design.name), body);
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;
    use tpt_silicon_layout::pcb::{PadStack, Stackup, ViaStack};

    #[test]
    fn collects_pad_and_via_drills() {
        let s = Stackup::fr4_4layer();
        let mut d = PcbDesign::new("board", s, Rect::new(0, 0, 10_000_000, 10_000_000));
        d.add_primitive(PcbPrimitive::Pad {
            position: Point::new(1_000_000, 2_000_000),
            stack: PadStack::tht("P1", 1500, 800),
            net: "GND".into(),
        });
        d.add_primitive(PcbPrimitive::Via {
            position: Point::new(3_000_000, 4_000_000),
            stack: ViaStack::standard(300, 600),
            net: "VCC".into(),
        });
        d.add_primitive(PcbPrimitive::Outline(d.outline));

        let hits = collect_hits(&d);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().any(|h| h.diameter_um == 800));
        assert!(hits.iter().any(|h| h.diameter_um == 300));
    }

    #[test]
    fn excellon_groups_by_tool() {
        let s = Stackup::fr4_4layer();
        let mut d = PcbDesign::new("board", s, Rect::new(0, 0, 10_000_000, 10_000_000));
        d.add_primitive(PcbPrimitive::Pad {
            position: Point::new(1_000_000, 2_000_000),
            stack: PadStack::tht("P1", 1500, 800),
            net: "GND".into(),
        });
        let body = export(&d).unwrap();
        assert!(body.contains("M48"));
        assert!(body.contains("T1C"));
        assert!(body.contains("M30"));
    }
}
