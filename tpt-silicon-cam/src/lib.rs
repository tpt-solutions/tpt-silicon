//! CAM / manufacturing export for TPT Silicon PCB layouts.
//!
//! Provides a single [`ManufacturingExporter`] trait that turns a `PcbDesign`
//! (board outline + stackup + primitive index) into the standard set of files
//! a PCB fab expects: per-layer Gerber (RS-274X), Excellon NC drill, BOM,
//! pick-and-place (CPL), all packaged into a single `.zip`.
//!
//! All exporters are pure Rust — no shelling out to KiCad / gerbv / etc.

pub mod bom;
pub mod cpl;
pub mod drill;
pub mod exporter;
pub mod gerber;
pub mod package;
pub mod target;

pub use exporter::StandardCamExporter;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use target::ExportTarget;

use tpt_silicon_ir::Program;
use tpt_silicon_layout::geometry::Rect;
use tpt_silicon_layout::pcb::{CopperLayer, PcbPrimitive, Stackup};

/// What an exporter produces. For most PCB fabs this is a directory tree of files;
/// [`ExportTarget::PcbWayExpress`] is the live API integration (out of scope for 8.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportKind {
    /// Per-layer Gerber + drill + BOM + CPL, packaged into one zip.
    GerberZip,
    /// Same as `GerberZip` but unpacked into a directory tree.
    GerberDir,
}

#[derive(Debug, Error)]
pub enum CamError {
    #[error("no copper layers in stackup")]
    NoCopperLayers,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

/// A complete PCB design ready for manufacturing export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PcbDesign {
    pub name: String,
    pub stackup: Stackup,
    pub outline: Rect,
    pub primitives: Vec<PcbPrimitive>,
    /// Reference designators → part metadata (populated when a `Program` is provided
    /// or by the front-end; may be empty for synthetic tests).
    pub parts: BTreeMap<String, PartInfo>,
    /// Optional TPT IR for netlist-derived exports (BOM comes from here when set).
    pub ir: Option<Program>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartInfo {
    pub ref_des: String,
    pub value: String,
    pub footprint: String,
    pub manufacturer: Option<String>,
    pub mpn: Option<String>,
}

impl PartInfo {
    pub fn new(
        ref_des: impl Into<String>,
        value: impl Into<String>,
        footprint: impl Into<String>,
    ) -> Self {
        Self {
            ref_des: ref_des.into(),
            value: value.into(),
            footprint: footprint.into(),
            manufacturer: None,
            mpn: None,
        }
    }
}

impl PcbDesign {
    pub fn new(name: impl Into<String>, stackup: Stackup, outline: Rect) -> Self {
        Self {
            name: name.into(),
            stackup,
            outline,
            primitives: Vec::new(),
            parts: BTreeMap::new(),
            ir: None,
        }
    }

    pub fn add_primitive(&mut self, p: PcbPrimitive) {
        self.primitives.push(p);
    }

    pub fn add_part(&mut self, part: PartInfo) {
        self.parts.insert(part.ref_des.clone(), part);
    }

    pub fn copper_layers(&self) -> Vec<CopperLayer> {
        self.stackup.copper_layers()
    }

    /// Group primitives by Gerber layer index (matches the stackup's copper layer order).
    /// Always populates one entry per copper layer (possibly empty) so downstream exporters
    /// can emit one Gerber file per layer even on unpopulated layers.
    pub fn primitives_by_layer(&self) -> BTreeMap<u16, Vec<PcbPrimitive>> {
        let total = self.copper_layers().len() as u16;
        let mut out: BTreeMap<u16, Vec<PcbPrimitive>> = BTreeMap::new();
        for cu in self.copper_layers() {
            out.insert(cu.index(total), Vec::new());
        }
        for p in &self.primitives {
            if let Some(idx) = p.gerber_layer(total) {
                out.entry(idx).or_default().push(p.clone());
            }
        }
        out
    }
}

/// A unified entry point — one `export()` call returns every artefact a fab needs.
pub trait ManufacturingExporter {
    fn export(
        &self,
        design: &PcbDesign,
        target: ExportTarget,
    ) -> Result<ManufacturingBundle, CamError>;
}

/// Everything an exporter produces, named and ready to be written out.
#[derive(Debug, Clone, Default)]
pub struct ManufacturingBundle {
    pub files: Vec<NamedFile>,
}

impl ManufacturingBundle {
    pub fn push(&mut self, name: impl Into<String>, contents: String) {
        self.files.push(NamedFile { name: name.into(), contents });
    }

    pub fn extend(&mut self, other: ManufacturingBundle) {
        self.files.extend(other.files);
    }

    pub fn find(&self, name: &str) -> Option<&str> {
        self.files.iter().find(|f| f.name == name).map(|f| f.contents.as_str())
    }

    pub fn file_names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|f| f.name.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct NamedFile {
    pub name: String,
    pub contents: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_are_grouped_by_layer() {
        let s = Stackup::fr4_4layer();
        let mut design = PcbDesign::new("test", s.clone(), Rect::new(0, 0, 10_000_000, 10_000_000));
        design.add_primitive(PcbPrimitive::Outline(design.outline));
        let by_layer = design.primitives_by_layer();
        assert!(!by_layer.is_empty());
        // All copper layers exist as keys (even when empty) — used by Gerber export.
        for cu in s.copper_layers() {
            let idx = cu.index(s.copper_layers().len() as u16);
            assert!(by_layer.contains_key(&idx));
        }
    }
}
