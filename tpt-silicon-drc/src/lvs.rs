use tpt_silicon_ir::Module;
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

use crate::report::{Severity, Violation};

/// Result of a Layout vs. Schematic comparison.
#[derive(Debug)]
pub struct LvsResult {
    pub violations: Vec<Violation>,
    pub cells_matched: u32,
    pub cells_extra: u32,
    pub cells_missing: u32,
}

/// Compare layout against schematic netlist.
pub fn lvs(layout: &Layout, netlist: &Module, _pdk: &impl Pdk) -> LvsResult {
    let mut violations = Vec::new();
    let mut cells_matched = 0;
    let mut cells_extra = 0;
    let mut cells_missing = 0;

    // Extract instance names from netlist
    let schematic_instances: std::collections::HashSet<String> = netlist
        .body
        .iter()
        .filter_map(|node| {
            if let tpt_silicon_ir::IrNode::Instance(inst) = node {
                Some(inst.name.clone())
            } else {
                None
            }
        })
        .collect();

    // Extract instance names from layout
    let layout_instances: std::collections::HashSet<String> =
        layout.placements.iter().map(|c| c.instance_name.clone()).collect();

    // Check for missing cells (in schematic but not in layout)
    for name in &schematic_instances {
        if !layout_instances.contains(name) {
            cells_missing += 1;
            violations.push(Violation {
                rule: "LVS_MISSING_CELL".into(),
                severity: Severity::Error,
                location: tpt_silicon_layout::geometry::Rect::new(0, 0, 0, 0),
                message: format!("Cell '{}' in schematic but not in layout", name),
                auto_fix: None,
            });
        } else {
            cells_matched += 1;
        }
    }

    // Check for extra cells (in layout but not in schematic)
    for name in &layout_instances {
        if !schematic_instances.contains(name) {
            cells_extra += 1;
            violations.push(Violation {
                rule: "LVS_EXTRA_CELL".into(),
                severity: Severity::Warning,
                location: tpt_silicon_layout::geometry::Rect::new(0, 0, 0, 0),
                message: format!("Cell '{}' in layout but not in schematic", name),
                auto_fix: None,
            });
        }
    }

    LvsResult { violations, cells_matched, cells_extra, cells_missing }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::{Point, Rect};
    use tpt_silicon_layout::placement::{CellPlacement, Orientation};

    fn module_with_one_cell() -> Module {
        let mut m = Module::new("test");
        m.body.push(tpt_silicon_ir::IrNode::Instance(tpt_silicon_ir::Instance {
            name: "u0".into(),
            module: "sky130_fd_sc_hd__inv_1".into(),
            connections: vec![],
        }));
        m
    }

    #[test]
    fn matching_layout_and_schematic() {
        let m = module_with_one_cell();
        let mut layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        layout.placements.push(CellPlacement {
            instance_name: "u0".into(),
            cell_name: "sky130_fd_sc_hd__inv_1".into(),
            position: Point::new(0, 0),
            width: 480,
            orientation: Orientation::R0,
        });
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let result = lvs(&layout, &m, &pdk);
        assert_eq!(result.cells_matched, 1);
        assert_eq!(result.cells_missing, 0);
        assert_eq!(result.cells_extra, 0);
    }

    #[test]
    fn detects_missing_cell() {
        let m = module_with_one_cell();
        let layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        let pdk = tpt_silicon_pdk::Sky130Hd;
        let result = lvs(&layout, &m, &pdk);
        assert_eq!(result.cells_missing, 1);
        assert!(!result.violations.is_empty());
    }
}
