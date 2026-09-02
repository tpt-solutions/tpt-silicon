//! Gerber (RS-274X) exporter — produces one `.gbr` file per copper layer, plus
//! soldermask, silkscreen, and outline files.
//!
//! RS-274X is a vector format: an aperture dictionary (one or more named shapes
//! with primitive codes), then `D01` (interpolate/stroke), `D02` (move), `D03`
//! (flash) draw commands. Coordinates are integer mils in legacy mode — we use
//! millimetres with 6-decimal precision (the modern KiCad / Altium default).
//!
//! We don't emit Gerber X2 attribute commands yet — that's a polish item.

use std::fmt::Write;

use tpt_silicon_layout::geometry::{Point, Rect};
use tpt_silicon_layout::pcb::{
    CopperLayer, PadStack, PcbPrimitive, PolygonPour, Segment, Stackup, ViaStack,
};

use crate::{CamError, ManufacturingBundle, PcbDesign};

/// Gerber output unit: millimetres with 6 decimals (KiCad default).
const GERBER_HEADER: &str = "%FSLAX46Y46*%\n%MOMM*%\n";

/// Aperture dictionary for a single Gerber file. Apertures are referenced by
/// `D<n>` codes — we assign one per shape we use so the draw stream stays simple.
#[derive(Debug, Default)]
pub struct Apertures {
    /// `(d_code, name, macro_or_shape_def)`
    defs: Vec<(u32, String, String)>,
}

impl Apertures {
    fn add(&mut self, name: &str, def: String) -> u32 {
        if let Some((d, _, _)) = self.defs.iter().find(|(_, n, _)| n == name) {
            return *d;
        }
        let d = 10 + self.defs.len() as u32;
        self.defs.push((d, name.into(), def));
        d
    }

    fn header(&self) -> String {
        let mut s = String::new();
        for (d, _, def) in &self.defs {
            writeln!(s, "%AD D{d}*").unwrap();
            s.push_str(def);
            s.push_str("%\n");
        }
        s
    }
}

/// Render a Gerber file for one logical layer.
pub fn export_layer(
    design: &PcbDesign,
    layer: LayerKind,
    apertures: &mut Apertures,
) -> Result<String, CamError> {
    let total_copper = design.copper_layers().len() as u16;
    let mut body = String::new();
    body.push_str(&format!("%LN{lname}*%\n", lname = layer.gerber_name()));
    body.push_str(GERBER_HEADER);

    let mut layer_prims: Vec<&PcbPrimitive> = Vec::new();
    for p in &design.primitives {
        let include = match layer {
            LayerKind::Copper(cu) => p.gerber_layer(total_copper) == Some(cu.index(total_copper)),
            LayerKind::MaskTop | LayerKind::SilkTop | LayerKind::Outline => matches!(
                (layer, p),
                (LayerKind::MaskTop | LayerKind::SilkTop, _)
                    | (LayerKind::Outline, PcbPrimitive::Outline(_))
            ),
            LayerKind::MaskBottom | LayerKind::SilkBottom => false,
        };
        if include {
            layer_prims.push(p);
        }
    }

    for p in layer_prims {
        match p {
            PcbPrimitive::Trace(s) => write_trace(s, apertures, &mut body),
            PcbPrimitive::Pad { position, stack, .. } => {
                write_pad(*position, stack, apertures, &mut body)
            }
            PcbPrimitive::Via { position, stack, .. } => {
                write_via(*position, stack, apertures, &mut body)
            }
            PcbPrimitive::PolygonPour(pp) => write_polygon(pp, apertures, &mut body),
            PcbPrimitive::Outline(r) => write_outline(r, apertures, &mut body),
        }
    }

    body.push_str("M02*\n");

    let mut out = String::new();
    out.push_str(&apertures.header());
    out.push_str(&body);
    Ok(out)
}

/// Logical layer — copper layer + mask/silk/outline layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    Copper(CopperLayer),
    MaskTop,
    MaskBottom,
    SilkTop,
    SilkBottom,
    Outline,
}

impl LayerKind {
    pub fn gerber_name(&self) -> String {
        match self {
            LayerKind::Copper(c) => c.name(),
            LayerKind::MaskTop => "F.Mask".into(),
            LayerKind::MaskBottom => "B.Mask".into(),
            LayerKind::SilkTop => "F.SilkS".into(),
            LayerKind::SilkBottom => "B.SilkS".into(),
            LayerKind::Outline => "Edge.Cuts".into(),
        }
    }

    pub fn filename(&self, design: &PcbDesign) -> String {
        format!("{}.{}", design.name, self.gerber_name())
    }

    pub fn all(stackup: &Stackup) -> Vec<LayerKind> {
        let mut out: Vec<LayerKind> =
            stackup.copper_layers().into_iter().map(LayerKind::Copper).collect();
        out.push(LayerKind::MaskTop);
        out.push(LayerKind::MaskBottom);
        out.push(LayerKind::SilkTop);
        out.push(LayerKind::SilkBottom);
        out.push(LayerKind::Outline);
        out
    }
}

fn write_trace(seg: &Segment, ap: &mut Apertures, out: &mut String) {
    let d = ap.add("trace", format!("{},X{}*", circle_aperture(seg.width_um), seg.width_um));
    let _ = writeln!(out, "D{d}*");
    move_to(seg.start, out);
    let _ = writeln!(out, "D01*");
    line_to(seg.end, out);
    let _ = writeln!(out, "D02*");
}

fn write_pad(pos: Point, stack: &PadStack, ap: &mut Apertures, out: &mut String) {
    let d = ap.add(
        "pad",
        format!(
            "{},X{}Y{}*",
            circle_aperture(stack.top_diameter_um),
            stack.top_diameter_um,
            stack.bottom_diameter_um
        ),
    );
    let _ = writeln!(out, "D{d}*");
    move_to(pos, out);
    let _ = writeln!(out, "D03*");
}

fn write_via(pos: Point, stack: &ViaStack, ap: &mut Apertures, out: &mut String) {
    let d = ap.add(
        "via",
        format!("{},X{}*", circle_aperture(stack.pad_diameter_um), stack.pad_diameter_um),
    );
    let _ = writeln!(out, "D{d}*");
    move_to(pos, out);
    let _ = writeln!(out, "D03*");
}

fn write_polygon(pp: &PolygonPour, ap: &mut Apertures, out: &mut String) {
    if pp.polygon.vertices.is_empty() {
        return;
    }
    let d = ap.add("pour", format!("{},X0*", region_aperture()));
    let _ = writeln!(out, "D{d}*");
    move_to(pp.polygon.vertices[0], out);
    let _ = writeln!(out, "D02*");
    for v in &pp.polygon.vertices {
        line_to(*v, out);
        let _ = writeln!(out, "D01*");
    }
}

fn write_outline(r: &Rect, ap: &mut Apertures, out: &mut String) {
    let d = ap.add("outline", format!("{},X0*", region_aperture()));
    let _ = writeln!(out, "D{d}*");
    move_to(Point::new(r.lo.x, r.lo.y), out);
    let _ = writeln!(out, "D02*");
    for corner in [
        Point::new(r.hi.x, r.lo.y),
        Point::new(r.hi.x, r.hi.y),
        Point::new(r.lo.x, r.hi.y),
        Point::new(r.lo.x, r.lo.y),
    ] {
        line_to(corner, out);
        let _ = writeln!(out, "D01*");
    }
}

fn circle_aperture(diameter_um: u32) -> String {
    format!("C,{},X{}", diameter_um as f64 / 1000.0, diameter_um as f64 / 1000.0)
}

fn region_aperture() -> String {
    "C,0*".to_string()
}

fn move_to(p: Point, out: &mut String) {
    let (x, y) = mm(p);
    let _ = writeln!(out, "X{x}Y{y}D02*");
}

fn line_to(p: Point, out: &mut String) {
    let (x, y) = mm(p);
    let _ = writeln!(out, "X{x}Y{y}D01*");
}

/// Convert a layout `Point` (nanometres) to a Gerber (X*Y*) string with 6-decimal mm.
/// `tpt-silicon-layout` stores geometry in nanometres. With `MOMM*` and `FSLAX46Y46`
/// the X/Y command integers represent mm × 10⁻⁶, so nm → mm × 10⁻⁶ is just `value` itself.
fn mm(p: Point) -> (String, String) {
    (format!("{}", p.x), format!("{}", p.y))
}

/// Bundle all Gerber files for a design.
pub fn export_all(design: &PcbDesign) -> Result<ManufacturingBundle, CamError> {
    let mut bundle = ManufacturingBundle::default();
    let layers = LayerKind::all(&design.stackup);
    for layer in layers {
        let mut ap = Apertures::default();
        let body = export_layer(design, layer, &mut ap)?;
        bundle.push(layer.filename(design), body);
    }
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_aperture_is_well_formed() {
        let a = circle_aperture(200);
        assert!(a.contains("C,"));
        assert!(a.contains("X0.2"));
    }

    #[test]
    fn aperture_deduplicates_by_name() {
        let mut ap = Apertures::default();
        let d1 = ap.add("foo", "C,0.1*".into());
        let d2 = ap.add("foo", "C,0.1*".into());
        assert_eq!(d1, d2);
    }

    #[test]
    fn all_layer_kinds_include_outline() {
        let s = Stackup::fr4_4layer();
        let kinds = LayerKind::all(&s);
        assert!(kinds.contains(&LayerKind::Outline));
        assert!(kinds.iter().filter(|k| matches!(k, LayerKind::Copper(_))).count() == 4);
    }
}
