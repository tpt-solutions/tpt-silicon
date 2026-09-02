use tpt_silicon_ir::Module;
use tpt_silicon_layout::geometry::Rect;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Compute the die area for a module based on cell count and target utilisation.
pub fn compute_die_area(
    module: &Module,
    pdk: &impl Pdk,
    utilisation: f64,
) -> Result<Rect, PlaceError> {
    let tech = pdk.tech();
    let row_height = tech.site_height_nm as i64;
    let site_width = tech.site_width_nm as i64;

    // Sum cell widths from Instance nodes
    let mut total_width: i64 = 0;
    let mut cell_count: u32 = 0;
    for node in &module.body {
        if let tpt_silicon_ir::IrNode::Instance(inst) = node {
            if let Some(cell_def) = pdk.cell_by_name(&inst.module) {
                total_width += cell_def.width_nm as i64;
                cell_count += 1;
            }
        }
    }

    if cell_count == 0 {
        return Err(PlaceError::NoCells);
    }

    // Required core area = total_width / utilisation
    let required_width = (total_width as f64 / utilisation) as i64;

    // Compute number of rows needed
    let cells_per_row = required_width / site_width;
    let num_rows = (cell_count as i64 + cells_per_row.max(1) - 1) / cells_per_row.max(1);

    // Die dimensions: width = required_width snapped to site grid, height = rows * row_height + margins
    let margin = row_height; // power ring margin
    let die_width = ((required_width / site_width + 1) * site_width).max(site_width * 4);
    let die_height = num_rows * row_height + margin * 2;

    Ok(Rect::new(0, 0, die_width, die_height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simple_module() -> Module {
        let mut m = Module::new("test");
        m.signals.push(tpt_silicon_ir::Signal {
            name: "clk".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        // Add two instances (AND2 cells)
        m.body.push(tpt_silicon_ir::IrNode::Instance(tpt_silicon_ir::Instance {
            name: "u0".into(),
            module: "sky130_fd_sc_hd__and2_1".into(),
            connections: vec![],
        }));
        m.body.push(tpt_silicon_ir::IrNode::Instance(tpt_silicon_ir::Instance {
            name: "u1".into(),
            module: "sky130_fd_sc_hd__and2_1".into(),
            connections: vec![],
        }));
        m
    }

    #[test]
    fn die_area_for_two_cells() {
        let m = simple_module();
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let die = compute_die_area(&m, &pdk, 0.7).unwrap();
        assert!(die.width() > 0);
        assert!(die.height() > 0);
    }

    #[test]
    fn die_area_rejects_empty_module() {
        let m = Module::new("empty");
        let pdk = tpt_silicon_pdk::Sky130Hd;
        assert!(compute_die_area(&m, &pdk, 0.7).is_err());
    }
}
