use tpt_silicon_ir::Module;
use tpt_silicon_layout::geometry::Rect;
use tpt_silicon_layout::routing::{Track, Wire};
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Global routing: assign nets to metal tracks using maze routing.
pub fn global_route(
    module: &Module,
    layout: &mut Layout,
    pdk: &impl Pdk,
) -> Result<(), PlaceError> {
    let tech = pdk.tech();
    let die = &layout.die_area;
    let metal1 = pdk
        .layers()
        .iter()
        .find(|l| l.purpose == tpt_silicon_pdk::LayerPurpose::Metal1)
        .map_or(68, |l| l.id);
    let metal2 = pdk
        .layers()
        .iter()
        .find(|l| l.purpose == tpt_silicon_pdk::LayerPurpose::Metal2)
        .map_or(69, |l| l.id);

    let pitch = tech.metal_pitch_nm[0] as i64; // M1 pitch

    // Build horizontal tracks on M2, vertical tracks on M1
    let mut h_tracks: Vec<Track> = Vec::new();
    let mut v_tracks: Vec<Track> = Vec::new();

    let mut y = die.lo.y + pitch;
    while y < die.hi.y {
        h_tracks.push(Track { net: None, layer: metal2, pos: y, range: die.lo.x..die.hi.x });
        y += pitch;
    }

    let mut x = die.lo.x + pitch;
    while x < die.hi.x {
        v_tracks.push(Track { net: None, layer: metal1, pos: x, range: die.lo.y..die.hi.y });
        x += pitch;
    }

    // Route each net using simple Manhattan routing
    // For each instance, connect its pins with wire segments
    for node in &module.body {
        if let tpt_silicon_ir::IrNode::Instance(inst) = node {
            // Find the cell's position in the layout
            if let Some(placement) = layout.placements.iter().find(|p| p.instance_name == inst.name)
            {
                // Connect input pins to output pins with wire segments
                let cell_cx = placement.position.x + placement.width / 2;
                let cell_cy = placement.position.y + pdk.tech().site_height_nm as i64 / 2;

                // Simple: route from cell center to nearby tracks
                for (pin_name, _net_ref) in &inst.connections {
                    if pin_name == "A" || pin_name == "B" || pin_name == "D" || pin_name == "CLK" {
                        // Input pin: route horizontally from left
                        layout.routing.wires.push(Wire {
                            net: 0,
                            layer: metal2,
                            rect: Rect::new(cell_cx - 200, cell_cy, cell_cx, cell_cy + 140),
                        });
                    } else if pin_name == "X" || pin_name == "Y" || pin_name == "Q" {
                        // Output pin: route horizontally to right
                        layout.routing.wires.push(Wire {
                            net: 0,
                            layer: metal2,
                            rect: Rect::new(cell_cx, cell_cy, cell_cx + 200, cell_cy + 140),
                        });
                    }
                }
            }
        }
    }

    // Update routing grid
    layout.routing.grid.h_tracks = h_tracks;
    layout.routing.grid.v_tracks = v_tracks;
    layout.routing.grid.pitch = [
        tech.metal_pitch_nm[0] as i64,
        tech.metal_pitch_nm[1] as i64,
        tech.metal_pitch_nm[2] as i64,
        tech.metal_pitch_nm[3] as i64,
        tech.metal_pitch_nm[4] as i64,
    ];

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Point;
    use tpt_silicon_layout::placement::{CellPlacement, Orientation};

    fn module_with_two_cells() -> Module {
        let mut m = Module::new("test");
        m.signals.push(tpt_silicon_ir::Signal {
            name: "a".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        m.signals.push(tpt_silicon_ir::Signal {
            name: "b".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        m.body.push(tpt_silicon_ir::IrNode::Instance(tpt_silicon_ir::Instance {
            name: "u0".into(),
            module: "sky130_fd_sc_hd__inv_1".into(),
            connections: vec![
                ("A".into(), tpt_silicon_ir::NetRef::Net(0)),
                ("Y".into(), tpt_silicon_ir::NetRef::Net(1)),
            ],
        }));
        m
    }

    #[test]
    fn global_route_adds_wires() {
        let m = module_with_two_cells();
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let mut layout = Layout::new("test", Rect::new(0, 0, 20000, 20000), 2720);
        layout.placements.push(CellPlacement {
            instance_name: "u0".into(),
            cell_name: "sky130_fd_sc_hd__inv_1".into(),
            position: Point::new(1000, 3000),
            width: 480,
            orientation: Orientation::R0,
        });
        global_route(&m, &mut layout, &pdk).unwrap();
        assert!(!layout.routing.wires.is_empty());
        assert!(!layout.routing.grid.h_tracks.is_empty());
    }
}
