//! Default `ManufacturingExporter` impl — runs every per-domain exporter and
//! returns the combined bundle. Optionally packages into a zip or directory.

use crate::bom;
use crate::cpl;
use crate::drill;
use crate::gerber;
use crate::package;
use crate::{
    CamError, ExportKind, ExportTarget, ManufacturingBundle, ManufacturingExporter, PcbDesign,
};

pub struct StandardCamExporter {
    pub kind: ExportKind,
}

impl ManufacturingExporter for StandardCamExporter {
    fn export(
        &self,
        design: &PcbDesign,
        target: ExportTarget,
    ) -> Result<ManufacturingBundle, CamError> {
        let bundle = build_bundle(design)?;
        write_to_target(&bundle, target)?;
        Ok(bundle)
    }
}

/// Build the full bundle without writing anywhere.
pub fn build_bundle(design: &PcbDesign) -> Result<ManufacturingBundle, CamError> {
    let mut bundle = ManufacturingBundle::default();
    bundle.extend(gerber::export_all(design)?);
    bundle.extend(drill::export_all(design)?);
    bundle.extend(bom::export_all(design));
    bundle.extend(cpl::export_all(design));
    Ok(bundle)
}

pub fn write_to_target(bundle: &ManufacturingBundle, target: ExportTarget) -> Result<(), CamError> {
    match target {
        ExportTarget::Zip { output_path } => package::write_zip(bundle, output_path),
        ExportTarget::Dir { output_dir } => package::write_dir(bundle, output_dir),
        ExportTarget::PcbWayExpress | ExportTarget::JlcPcb => Err(CamError::NoCopperLayers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use tpt_silicon_layout::geometry::Rect;
    use tpt_silicon_layout::pcb::{CopperLayer, PcbPrimitive, Segment, Stackup};

    #[test]
    fn end_to_end_zip_export() {
        let s = Stackup::fr4_4layer();
        let mut d = PcbDesign::new("test_board", s, Rect::new(0, 0, 50_000_000, 50_000_000));
        d.add_primitive(PcbPrimitive::Trace(Segment {
            layer: CopperLayer::Top,
            width_um: 200,
            start: tpt_silicon_layout::geometry::Point::new(1_000_000, 1_000_000),
            end: tpt_silicon_layout::geometry::Point::new(10_000_000, 1_000_000),
            net: "VCC".into(),
        }));
        d.add_primitive(PcbPrimitive::Outline(d.outline));

        let dir = tempdir().unwrap();
        let zip_path = dir.path().join("fab.zip");
        let exporter = StandardCamExporter { kind: ExportKind::GerberZip };
        let bundle = exporter
            .export(&d, ExportTarget::Zip { output_path: zip_path.to_string_lossy().to_string() })
            .unwrap();

        assert!(!bundle.file_names().collect::<Vec<_>>().is_empty());
        assert!(zip_path.exists());
    }
}
