use std::io::Write;

use thiserror::Error;

use crate::geometry::Point;
use crate::Layout;

#[derive(Debug, Error)]
pub enum GdsiiError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("layout is empty — nothing to write")]
    EmptyLayout,
}

/// Minimal GDSII binary writer for the subset needed by `tpt-silicon-place` output.
pub struct GdsiiWriter;

impl GdsiiWriter {
    pub fn write<W: Write>(&self, layout: &Layout, out: &mut W) -> Result<(), GdsiiError> {
        if layout.placements.is_empty() {
            return Err(GdsiiError::EmptyLayout);
        }

        // GDSII magic header
        out.write_all(&[0x06, 0x00])?;
        // HEADER (600)
        write_record(out, 0x02, &600u16.to_be_bytes())?;

        // BGNLIB
        write_tag(out, 0x01, 0x02)?;

        // LIBNAME
        write_string_record(out, 0x02, "tpt_silicon_layout")?;

        // UNITS (database units in meters: 1nm = 1e-9)
        let db_units = 1e-9_f64;
        let units = 1e-9_f64;
        let mut units_buf = [0u8; 16];
        units_buf[..8].copy_from_slice(&db_units.to_be_bytes());
        units_buf[8..].copy_from_slice(&units.to_be_bytes());
        write_record(out, 0x03, &units_buf)?;

        // TOPLEVEL structure
        write_tag(out, 0x05, 0x02)?; // BGNSTR
        write_string_record(out, 0x06, &layout.name)?;

        // Die area boundary
        let die = &layout.die_area;
        write_boundary(
            out,
            0,
            0,
            &[
                Point::new(die.lo.x, die.lo.y),
                Point::new(die.hi.x, die.lo.y),
                Point::new(die.hi.x, die.hi.y),
                Point::new(die.lo.x, die.hi.y),
                Point::new(die.lo.x, die.lo.y), // close polygon
            ],
        )?;

        // Placed cells as SREF (structure references)
        for cell in &layout.placements {
            write_sref(out, &cell.cell_name, cell.position)?;
        }

        // Wires as PATH elements
        for wire in &layout.routing.wires {
            let pts = [
                wire.rect.lo,
                Point::new(wire.rect.hi.x, wire.rect.lo.y),
                wire.rect.hi,
                Point::new(wire.rect.lo.x, wire.rect.hi.y),
                wire.rect.lo, // close
            ];
            write_boundary(out, wire.layer, 0, &pts)?;
        }

        // ENDSTR
        write_tag(out, 0x07, 0x02)?;
        // ENDLIB
        write_tag(out, 0x04, 0x02)?;

        Ok(())
    }
}

fn write_record<W: Write>(out: &mut W, tag: u16, data: &[u8]) -> std::io::Result<()> {
    let len = 4 + data.len();
    out.write_all(&(len as u16).to_be_bytes())?;
    out.write_all(&tag.to_be_bytes())?;
    out.write_all(data)?;
    Ok(())
}

fn write_tag<W: Write>(out: &mut W, tag: u16, extra: u16) -> std::io::Result<()> {
    write_record(out, tag, &extra.to_be_bytes())
}

fn write_string_record<W: Write>(out: &mut W, tag: u16, s: &str) -> std::io::Result<()> {
    let mut data = s.as_bytes().to_vec();
    // Pad to even length
    if !data.len().is_multiple_of(2) {
        data.push(0);
    }
    write_record(out, tag, &data)
}

fn write_boundary<W: Write>(
    out: &mut W,
    layer: u16,
    datatype: u16,
    pts: &[Point],
) -> std::io::Result<()> {
    // BOUNDARY record
    write_tag(out, 0x08, 0x02)?;
    // LAYER
    write_record(out, 0x0D, &layer.to_be_bytes())?;
    // DATATYPE
    write_record(out, 0x0E, &datatype.to_be_bytes())?;
    // XY
    let mut xy_data = Vec::with_capacity(pts.len() * 8);
    for pt in pts {
        xy_data.extend_from_slice(&(pt.x as i32).to_be_bytes());
        xy_data.extend_from_slice(&(pt.y as i32).to_be_bytes());
    }
    write_record(out, 0x10, &xy_data)?;
    // ENDEL
    write_tag(out, 0x11, 0x02)
}

fn write_sref<W: Write>(out: &mut W, name: &str, pos: Point) -> std::io::Result<()> {
    // SREF
    write_tag(out, 0x0A, 0x02)?;
    // SNAME
    write_string_record(out, 0x0F, name)?;
    // XY
    let mut xy_data = Vec::with_capacity(8);
    xy_data.extend_from_slice(&(pos.x as i32).to_be_bytes());
    xy_data.extend_from_slice(&(pos.y as i32).to_be_bytes());
    write_record(out, 0x10, &xy_data)?;
    // ENDEL
    write_tag(out, 0x11, 0x02)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::net::NetConnectivity;
    use crate::placement::{CellPlacement, Orientation};
    use crate::routing::RoutingState;

    fn minimal_layout() -> Layout {
        Layout {
            name: "test".into(),
            die_area: Rect::new(0, 0, 10000, 10000),
            row_height: 2720,
            placements: vec![CellPlacement {
                instance_name: "u0".into(),
                cell_name: "sky130_fd_sc_hd__inv_1".into(),
                position: Point::new(0, 0),
                width: 480,
                orientation: Orientation::R0,
            }],
            routing: RoutingState::new(),
            connectivity: NetConnectivity::new(0),
            metadata: Default::default(),
        }
    }

    #[test]
    fn gdsii_writer_produces_valid_header() {
        let layout = minimal_layout();
        let mut buf = Vec::new();
        GdsiiWriter.write(&layout, &mut buf).unwrap();
        // Magic bytes
        assert_eq!(buf[0], 0x06);
        assert_eq!(buf[1], 0x00);
        // HEADER tag (0x0002) at bytes 4-5
        assert_eq!(buf[4], 0x00);
        assert_eq!(buf[5], 0x02);
    }

    #[test]
    fn gdsii_writer_rejects_empty_layout() {
        let layout = Layout {
            name: "empty".into(),
            die_area: Rect::new(0, 0, 1000, 1000),
            row_height: 2720,
            placements: vec![],
            routing: RoutingState::new(),
            connectivity: NetConnectivity::new(0),
            metadata: Default::default(),
        };
        let mut buf = Vec::new();
        assert!(GdsiiWriter.write(&layout, &mut buf).is_err());
    }
}
