use tpt_silicon_layout::geometry::{Point, Rect};
use tpt_silicon_layout::routing::{Track, Via, ViaType, Wire};
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Generate power grid: VDD/VSS rings around die perimeter and power straps.
pub fn generate_power_grid(layout: &mut Layout, pdk: &impl Pdk) -> Result<(), PlaceError> {
    let tech = pdk.tech();
    let die = &layout.die_area;
    let metal5 = pdk
        .layers()
        .iter()
        .find(|l| l.purpose == tpt_silicon_pdk::LayerPurpose::Metal5)
        .map_or(72, |l| l.id);
    let metal4 = pdk
        .layers()
        .iter()
        .find(|l| l.purpose == tpt_silicon_pdk::LayerPurpose::Metal4)
        .map_or(71, |l| l.id);

    let wire_width = 400; // 400nm power ring width
    let strap_pitch = 5000; // 5um strap pitch

    // VDD ring (top and bottom edges)
    layout.routing.wires.push(Wire {
        net: 0, // VDD net (placeholder)
        layer: metal5,
        rect: Rect::new(die.lo.x, die.hi.y - wire_width, die.hi.x, die.hi.y),
    });
    layout.routing.wires.push(Wire {
        net: 0,
        layer: metal5,
        rect: Rect::new(die.lo.x, die.lo.y, die.hi.x, die.lo.y + wire_width),
    });

    // VSS ring (left and right edges)
    layout.routing.wires.push(Wire {
        net: 1, // VSS net (placeholder)
        layer: metal5,
        rect: Rect::new(die.lo.x, die.lo.y, die.lo.x + wire_width, die.hi.y),
    });
    layout.routing.wires.push(Wire {
        net: 1,
        layer: metal5,
        rect: Rect::new(die.hi.x - wire_width, die.lo.y, die.hi.x, die.hi.y),
    });

    // Vertical power straps (VDD on M5, VSS on M4)
    let mut x = die.lo.x + strap_pitch;
    while x < die.hi.x - wire_width {
        layout.routing.wires.push(Wire {
            net: 0,
            layer: metal5,
            rect: Rect::new(x, die.lo.y, x + wire_width, die.hi.y),
        });
        x += strap_pitch * 2;
    }

    // Horizontal power straps (VDD on M4, VSS on M5)
    let mut y = die.lo.y + strap_pitch;
    while y < die.hi.y - wire_width {
        layout.routing.wires.push(Wire {
            net: 1,
            layer: metal4,
            rect: Rect::new(die.lo.x, y, die.hi.x, y + wire_width),
        });
        y += strap_pitch * 2;
    }

    // Add VDD/VSS tracks to routing grid
    let mut x = die.lo.x;
    while x < die.hi.x {
        layout.routing.grid.v_tracks.push(Track {
            net: Some(0),
            layer: metal5,
            pos: x,
            range: die.lo.y..die.hi.y,
        });
        x += strap_pitch;
    }

    let mut y = die.lo.y;
    while y < die.hi.y {
        layout.routing.grid.h_tracks.push(Track {
            net: Some(1),
            layer: metal4,
            pos: y,
            range: die.lo.x..die.hi.x,
        });
        y += strap_pitch;
    }

    // Add vias connecting M5 straps to M1 at cell locations
    for cell in &layout.placements {
        let cx = cell.position.x + cell.width / 2;
        let cy = cell.position.y + tech.site_height_nm as i64 / 2;
        layout.routing.vias.push(Via {
            net: 0,
            position: Point::new(cx, cy),
            via_type: ViaType::Via4,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;

    #[test]
    fn generates_power_rings() {
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let mut layout = Layout::new("test", Rect::new(0, 0, 20000, 20000), 2720);
        generate_power_grid(&mut layout, &pdk).unwrap();
        // Should have at least 4 ring wires (top/bottom VDD, left/right VSS)
        assert!(layout.routing.wires.len() >= 4);
    }
}
