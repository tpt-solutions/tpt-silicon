use tpt_silicon_ir::Module;
use tpt_silicon_layout::placement::{CellPlacement, Orientation, PlacementRow};
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::PlaceError;

/// Legalize placement: sort cells by x-coordinate, assign to rows, abut left-to-right.
pub fn legalize(_module: &Module, layout: &mut Layout, pdk: &impl Pdk) -> Result<(), PlaceError> {
    let tech = pdk.tech();
    let row_height = tech.site_height_nm as i64;
    let site_width = tech.site_width_nm as i64;

    if layout.placements.is_empty() {
        return Ok(());
    }

    // Sort cells by y then x (from global placement)
    layout
        .placements
        .sort_by(|a, b| a.position.y.cmp(&b.position.y).then(a.position.x.cmp(&b.position.x)));

    // Assign cells to rows based on their y-coordinate
    let die = &layout.die_area;
    let mut rows: Vec<PlacementRow> = Vec::new();
    let mut current_row_y = die.lo.y + row_height;
    let mut current_row_cells: Vec<CellPlacement> = Vec::new();

    for cell in &layout.placements {
        let cell_row_y = (cell.position.y / row_height) * row_height + die.lo.y + row_height;

        if cell_row_y != current_row_y && !current_row_cells.is_empty() {
            // Finalize current row
            let row_idx = rows.len();
            let flipped = row_idx % 2 == 1;
            let taken = std::mem::take(&mut current_row_cells);
            let oriented_cells: Vec<CellPlacement> = taken
                .into_iter()
                .enumerate()
                .map(|(i, mut c)| {
                    c.position.x = die.lo.x + (i as i64 * site_width);
                    c.position.y = current_row_y;
                    c.orientation = if flipped { Orientation::MY } else { Orientation::R0 };
                    c
                })
                .collect();
            rows.push(PlacementRow { y: current_row_y, flipped, cells: oriented_cells });
            current_row_y = cell_row_y;
        }
        current_row_cells.push(cell.clone());
    }

    // Finalize last row
    if !current_row_cells.is_empty() {
        let row_idx = rows.len();
        let flipped = row_idx % 2 == 1;
        let oriented_cells: Vec<CellPlacement> = current_row_cells
            .into_iter()
            .enumerate()
            .map(|(i, mut c)| {
                c.position.x = die.lo.x + (i as i64 * site_width);
                c.position.y = current_row_y;
                c.orientation = if flipped { Orientation::MY } else { Orientation::R0 };
                c
            })
            .collect();
        rows.push(PlacementRow { y: current_row_y, flipped, cells: oriented_cells });
    }

    // Update layout placements from legalized rows
    layout.placements = rows.iter().flat_map(|r| r.cells.clone()).collect();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::{Point, Rect};

    fn unlegalized_layout() -> Layout {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        // Cells at non-grid positions
        for i in 0..4 {
            layout.placements.push(CellPlacement {
                instance_name: format!("u{i}"),
                cell_name: "sky130_fd_sc_hd__inv_1".into(),
                position: Point::new(i * 500 + 100, 3000), // off-grid
                width: 480,
                orientation: Orientation::R0,
            });
        }
        layout
    }

    #[test]
    fn legalizes_to_grid() {
        let mut layout = unlegalized_layout();
        let m = Module::new("test");
        let pdk = tpt_silicon_pdk::Sky130Hd;
        legalize(&m, &mut layout, &pdk).unwrap();
        // All cells should be at site-width multiples
        for cell in &layout.placements {
            assert_eq!(cell.position.x % 480, 0, "x should be on 480nm grid");
        }
    }
}
