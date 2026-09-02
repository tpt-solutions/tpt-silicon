use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::report::{Severity, Violation};
use crate::spatial::SpatialIndex;

/// Check minimum spacing between same-layer polygons.
pub fn check_spacing(layout: &Layout, pdk: &impl Pdk, spatial: &SpatialIndex) -> Vec<Violation> {
    let mut violations = Vec::new();
    let mut checked_pairs: std::collections::HashSet<(usize, usize)> =
        std::collections::HashSet::new();

    for (i, wire_a) in layout.routing.wires.iter().enumerate() {
        // Look up min spacing for this layer
        let min_spacing = pdk
            .rules()
            .iter()
            .filter_map(|r| {
                if let tpt_silicon_pdk::DesignRule::MinSpacing { layer, spacing_nm } = r {
                    if *layer == wire_a.layer {
                        Some(*spacing_nm as i64)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .next()
            .unwrap_or(140);

        // Query spatial index for nearby same-layer wires
        let query_rect = tpt_silicon_layout::geometry::Rect::new(
            wire_a.rect.lo.x - min_spacing,
            wire_a.rect.lo.y - min_spacing,
            wire_a.rect.hi.x + min_spacing,
            wire_a.rect.hi.y + min_spacing,
        );
        let nearby = spatial.nearby(&query_rect, wire_a.layer);

        for poly_b in nearby {
            // Find the index of poly_b in layout.routing.wires
            let j = layout
                .routing
                .wires
                .iter()
                .position(|w| w.rect == poly_b.rect && w.layer == poly_b.layer)
                .unwrap_or(usize::MAX);
            if j == i || j == usize::MAX {
                continue;
            }
            let pair = (i.min(j), i.max(j));
            if !checked_pairs.insert(pair) {
                continue;
            }

            let distance = wire_a.rect.distance_to_rect(&poly_b.rect);
            if distance < min_spacing {
                violations.push(Violation {
                    rule: format!("MIN_SPACING_M{}", wire_a.layer),
                    severity: Severity::Error,
                    location: wire_a.rect,
                    message: format!(
                        "Wire spacing {}nm < minimum {}nm on layer {}",
                        distance, min_spacing, wire_a.layer
                    ),
                    auto_fix: Some(crate::report::AutoFix::AddSpacing {
                        gap_nm: min_spacing as u32,
                    }),
                });
            }
        }
    }

    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;
    use tpt_silicon_layout::routing::Wire;

    #[test]
    fn catches_spacing_violation() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        // Two wires on M1, only 50nm apart (< 140nm minimum)
        layout.routing.wires.push(Wire { net: 0, layer: 68, rect: Rect::new(0, 0, 1000, 200) });
        layout.routing.wires.push(Wire {
            net: 1,
            layer: 68,
            rect: Rect::new(1050, 0, 2050, 200), // 50nm gap
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let spatial = SpatialIndex::build(&layout);
        let violations = check_spacing(&layout, &pdk, &spatial);
        assert!(!violations.is_empty());
    }

    #[test]
    fn passes_spaced_wires() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        // Two wires on M1, 200nm apart (> 140nm minimum)
        layout.routing.wires.push(Wire { net: 0, layer: 68, rect: Rect::new(0, 0, 1000, 200) });
        layout.routing.wires.push(Wire {
            net: 1,
            layer: 68,
            rect: Rect::new(1200, 0, 2200, 200), // 200nm gap
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let spatial = SpatialIndex::build(&layout);
        let violations = check_spacing(&layout, &pdk, &spatial);
        assert!(violations.is_empty());
    }
}
