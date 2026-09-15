use serde::{Deserialize, Serialize};

use crate::geometry::{Point, Rect};

/// Orientation for mirrored/flipped cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    /// No transform.
    R0,
    /// Mirror X (vertical flip).
    MX,
    /// Mirror Y (horizontal flip).
    MY,
    /// Rotate 180 degrees.
    R180,
}

/// A placed cell instance in the physical layout.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellPlacement {
    /// Instance name from `tpt_silicon_ir::Instance::name`.
    pub instance_name: String,
    /// PDK cell name (e.g., "sky130_fd_sc_hd__and2_1").
    pub cell_name: String,
    /// Bottom-left corner position in nanometers.
    pub position: Point,
    /// Cell width in nanometers (from PDK cell definition).
    pub width: i64,
    /// Cell orientation.
    pub orientation: Orientation,
}

/// Row-based placement structure for standard cell designs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacementGrid {
    pub rows: Vec<PlacementRow>,
    pub row_height: i64,
    pub site_width: i64,
}

/// A single row of abutted standard cells.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacementRow {
    /// Y offset of this row in nanometers.
    pub y: i64,
    /// Whether this row is flipped (MY orientation) for power rail abutment.
    pub flipped: bool,
    /// Cells in this row, ordered left-to-right.
    pub cells: Vec<CellPlacement>,
}

impl PlacementGrid {
    /// Create a new empty placement grid with the given PDK parameters.
    pub fn new(row_height: i64, site_width: i64) -> Self {
        Self { rows: Vec::new(), row_height, site_width }
    }

    /// Compute the bounding box of all placed cells.
    pub fn bounds(&self) -> Option<Rect> {
        let mut x_min = i64::MAX;
        let mut y_min = i64::MAX;
        let mut x_max = i64::MIN;
        let mut y_max = i64::MIN;

        for row in &self.rows {
            for cell in &row.cells {
                x_min = x_min.min(cell.position.x);
                y_min = y_min.min(cell.position.y);
                x_max = x_max.max(cell.position.x + cell.width);
                y_max = y_max.max(cell.position.y + self.row_height);
            }
        }

        if x_min == i64::MAX {
            None
        } else {
            Some(Rect::new(x_min, y_min, x_max, y_max))
        }
    }

    /// Total number of placed cells across all rows.
    pub fn cell_count(&self) -> usize {
        self.rows.iter().map(|r| r.cells.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_grid_has_no_bounds() {
        let grid = PlacementGrid::new(2720, 480);
        assert!(grid.bounds().is_none());
        assert_eq!(grid.cell_count(), 0);
    }

    #[test]
    fn grid_bounds_cover_all_cells() {
        let mut grid = PlacementGrid::new(2720, 480);
        grid.rows.push(PlacementRow {
            y: 0,
            flipped: false,
            cells: vec![
                CellPlacement {
                    instance_name: "c0".into(),
                    cell_name: "sky130_fd_sc_hd__inv_1".into(),
                    position: Point::new(0, 0),
                    width: 480,
                    orientation: Orientation::R0,
                },
                CellPlacement {
                    instance_name: "c1".into(),
                    cell_name: "sky130_fd_sc_hd__buf_1".into(),
                    position: Point::new(480, 0),
                    width: 960,
                    orientation: Orientation::R0,
                },
            ],
        });
        let bounds = grid.bounds().unwrap();
        assert_eq!(bounds.lo.x, 0);
        assert_eq!(bounds.lo.y, 0);
        assert_eq!(bounds.hi.x, 1440); // 480 + 960
        assert_eq!(bounds.hi.y, 2720);
        assert_eq!(grid.cell_count(), 2);
    }
}
