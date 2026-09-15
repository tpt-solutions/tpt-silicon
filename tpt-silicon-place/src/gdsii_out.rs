use std::path::Path;

use tpt_silicon_layout::gdsii::GdsiiWriter;
use tpt_silicon_layout::Layout;

use crate::PlaceError;

/// Export a layout to a GDSII file.
pub fn export_gdsii(layout: &Layout, path: &Path) -> Result<(), PlaceError> {
    let mut file = std::fs::File::create(path).map_err(|e| PlaceError::Io(e.to_string()))?;
    GdsiiWriter.write(layout, &mut file).map_err(|e| PlaceError::Io(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::{Point, Rect};
    use tpt_silicon_layout::placement::{CellPlacement, Orientation};

    #[test]
    fn exports_gdsii_file() {
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        layout.placements.push(CellPlacement {
            instance_name: "u0".into(),
            cell_name: "sky130_fd_sc_hd__inv_1".into(),
            position: Point::new(0, 0),
            width: 480,
            orientation: Orientation::R0,
        });
        let dir = std::env::temp_dir().join("tpt_place_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.gds");
        export_gdsii(&layout, &path).unwrap();
        assert!(path.exists());
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size > 0);
        std::fs::remove_file(&path).ok();
    }
}
