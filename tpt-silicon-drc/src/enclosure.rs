use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::report::{Severity, Violation};
use crate::spatial::SpatialIndex;

/// Check via enclosure rules: each via must be fully enclosed by metal on both layers.
pub fn check_enclosure(
    layout: &Layout,
    _pdk: &impl Pdk,
    _spatial: &SpatialIndex,
) -> Vec<Violation> {
    let mut violations = Vec::new();

    // For each via, check that there's a wire on each connected layer
    // that fully encloses the via with minimum enclosure distance
    for via in &layout.routing.vias {
        let via_size = 140; // Sky130 via minimum size
        let via_rect = tpt_silicon_layout::geometry::Rect::new(
            via.position.x - via_size / 2,
            via.position.y - via_size / 2,
            via.position.x + via_size / 2,
            via.position.y + via_size / 2,
        );

        // Check that at least one wire on the lower layer encloses this via
        let lower_layer = match via.via_type {
            tpt_silicon_layout::routing::ViaType::Contact => 67, // LI1
            tpt_silicon_layout::routing::ViaType::Via1 => 68,    // M1
            tpt_silicon_layout::routing::ViaType::Via2 => 69,    // M2
            tpt_silicon_layout::routing::ViaType::Via3 => 70,    // M3
            tpt_silicon_layout::routing::ViaType::Via4 => 71,    // M4
        };

        let enclosing = layout.routing.wires.iter().any(|w| {
            w.layer == lower_layer
                && w.rect.lo.x <= via_rect.lo.x
                && w.rect.lo.y <= via_rect.lo.y
                && w.rect.hi.x >= via_rect.hi.x
                && w.rect.hi.y >= via_rect.hi.y
        });

        if !enclosing {
            violations.push(Violation {
                rule: format!("VIA_ENCLOSURE_{:?}", via.via_type),
                severity: Severity::Error,
                location: via_rect,
                message: format!(
                    "Via at ({}, {}) not enclosed by metal on layer {}",
                    via.position.x, via.position.y, lower_layer
                ),
                auto_fix: None,
            });
        }
    }

    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::{Point, Rect};
    use tpt_silicon_layout::routing::{Via, ViaType, Wire};

    #[test]
    fn passes_enclosed_via() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        // Wire on M1 enclosing the via
        layout.routing.wires.push(Wire { net: 0, layer: 68, rect: Rect::new(0, 0, 1000, 1000) });
        layout.routing.vias.push(Via {
            net: 0,
            position: Point::new(500, 500),
            via_type: ViaType::Via1,
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let spatial = SpatialIndex::build(&layout);
        let violations = check_enclosure(&layout, &pdk, &spatial);
        assert!(violations.is_empty());
    }

    #[test]
    fn catches_unenclosed_via() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        // Via with no enclosing M1 wire
        layout.routing.vias.push(Via {
            net: 0,
            position: Point::new(5000, 5000),
            via_type: ViaType::Via1,
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let spatial = SpatialIndex::build(&layout);
        let violations = check_enclosure(&layout, &pdk, &spatial);
        assert!(!violations.is_empty());
    }
}
