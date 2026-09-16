//! Layout validation: the checks assembly tooling runs before trusting an
//! interposer layout as a placement reference (footprints known, sites
//! inside the interposer, no overlaps, IDs unique and resolvable).

use crate::layout::InterposerLayout;
use serde::{Deserialize, Serialize};

/// One problem found by [`validate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LayoutIssue {
    /// A site references a chiplet id with no footprint.
    UnknownChiplet { site_id: String, chiplet_id: String },
    /// Two sites share a site id.
    DuplicateSiteId { site_id: String },
    /// Two die specs share a chiplet id.
    DuplicateChipletId { chiplet_id: String },
    /// A site's footprint extends outside the interposer extent.
    FootprintOutsideInterposer { site_id: String },
    /// A site has a negative position.
    NegativePosition { site_id: String },
    /// Two placed footprints overlap.
    Overlap { first: String, second: String },
    /// A link references a chiplet id with no footprint.
    LinkReferencesUnknownChiplet { link_id: String },
}

/// Validate a layout. Returns every issue found; an empty vector means the
/// layout is a sound placement reference.
pub fn validate(layout: &InterposerLayout) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();

    let mut seen_chiplets = std::collections::BTreeSet::new();
    for die in &layout.dies {
        if !seen_chiplets.insert(die.chiplet_id.as_str()) {
            issues.push(LayoutIssue::DuplicateChipletId { chiplet_id: die.chiplet_id.clone() });
        }
    }

    let mut seen_sites = std::collections::BTreeSet::new();
    let mut placed_rects: Vec<(
        &str,
        tpt_silicon_layout::geometry::Point,
        tpt_silicon_layout::geometry::Point,
    )> = Vec::new();
    for site in &layout.sites {
        if !seen_sites.insert(site.site_id.as_str()) {
            issues.push(LayoutIssue::DuplicateSiteId { site_id: site.site_id.clone() });
            continue;
        }
        if layout.die_spec(&site.chiplet_id).is_none() {
            issues.push(LayoutIssue::UnknownChiplet {
                site_id: site.site_id.clone(),
                chiplet_id: site.chiplet_id.clone(),
            });
            continue;
        }
        if site.position.x < 0 || site.position.y < 0 {
            issues.push(LayoutIssue::NegativePosition { site_id: site.site_id.clone() });
            continue;
        }
        let Some((lo, hi)) = layout.site_rect(site) else {
            continue;
        };
        if hi.x > layout.extent_nm.0 || hi.y > layout.extent_nm.1 {
            issues.push(LayoutIssue::FootprintOutsideInterposer { site_id: site.site_id.clone() });
            continue;
        }
        placed_rects.push((&site.site_id, lo, hi));
    }

    // Overlap is pairwise over valid placements (layouts are small).
    for (i, (a_id, a_lo, a_hi)) in placed_rects.iter().enumerate() {
        for (b_id, b_lo, b_hi) in &placed_rects[i + 1..] {
            let overlaps = a_lo.x < b_hi.x && b_lo.x < a_hi.x && a_lo.y < b_hi.y && b_lo.y < a_hi.y;
            if overlaps {
                issues.push(LayoutIssue::Overlap {
                    first: (*a_id).to_string(),
                    second: (*b_id).to_string(),
                });
            }
        }
    }

    for link in &layout.links {
        for (role, chiplet) in [("from", &link.from_chiplet), ("to", &link.to_chiplet)] {
            let _ = role;
            if layout.die_spec(chiplet).is_none() {
                issues.push(LayoutIssue::LinkReferencesUnknownChiplet {
                    link_id: link.link_id.clone(),
                });
                break;
            }
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{DieSpec, SiteSpec};
    use tpt_silicon_layout::geometry::Point;
    use tpt_silicon_layout::placement::Orientation;

    fn valid_layout() -> InterposerLayout {
        InterposerLayout {
            design_name: "pkg".into(),
            extent_nm: (10_000, 8_000),
            dies: vec![
                DieSpec { chiplet_id: "core".into(), width_nm: 2000, height_nm: 2000 },
                DieSpec { chiplet_id: "io".into(), width_nm: 1500, height_nm: 2500 },
            ],
            sites: vec![
                SiteSpec {
                    site_id: "s_core".into(),
                    chiplet_id: "core".into(),
                    position: Point { x: 1000, y: 1000 },
                    orientation: Orientation::R0,
                },
                SiteSpec {
                    site_id: "s_io".into(),
                    chiplet_id: "io".into(),
                    position: Point { x: 5000, y: 1000 },
                    orientation: Orientation::R0,
                },
            ],
            links: vec![],
        }
    }

    #[test]
    fn sound_layout_validates_clean() {
        assert_eq!(validate(&valid_layout()), Vec::new());
    }

    #[test]
    fn overlap_out_of_bounds_and_unknown_refs_flagged() {
        let mut layout = valid_layout();
        // core at 4500 would overlap io (5000..6500 × 1000..3500 vs
        // 4500..6500 × 1000..3000).
        layout.sites[0].position = Point { x: 4500, y: 1000 };
        // Third site references a chiplet that does not exist.
        layout.sites.push(SiteSpec {
            site_id: "s_x".into(),
            chiplet_id: "hbm".into(),
            position: Point { x: 0, y: 0 },
            orientation: Orientation::R0,
        });
        // Fourth site's footprint runs off the interposer edge.
        layout.sites.push(SiteSpec {
            site_id: "s_big".into(),
            chiplet_id: "core".into(),
            position: Point { x: 9_000, y: 0 },
            orientation: Orientation::R0,
        });
        let issues = validate(&layout);
        assert!(issues.iter().any(|i| matches!(i, LayoutIssue::Overlap { first, second }
            if first == "s_core" && second == "s_io")));
        assert!(issues.iter().any(|i| matches!(i, LayoutIssue::UnknownChiplet { site_id, .. }
            if site_id == "s_x")));
        assert!(issues
            .iter()
            .any(|i| matches!(i, LayoutIssue::FootprintOutsideInterposer { site_id }
            if site_id == "s_big")));
    }

    #[test]
    fn duplicate_ids_and_bad_links_flagged() {
        let mut layout = valid_layout();
        layout.dies.push(layout.dies[0].clone());
        layout.sites.push(layout.sites[0].clone());
        layout.links.push(crate::layout::ChipletLink {
            link_id: "ugi_0".into(),
            from_chiplet: "core".into(),
            to_chiplet: "hbm".into(),
            constraints: crate::layout::FabricConstraints {
                max_skew_ps: 5,
                target_impedance_ohms: 85.0,
                min_bandwidth_gbps: 32.0,
            },
        });
        let issues = validate(&layout);
        assert!(issues.iter().any(|i| matches!(i, LayoutIssue::DuplicateChipletId { .. })));
        assert!(issues.iter().any(|i| matches!(i, LayoutIssue::DuplicateSiteId { .. })));
        assert!(issues
            .iter()
            .any(|i| matches!(i, LayoutIssue::LinkReferencesUnknownChiplet { .. })));
    }
}
