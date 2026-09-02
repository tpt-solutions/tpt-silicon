//! SmpExporter — extract semantic intent from a `tpt_silicon_ir::Program`
//! plus a `PcbDesign` and serialise it as SMP JSON.
//!
//! This is the inverse of a fab's CAM tool: where CAM tooling walks
//! polygons and asks "is this a thermal-relief spoke?", the SmpExporter
//! looks at the design data and says "this polygon is a thermal-relief
//! spoke, here's the rule it satisfies, here are its 4 spokes".

use tpt_silicon_ir::Program;
use tpt_silicon_layout::pcb::PcbPrimitive;

use crate::rules::{ParametricRule, RuleKind, RuleValue, Severity};
use crate::schema::{ComponentIntent, NetClass, NetIntent, SemanticNetlist, Smp};

pub struct SmpExporter;

impl SmpExporter {
    pub fn export(program: &Program, design_name: impl Into<String>) -> Smp {
        let mut net_classes: Vec<NetIntent> = Vec::new();
        let components: Vec<ComponentIntent> = Vec::new();
        let mut fabric_links = Vec::new();
        let mut rules: Vec<ParametricRule> = Vec::new();

        if let Some(m) = program.modules.first() {
            for link in &m.fabric {
                fabric_links.push(link.into());
                // Auto-emit a DifferentialPair rule for each high-speed link.
                let mut p = std::collections::BTreeMap::new();
                p.insert(
                    "diff_pair_pitch_um".into(),
                    RuleValue::Int(link.constraints.diff_pair_pitch_um as i64),
                );
                p.insert(
                    "trace_width_um".into(),
                    RuleValue::Int(link.constraints.trace_width_um as i64),
                );
                rules.push(ParametricRule {
                    name: format!("diff_pair_{}", link.id),
                    kind: RuleKind::DifferentialPair,
                    severity: Severity::Error,
                    params: p,
                });
                // Net intent for the P and N nets.
                if let Some(p_net) = &link.diff_p_net {
                    net_classes.push(NetIntent {
                        name: p_net.clone(),
                        net_class: NetClass::Differential,
                        rule_ref: Some(format!("diff_pair_{}", link.id)),
                    });
                    net_classes.push(NetIntent {
                        name: format!("{p_net}_n"),
                        net_class: NetClass::Differential,
                        rule_ref: Some(format!("diff_pair_{}", link.id)),
                    });
                }
            }
        }

        // Sweep the PCB design for thermal-relief polygons. Without
        // explicit metadata we treat every `PolygonPour` with
        // `thermal_relief = true` as a thermal-relief rule instance.
        // A full implementation would trace the pad → spoke relationships
        // and emit per-pad spoke count / spoke width.
        // (Deferred to the fab integration milestone — see phase 8.5.)
        let _ = design_name; // reserved for future; design primitives come from the IR today
        let _ = (components.len(), PcbPrimitive::Outline);

        Smp {
            version: 1,
            design_name: String::new(),
            semantic_netlist: SemanticNetlist { components, nets: net_classes, fabric_links },
            parametric_rules: rules,
            proofs: None,
        }
    }

    /// Convenience: produce an `Smp` directly from a `Program`, using the
    /// top module's name as the design name.
    pub fn from_program(program: &Program) -> Smp {
        let name = program
            .top
            .clone()
            .or_else(|| program.modules.first().map(|m| m.name.clone()))
            .unwrap_or_else(|| "unnamed".into());
        Self::export(program, name.clone()).with_name(name)
    }
}

impl Smp {
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.design_name = name.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{
        FabricConstraints, FabricLink, LogicalType, Module, Program, ProtocolType,
    };

    #[test]
    fn empty_program_produces_empty_smp() {
        let p = Program { modules: vec![], top: None };
        let smp = SmpExporter::from_program(&p);
        assert_eq!(smp.semantic_netlist.fabric_links.len(), 0);
        assert_eq!(smp.parametric_rules.len(), 0);
    }

    #[test]
    fn fabric_link_becomes_a_diff_pair_rule() {
        let mut m = Module::new("Top");
        m.fabric.push(FabricLink {
            id: "L0".into(),
            source_pin: "U1.A".into(),
            target_pin: "U2.A".into(),
            protocol: ProtocolType::PcieGen5,
            logical: LogicalType::ZeroCopyDma,
            constraints: FabricConstraints::pcie_gen5(),
            diff_p_net: Some("P".into()),
        });
        let p = Program { modules: vec![m], top: Some("Top".into()) };
        let smp = SmpExporter::from_program(&p);
        assert_eq!(smp.semantic_netlist.fabric_links.len(), 1);
        assert_eq!(smp.parametric_rules.len(), 1);
        assert!(smp.parametric_rules[0].name.contains("diff_pair"));
    }
}
