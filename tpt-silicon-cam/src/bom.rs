//! Bill-of-Materials (BOM) CSV exporter.
//!
//! Outputs `design.BOM.csv` with one row per unique part (matched by value +
//! footprint + MPN). Columns follow the JLCPCB / PCBWay standard: designator
//! list, comment (value), footprint, manufacturer, MPN.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::{ManufacturingBundle, PcbDesign};

const HEADER: &str = "Designator,Comment,Footprint,Manufacturer,MPN,Quantity\n";

pub fn export(design: &PcbDesign) -> String {
    // Group parts by (value, footprint, mpn)
    let mut groups: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
    for part in design.parts.values() {
        let key =
            (part.value.clone(), part.footprint.clone(), part.mpn.clone().unwrap_or_default());
        groups.entry(key).or_default().push(part.ref_des.clone());
    }

    let mut out = String::new();
    out.push_str(HEADER);
    for ((value, footprint, mpn), refs) in groups {
        let manufacturer = design
            .parts
            .values()
            .find(|p| {
                p.value == value && p.footprint == footprint && p.mpn.as_deref() == Some(&mpn)
            })
            .and_then(|p| p.manufacturer.clone())
            .unwrap_or_default();
        let qty = refs.len();
        let designators = refs.join(",");
        let _ = writeln!(
            out,
            "{},{},{},{},{},{}",
            designators,
            csv_field(&value),
            csv_field(&footprint),
            csv_field(&manufacturer),
            csv_field(&mpn),
            qty
        );
    }
    out
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn export_all(design: &PcbDesign) -> ManufacturingBundle {
    let mut b = ManufacturingBundle::default();
    b.push(format!("{}.BOM.csv", design.name), export(design));
    b
}

#[cfg(test)]
mod tests {
    use super::{csv_field, export, HEADER};
    use crate::{PartInfo, PcbDesign};

    #[test]
    fn empty_design_yields_header_only() {
        let d = PcbDesign::new(
            "b",
            tpt_silicon_layout::pcb::Stackup::fr4_4layer(),
            tpt_silicon_layout::geometry::Rect::new(0, 0, 10_000_000, 10_000_000),
        );
        let csv = export(&d);
        assert_eq!(csv, HEADER);
    }

    #[test]
    fn groups_identical_parts() {
        let mut d = PcbDesign::new(
            "b",
            tpt_silicon_layout::pcb::Stackup::fr4_4layer(),
            tpt_silicon_layout::geometry::Rect::new(0, 0, 10_000_000, 10_000_000),
        );
        d.add_part(PartInfo::new("R1", "10k", "0603"));
        d.add_part(PartInfo::new("R2", "10k", "0603"));
        d.add_part(PartInfo::new("C1", "100nF", "0402"));
        let csv = export(&d);
        let body: Vec<&str> = csv.lines().skip(1).collect();
        assert_eq!(body.len(), 2);
        assert!(csv.contains("R1,R2"));
        assert!(csv.contains("Quantity\n2") || csv.contains(",2\n") || csv.ends_with(",2\n"));
    }

    #[test]
    fn csv_field_quotes_special_chars() {
        assert_eq!(csv_field("simple"), "simple");
        assert_eq!(csv_field("with,comma"), "\"with,comma\"");
        assert_eq!(csv_field("with\"quote"), "\"with\"\"quote\"");
    }
}
