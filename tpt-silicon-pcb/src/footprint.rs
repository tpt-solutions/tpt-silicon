//! IPC-7351 footprint library and protocol-aware primitives.
//!
//! The minimum viable set today: a handful of 2-pin passive footprints (0402/0603/0805
//! resistors/capacitors, plus a SOT-23). Every footprint here is a parametric `Footprint`
//! keyed by package code — consumers instantiate them with a centre point + rotation and
//! they emit a list of `PcbPrimitive`s that downstream CAM tooling can index.

use serde::{Deserialize, Serialize};
use tpt_silicon_layout::geometry::{Point, Rect};
use tpt_silicon_layout::pcb::{CopperLayer, PadStack, PcbPrimitive};

/// A parametric IPC-7351-style footprint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Footprint {
    pub package: PackageCode,
    pub center: Point,
    pub rotation_deg: f64,
    pub ref_des: String,
    pub value: String,
    pub pin_count: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageCode {
    R0402,
    R0603,
    R0805,
    SOT23,
}

impl PackageCode {
    pub fn name(&self) -> &'static str {
        match self {
            PackageCode::R0402 => "0402",
            PackageCode::R0603 => "0603",
            PackageCode::R0805 => "0805",
            PackageCode::SOT23 => "SOT-23",
        }
    }
}

impl Footprint {
    /// 0402/0603/0805 chip passives — rectangular SMD pads on the top copper layer.
    pub fn chip_passive(package: PackageCode, center: Point, ref_des: impl Into<String>) -> Self {
        Self {
            package,
            center,
            rotation_deg: 0.0,
            ref_des: ref_des.into(),
            value: String::new(),
            pin_count: 2,
        }
    }

    /// Emit the geometry primitives for this footprint (pads + silkscreen outline).
    pub fn primitives(&self) -> Vec<PcbPrimitive> {
        let (pad_w_um, pad_h_um, pitch_um) = match self.package {
            PackageCode::R0402 => (500, 400, 1000),
            PackageCode::R0603 => (800, 700, 1600),
            PackageCode::R0805 => (1000, 900, 2000),
            PackageCode::SOT23 => (700, 500, 1900),
        };

        let mut out = Vec::new();
        // Two pads straddling the centre, with pitch along the X axis. Pad width/length
        // are intentionally in micrometres — convert to nanometres (our layout unit).
        let nm_per_um: i64 = 1000;
        let half = (pitch_um as i64 / 2) * nm_per_um;
        for (i, pin) in (0..self.pin_count).enumerate() {
            let offset = if i == 0 { -half } else { half };
            let pos = Point::new(self.center.x + offset, self.center.y);
            let stack = PadStack::smd(format!("{}.{}", self.ref_des, pin + 1), pad_w_um, pad_h_um);
            out.push(PcbPrimitive::Pad { position: pos, stack, net: String::new() });
        }

        // Silkscreen outline (rect) — silkscreen is a "no copper" layer so we use
        // `Outline` with a layer hint embedded in the package name. The full silkscreen
        // layer map is wired in `tpt-silicon-cam`'s Gerber exporter.
        let body_w = (pitch_um as i64 + pad_w_um as i64) * nm_per_um;
        let body_h = (pad_h_um as i64 + 200) * nm_per_um;
        let outline = Rect::new(
            self.center.x - body_w / 2,
            self.center.y - body_h / 2,
            self.center.x + body_w / 2,
            self.center.y + body_h / 2,
        );
        out.push(PcbPrimitive::Outline(outline));
        out
    }

    /// Per-layer pads — `CopperLayer::Top` only for SMD passives; through-hole parts
    /// would add `Bottom`.
    pub fn copper_layers(&self) -> Vec<CopperLayer> {
        vec![CopperLayer::Top]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_passive_emits_two_pads() {
        let fp = Footprint::chip_passive(PackageCode::R0603, Point::new(0, 0), "R1");
        let prims = fp.primitives();
        let pads: usize = prims.iter().filter(|p| matches!(p, PcbPrimitive::Pad { .. })).count();
        assert_eq!(pads, 2);
        let outlines: usize =
            prims.iter().filter(|p| matches!(p, PcbPrimitive::Outline(_))).count();
        assert_eq!(outlines, 1);
    }

    #[test]
    fn package_codes_have_names() {
        assert_eq!(PackageCode::R0402.name(), "0402");
        assert_eq!(PackageCode::SOT23.name(), "SOT-23");
    }
}
