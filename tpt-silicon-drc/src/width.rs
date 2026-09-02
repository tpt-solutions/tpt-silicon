use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::report::{Severity, Violation};
use crate::spatial::SpatialIndex;

/// Check minimum width rules for all polygons.
pub fn check_min_width(layout: &Layout, pdk: &impl Pdk, _spatial: &SpatialIndex) -> Vec<Violation> {
    let mut violations = Vec::new();

    for wire in &layout.routing.wires {
        let width = wire.rect.width().min(wire.rect.height());
        // Look up min width rule for this layer
        let min_width = pdk
            .rules()
            .iter()
            .filter_map(|r| {
                if let tpt_silicon_pdk::DesignRule::MinWidth { layer, width_nm } = r {
                    if *layer == wire.layer {
                        Some(*width_nm as i64)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .next()
            .unwrap_or(140); // default Sky130 M1 min width

        if width < min_width {
            violations.push(Violation {
                rule: format!("MIN_WIDTH_M{}", wire.layer),
                severity: Severity::Error,
                location: wire.rect,
                message: format!(
                    "Wire width {}nm < minimum {}nm on layer {}",
                    width, min_width, wire.layer
                ),
                auto_fix: Some(crate::report::AutoFix::IncreaseWidth {
                    target_nm: min_width as u32,
                }),
            });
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
    fn catches_narrow_wire() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        layout.routing.wires.push(Wire {
            net: 0,
            layer: 68,                       // M1
            rect: Rect::new(0, 0, 1000, 50), // 50nm wide < 140nm minimum
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let spatial = crate::spatial::SpatialIndex::build(&layout);
        let violations = check_min_width(&layout, &pdk, &spatial);
        assert!(!violations.is_empty());
        assert!(violations[0].rule.contains("MIN_WIDTH"));
    }

    #[test]
    fn passes_wide_wire() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        layout.routing.wires.push(Wire {
            net: 0,
            layer: 68,
            rect: Rect::new(0, 0, 1000, 200), // 200nm wide > 140nm minimum
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let spatial = crate::spatial::SpatialIndex::build(&layout);
        let violations = check_min_width(&layout, &pdk, &spatial);
        assert!(violations.is_empty());
    }
}
