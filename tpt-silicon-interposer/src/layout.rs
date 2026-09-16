//! The interposer/chiplet placement layout model.

use serde::{Deserialize, Serialize};
use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::placement::Orientation;

/// One chiplet/die footprint in the package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DieSpec {
    /// Design identifier of the chiplet.
    pub chiplet_id: String,
    pub width_nm: i64,
    pub height_nm: i64,
}

/// An intended placement site on the interposer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteSpec {
    pub site_id: String,
    /// Which die belongs here.
    pub chiplet_id: String,
    /// Bottom-left corner of the footprint, in nm.
    pub position: Point,
    pub orientation: Orientation,
}

/// Package-level constraints for a die-to-die link (spec2.txt §2's
/// `FabricConstraints`, verbatim field list).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FabricConstraints {
    pub max_skew_ps: u32,
    pub target_impedance_ohms: f32,
    pub min_bandwidth_gbps: f32,
}

/// A die-to-die link routed across the interposer (UCIe-style; spec2 §7's
/// chiplet-first co-design intent). Assembly tooling ignores these for
/// placement purposes; SI/PI co-design consumes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChipletLink {
    pub link_id: String,
    pub from_chiplet: String,
    pub to_chiplet: String,
    pub constraints: FabricConstraints,
}

/// The complete interposer/chiplet placement layout: `tpt-silicon`'s
/// placement reference export for the test & assembly stage (RFC-003
/// Phase 2's cross-repo handoff).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InterposerLayout {
    pub design_name: String,
    /// Interposer extent in nm: (width, height).
    pub extent_nm: (i64, i64),
    /// Chiplet footprints keyed by chiplet id.
    pub dies: Vec<DieSpec>,
    /// Intended placement sites.
    pub sites: Vec<SiteSpec>,
    /// Die-to-die links crossing the interposer (may be empty).
    #[serde(default)]
    pub links: Vec<ChipletLink>,
}

impl InterposerLayout {
    /// A single-row layout: chiplets placed left-to-right with a uniform
    /// gap, extent sized to fit exactly. The deterministic default used
    /// for examples and tests, and a sane starting point for a real
    /// placer's output.
    pub fn inline_row(
        design_name: impl Into<String>,
        chiplets: &[(&str, i64, i64)],
        gap_nm: i64,
    ) -> InterposerLayout {
        let dies: Vec<DieSpec> = chiplets
            .iter()
            .map(|(id, w, h)| DieSpec {
                chiplet_id: (*id).to_string(),
                width_nm: *w,
                height_nm: *h,
            })
            .collect();
        let mut x = 0i64;
        let max_h = chiplets.iter().map(|(_, _, h)| *h).max().unwrap_or(0);
        let mut sites = Vec::with_capacity(chiplets.len());
        for (id, w, _h) in chiplets {
            sites.push(SiteSpec {
                site_id: format!("s_{id}"),
                chiplet_id: (*id).to_string(),
                position: Point { x, y: 0 },
                orientation: Orientation::R0,
            });
            x += w + gap_nm;
        }
        let extent_nm = (x.saturating_sub(gap_nm).max(0), max_h);
        InterposerLayout {
            design_name: design_name.into(),
            extent_nm,
            dies,
            sites,
            links: Vec::new(),
        }
    }

    /// A die footprint by chiplet id.
    pub fn die_spec(&self, chiplet_id: &str) -> Option<&DieSpec> {
        self.dies.iter().find(|d| d.chiplet_id == chiplet_id)
    }

    /// A site by id.
    pub fn site(&self, site_id: &str) -> Option<&SiteSpec> {
        self.sites.iter().find(|s| s.site_id == site_id)
    }

    /// The axis-aligned occupied rect of a site (bottom-left inclusive,
    /// top/right exclusive), or `None` for sites without a known footprint.
    pub fn site_rect(&self, site: &SiteSpec) -> Option<(Point, Point)> {
        let spec = self.die_spec(&site.chiplet_id)?;
        Some((
            site.position,
            Point { x: site.position.x + spec.width_nm, y: site.position.y + spec.height_nm },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{from_json_str, to_json_pretty};

    #[test]
    fn inline_row_places_chiplets_left_to_right() {
        let layout = InterposerLayout::inline_row(
            "pkg-a1",
            &[("core", 2500, 2500), ("io", 1500, 3000)],
            500,
        );
        assert_eq!(layout.sites.len(), 2);
        assert_eq!(layout.site("s_core").unwrap().position, Point { x: 0, y: 0 });
        assert_eq!(layout.site("s_io").unwrap().position, Point { x: 3000, y: 0 });
        // Extent: last chiplet ends at 4500; tallest is 3000.
        assert_eq!(layout.extent_nm, (4500, 3000));
        let rect = layout.site_rect(layout.site("s_io").unwrap()).unwrap();
        assert_eq!(rect.1, Point { x: 4500, y: 3000 });
    }

    #[test]
    fn json_roundtrip_and_forward_compatibility() {
        let mut layout = InterposerLayout::inline_row("pkg", &[("a", 1000, 1000)], 100);
        layout.links.push(ChipletLink {
            link_id: "ugi_0".into(),
            from_chiplet: "a".into(),
            to_chiplet: "a".into(),
            constraints: FabricConstraints {
                max_skew_ps: 5,
                target_impedance_ohms: 85.0,
                min_bandwidth_gbps: 32.0,
            },
        });
        let json = to_json_pretty(&layout).unwrap();
        let back = from_json_str(&json).unwrap();
        assert_eq!(back, layout);

        // A JSON file without the newer `links` field still loads (the
        // field defaults to empty) — readers/writers of the older shape
        // interoperate.
        let without_links = r#"{
            "design_name": "pkg",
            "extent_nm": [1000, 1000],
            "dies": [{"chiplet_id": "a", "width_nm": 1000, "height_nm": 1000}],
            "sites": [{"site_id": "s_a", "chiplet_id": "a",
                       "position": {"x": 0, "y": 0}, "orientation": "R0"}]
        }"#;
        let legacy = from_json_str(without_links).unwrap();
        assert!(legacy.links.is_empty());
        assert_eq!(legacy.sites.len(), 1);
    }
}
