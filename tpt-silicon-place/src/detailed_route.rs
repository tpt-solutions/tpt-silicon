use tpt_silicon_ir::Module;
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Detailed routing: expand global-route wires to exact track positions,
/// handle pin access and via insertion.
pub fn detailed_route(
    _module: &Module,
    layout: &mut Layout,
    pdk: &impl Pdk,
) -> Result<(), PlaceError> {
    // For now, detailed routing is a no-op — global routing already produces
    // concrete wire segments. A real implementation would:
    // 1. Expand global-route guides to exact track positions
    // 2. Route from cell pins to nearest tracks
    // 3. Insert vias at layer transitions
    // 4. Verify minimum spacing

    // Add via connections between adjacent metal layers at wire endpoints
    let metal1 = pdk
        .layers()
        .iter()
        .find(|l| l.purpose == tpt_silicon_pdk::LayerPurpose::Metal1)
        .map_or(68, |l| l.id);

    for wire in &layout.routing.wires {
        if wire.layer != metal1 {
            // Add a via from this layer down to M1 at the wire start
            layout.routing.vias.push(tpt_silicon_layout::routing::Via {
                net: wire.net,
                position: wire.rect.lo,
                via_type: tpt_silicon_layout::routing::ViaType::Via1,
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;
    use tpt_silicon_layout::routing::Wire;

    #[test]
    fn detailed_route_adds_vias() {
        let m = Module::new("test");
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let mut layout = Layout::new("test", Rect::new(0, 0, 20000, 20000), 2720);
        layout.routing.wires.push(Wire {
            net: 0,
            layer: 69, // M2
            rect: Rect::new(1000, 2000, 3000, 2140),
        });
        detailed_route(&m, &mut layout, &pdk).unwrap();
        // Should have added a via for the M2 wire
        assert!(!layout.routing.vias.is_empty());
    }
}
