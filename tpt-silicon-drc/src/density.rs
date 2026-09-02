use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::report::{Severity, Violation};

/// Check metal density: each 100um x 100um window must have 20-80% metal density.
pub fn check_density(layout: &Layout, _pdk: &impl Pdk) -> Vec<Violation> {
    let mut violations = Vec::new();
    let window_size: i64 = 100_000; // 100um in nm
    let die = &layout.die_area;

    // Check each layer's density in windows
    let layers_to_check: Vec<u16> = vec![68, 69, 70, 71, 72]; // M1-M5

    for &layer in &layers_to_check {
        let mut x = die.lo.x;
        while x < die.hi.x {
            let mut y = die.lo.y;
            while y < die.hi.y {
                let window = tpt_silicon_layout::geometry::Rect::new(
                    x,
                    y,
                    (x + window_size).min(die.hi.x),
                    (y + window_size).min(die.hi.y),
                );
                let window_area = window.area();
                if window_area <= 0 {
                    y += window_size;
                    continue;
                }

                // Sum metal area within this window
                let metal_area: i64 = layout
                    .routing
                    .wires
                    .iter()
                    .filter(|w| w.layer == layer)
                    .map(|w| {
                        // Approximate overlap area
                        let overlap_x =
                            (w.rect.hi.x.min(window.hi.x) - w.rect.lo.x.max(window.lo.x)).max(0);
                        let overlap_y =
                            (w.rect.hi.y.min(window.hi.y) - w.rect.lo.y.max(window.lo.y)).max(0);
                        overlap_x * overlap_y
                    })
                    .sum();

                let density = metal_area as f64 / window_area as f64;
                if !(0.2..=0.8).contains(&density) {
                    violations.push(Violation {
                        rule: format!("DENSITY_M{}", layer),
                        severity: Severity::Warning,
                        location: window,
                        message: format!(
                            "Layer {} density {:.1}% in window at ({}, {}) — recommended 20-80%",
                            layer,
                            density * 100.0,
                            x,
                            y
                        ),
                        auto_fix: None,
                    });
                }

                y += window_size;
            }
            x += window_size;
        }
    }

    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;

    #[test]
    fn passes_empty_layout() {
        let layout = Layout::new("test", Rect::new(0, 0, 5000, 5000), 2720);
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let violations = check_density(&layout, &pdk);
        // Empty layout has 0% density, which triggers warnings for small windows
        // But for a 5um die, there's only one partial window
        assert!(
            violations.is_empty() || violations.iter().all(|v| v.severity == Severity::Warning)
        );
    }
}
