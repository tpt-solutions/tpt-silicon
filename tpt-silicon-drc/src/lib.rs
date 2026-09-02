pub mod antenna;
pub mod density;
pub mod drc_rules;
pub mod enclosure;
pub mod lvs;
pub mod protocol;
pub mod report;
pub mod spacing;
pub mod spatial;
pub mod width;

use tpt_silicon_ir::Module;
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

pub use report::{DrcResult, DrcSummary, Severity, Violation};

/// Run all DRC checks on a layout.
pub fn check(layout: &Layout, pdk: &impl Pdk) -> DrcResult {
    let spatial = spatial::SpatialIndex::build(layout);
    let mut violations = Vec::new();

    violations.extend(width::check_min_width(layout, pdk, &spatial));
    violations.extend(spacing::check_spacing(layout, pdk, &spatial));
    violations.extend(enclosure::check_enclosure(layout, pdk, &spatial));
    violations.extend(antenna::check_antenna(layout, pdk));
    violations.extend(density::check_density(layout, pdk));

    let errors = violations.iter().filter(|v| v.severity == Severity::Error).count();
    let warnings = violations.iter().filter(|v| v.severity == Severity::Warning).count();
    let info = violations.len() - errors - warnings;
    let total = violations.len();

    DrcResult {
        violations,
        summary: DrcSummary {
            total_violations: total,
            errors,
            warnings,
            info,
            rules_checked: 5,
            polygons_checked: layout.placements.len() + layout.routing.wires.len(),
        },
    }
}

/// Run LVS check comparing layout against schematic netlist.
pub fn check_lvs(layout: &Layout, netlist: &Module, pdk: &impl Pdk) -> lvs::LvsResult {
    lvs::lvs(layout, netlist, pdk)
}

/// Run protocol-aware DRC on the routed segments vs. the IR's fabric links.
pub fn check_protocol(module: &Module, pairs: &[(String, protocol::RoutedPair)]) -> Vec<Violation> {
    protocol::check_protocol(module, pairs)
}
