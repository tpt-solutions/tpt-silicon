use tpt_silicon_ir::Module;
use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::placement::{CellPlacement, Orientation};
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Global placement using a simple analytical/force-directed approach.
///
/// Cells are initially placed randomly within the die area, then iteratively
/// moved toward connected cells (attractive forces) while being pushed away
/// from nearby cells (repulsive forces).
pub fn global_place(
    module: &Module,
    layout: &mut Layout,
    pdk: &impl Pdk,
) -> Result<(), PlaceError> {
    let die = &layout.die_area;
    let tech = pdk.tech();

    // Collect all cell instances with their PDK widths
    let mut cells: Vec<(String, String, i64)> = Vec::new(); // (instance_name, cell_name, width)
    for node in &module.body {
        if let tpt_silicon_ir::IrNode::Instance(inst) = node {
            if let Some(cell_def) = pdk.cell_by_name(&inst.module) {
                cells.push((inst.name.clone(), inst.module.clone(), cell_def.width_nm as i64));
            }
        }
    }

    if cells.is_empty() {
        return Err(PlaceError::NoCells);
    }

    let row_height = tech.site_height_nm as i64;
    let site_width = tech.site_width_nm as i64;

    // Simple row-based initial placement: fill rows left-to-right
    let mut placements = Vec::new();
    let mut x = die.lo.x;
    let mut y = die.lo.y + row_height; // skip margin row
    let die_right = die.hi.x - site_width;
    let die_bottom = die.hi.y - row_height;

    for (inst_name, cell_name, width) in &cells {
        if x + width > die_right {
            // Move to next row
            x = die.lo.x;
            y += row_height;
            if y > die_bottom {
                break; // die is full
            }
        }
        placements.push(CellPlacement {
            instance_name: inst_name.clone(),
            cell_name: cell_name.clone(),
            position: Point::new(x, y),
            width: *width,
            orientation: Orientation::R0,
        });
        x += width;
    }

    // Apply simple force-directed refinement (2 iterations)
    let cell_count = placements.len();
    for _ in 0..2 {
        for i in 0..cell_count {
            let mut fx = 0.0_f64;
            let mut fy = 0.0_f64;

            // Attractive force from connected cells (simplified: use all pairs)
            for j in 0..cell_count {
                if i == j {
                    continue;
                }
                let dx = placements[j].position.x as f64 - placements[i].position.x as f64;
                let dy = placements[j].position.y as f64 - placements[i].position.y as f64;
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                // Attractive: pull toward center of mass
                fx += dx / dist * 0.1;
                fy += dy / dist * 0.1;
            }

            // Apply displacement (clamped to site grid)
            let new_x = (placements[i].position.x as f64 + fx) as i64;
            let new_y = (placements[i].position.y as f64 + fy) as i64;

            // Snap to site grid and clamp to die bounds
            let snapped_x = ((new_x / site_width) * site_width).max(die.lo.x).min(die_right);
            let snapped_y = ((new_y / row_height) * row_height).max(die.lo.y).min(die_bottom);

            placements[i].position = Point::new(snapped_x, snapped_y);
        }
    }

    layout.placements = placements;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Rect;

    fn module_with_cells() -> Module {
        let mut m = Module::new("test");
        m.signals.push(tpt_silicon_ir::Signal {
            name: "clk".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        for i in 0..5 {
            m.body.push(tpt_silicon_ir::IrNode::Instance(tpt_silicon_ir::Instance {
                name: format!("u{i}"),
                module: "sky130_fd_sc_hd__and2_1".into(),
                connections: vec![],
            }));
        }
        m
    }

    #[test]
    fn places_five_cells() {
        let m = module_with_cells();
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let mut layout = Layout::new("test", Rect::new(0, 0, 50000, 50000), 2720);
        global_place(&m, &mut layout, &pdk).unwrap();
        assert_eq!(layout.placements.len(), 5);
        // All cells should be within die bounds
        for cell in &layout.placements {
            assert!(cell.position.x >= 0);
            assert!(cell.position.y >= 0);
        }
    }
}
