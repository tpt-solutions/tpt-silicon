pub mod cells;
pub mod layers;
pub mod rules;
pub mod tech;

pub use cells::{CellDef, CellSite, PinDef, PinDirection, PortShape, PowerPinDef, Rect, TimingArc};
pub use layers::{LayerDef, LayerId, LayerPurpose};
pub use rules::DesignRule;
pub use tech::{MetalDir, TechParams};

/// Trait for PDK-agnostic cell and rule lookup.
/// `tpt-silicon-place` and `tpt-silicon-drc` depend on this, not on concrete SkyWater types.
pub trait Pdk {
    fn name(&self) -> &str;
    fn cells(&self) -> &[CellDef];
    fn cell_by_name(&self, name: &str) -> Option<&CellDef>;
    fn layers(&self) -> &[LayerDef];
    fn rules(&self) -> &[DesignRule];
    fn tech(&self) -> &TechParams;
}

/// SkyWater 130nm `sky130_fd_sc_hd` standard cell library.
pub struct Sky130Hd;

impl Pdk for Sky130Hd {
    fn name(&self) -> &str {
        "sky130_fd_sc_hd"
    }

    fn cells(&self) -> &[CellDef] {
        &cells::CELLS
    }

    fn cell_by_name(&self, name: &str) -> Option<&CellDef> {
        cells::CELLS.iter().find(|c| c.name == name)
    }

    fn layers(&self) -> &[LayerDef] {
        layers::LAYERS
    }

    fn rules(&self) -> &[rules::DesignRule] {
        rules::RULES
    }

    fn tech(&self) -> &TechParams {
        &tech::SKY130_TECH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky130hd_cell_lookup() {
        let pdk = Sky130Hd;
        assert!(pdk.cell_by_name("sky130_fd_sc_hd__inv_1").is_some());
        assert!(pdk.cell_by_name("sky130_fd_sc_hd__and2_1").is_some());
        assert!(pdk.cell_by_name("sky130_fd_sc_hd__dfxtp_1").is_some());
        assert!(pdk.cell_by_name("nonexistent_cell").is_none());
    }

    #[test]
    fn sky130hd_has_all_ten_cells() {
        let pdk = Sky130Hd;
        assert_eq!(pdk.cells().len(), 10);
    }

    #[test]
    fn sky130hd_has_rules_and_layers() {
        let pdk = Sky130Hd;
        assert!(!pdk.rules().is_empty());
        assert!(!pdk.layers().is_empty());
    }
}
