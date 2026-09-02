use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::report::{Severity, Violation};

/// Check antenna rules: metal area / gate area ratio must not exceed maximum.
pub fn check_antenna(layout: &Layout, pdk: &impl Pdk) -> Vec<Violation> {
    let mut violations = Vec::new();

    // Group wires by net
    let mut net_areas: std::collections::HashMap<u32, std::collections::HashMap<u16, i64>> =
        std::collections::HashMap::new();
    for wire in &layout.routing.wires {
        let area = wire.rect.area();
        *net_areas.entry(wire.net).or_default().entry(wire.layer).or_insert(0) += area;
    }

    // Check each net's metal/gate area ratio
    let gate_area: i64 = 100_000; // Simplified: assume fixed gate area per DFF
    let dff_count =
        layout.placements.iter().filter(|c| c.cell_name.contains("dfxtp")).count() as i64;
    let total_gate_area = (dff_count * gate_area).max(1);

    for (net, layers) in &net_areas {
        for (layer, metal_area) in layers {
            let max_ratio = pdk
                .rules()
                .iter()
                .filter_map(|r| {
                    if let tpt_silicon_pdk::DesignRule::AntennaRatio { layer: l, max_ratio } = r {
                        if *l == *layer {
                            Some(*max_ratio)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .next()
                .unwrap_or(250.0);

            let ratio = *metal_area as f64 / total_gate_area as f64;
            if ratio > max_ratio {
                violations.push(Violation {
                    rule: format!("ANTENNA_RATIO_M{}", layer),
                    severity: Severity::Warning,
                    location: tpt_silicon_layout::geometry::Rect::new(0, 0, 0, 0),
                    message: format!(
                        "Net {} antenna ratio {:.1} > maximum {:.1} on layer {}",
                        net, ratio, max_ratio, layer
                    ),
                    auto_fix: None,
                });
            }
        }
    }

    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::{Point, Rect};
    use tpt_silicon_layout::placement::{CellPlacement, Orientation};
    use tpt_silicon_layout::routing::Wire;

    #[test]
    fn passes_low_ratio() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        // Add a DFF cell so gate area is non-trivial
        layout.placements.push(CellPlacement {
            instance_name: "dff0".into(),
            cell_name: "sky130_fd_sc_hd__dfxtp_1".into(),
            position: Point::new(0, 0),
            width: 960,
            orientation: Orientation::R0,
        });
        layout.routing.wires.push(Wire { net: 0, layer: 68, rect: Rect::new(0, 0, 1000, 200) });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let violations = check_antenna(&layout, &pdk);
        assert!(violations.is_empty());
    }
}
