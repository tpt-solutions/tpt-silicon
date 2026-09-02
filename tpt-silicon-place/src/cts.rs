use tpt_silicon_ir::Module;
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Clock tree synthesis: identify clock net, build balanced tree, insert buffers.
pub fn synthesize_clock_tree(
    module: &Module,
    layout: &mut Layout,
    pdk: &impl Pdk,
) -> Result<(), PlaceError> {
    // Find the clock net from Register nodes
    let clock_nets: Vec<tpt_silicon_ir::NetId> = module
        .body
        .iter()
        .filter_map(|node| {
            if let tpt_silicon_ir::IrNode::Register(reg) = node {
                Some(reg.clock)
            } else {
                None
            }
        })
        .collect();

    if clock_nets.is_empty() {
        return Ok(()); // No registers, no clock tree needed
    }

    // Count DFF cells (clock sinks)
    let dff_count =
        layout.placements.iter().filter(|c| c.cell_name == "sky130_fd_sc_hd__dfxtp_1").count();

    if dff_count == 0 {
        return Ok(());
    }

    // Simple CTS: insert buffer instances at the clock tree branching points
    // For now, we just add buffer instances — a real CTS would build an H-tree
    let buf_cell = "sky130_fd_sc_hd__buf_1";

    // Insert buffers between clock source and sinks (simplified)
    let num_buffers = (dff_count / 4).max(1);
    for i in 0..num_buffers {
        let name = format!("__cts_buf_{i}");
        // Place buffer at a reasonable position (center of die, offset per buffer)
        let x = layout.die_area.lo.x + (i as i64 + 1) * 1000;
        let y = layout.die_area.center().y;

        layout.placements.push(tpt_silicon_layout::placement::CellPlacement {
            instance_name: name,
            cell_name: buf_cell.into(),
            position: tpt_silicon_layout::geometry::Point::new(x, y),
            width: pdk.cell_by_name(buf_cell).map_or(960, |c| c.width_nm as i64),
            orientation: tpt_silicon_layout::placement::Orientation::R0,
        });
    }

    let _ = clock_nets; // suppress unused warning
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::{Point, Rect};
    use tpt_silicon_layout::placement::{CellPlacement, Orientation};

    fn module_with_register() -> Module {
        let mut m = Module::new("test");
        m.signals.push(tpt_silicon_ir::Signal {
            name: "clk".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        m.signals.push(tpt_silicon_ir::Signal {
            name: "d".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        m.signals.push(tpt_silicon_ir::Signal {
            name: "q".into(),
            kind: tpt_silicon_ir::SignalKind::Reg,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        m.body.push(tpt_silicon_ir::IrNode::Register(tpt_silicon_ir::Register {
            output: 2,
            data: tpt_silicon_ir::NetRef::Net(1),
            clock: 0,
            edge: tpt_silicon_ir::Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        m
    }

    #[test]
    fn inserts_buffers_for_clock_tree() {
        let m = module_with_register();
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let mut layout = Layout::new("test", Rect::new(0, 0, 50000, 50000), 2720);
        // Add a DFF cell
        layout.placements.push(CellPlacement {
            instance_name: "dff0".into(),
            cell_name: "sky130_fd_sc_hd__dfxtp_1".into(),
            position: Point::new(10000, 5000),
            width: 960,
            orientation: Orientation::R0,
        });
        synthesize_clock_tree(&m, &mut layout, &pdk).unwrap();
        // Should have added at least one buffer
        let bufs: Vec<_> =
            layout.placements.iter().filter(|c| c.cell_name == "sky130_fd_sc_hd__buf_1").collect();
        assert!(!bufs.is_empty());
    }
}
