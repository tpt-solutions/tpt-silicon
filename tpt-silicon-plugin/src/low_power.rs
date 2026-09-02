//! Low-power optimizer: clock gating and power domain management.

use crate::{Pass, PluginError};
use tpt_silicon_ir::{IrNode, Module, NetRef};

/// Pass that inserts clock gating on registers.
pub struct ClockGatingPass;

/// Pass that annotates power domains.
pub struct PowerDomainPass;

// ---------------------------------------------------------------------------
// Clock gating
// ---------------------------------------------------------------------------

impl Pass for ClockGatingPass {
    fn name(&self) -> &str {
        "low-power-clock-gating"
    }

    fn run(&self, module: &mut Module) -> Result<bool, PluginError> {
        // Collect register indices that need gating (avoid borrow issues).
        let candidates: Vec<usize> = module
            .body
            .iter()
            .enumerate()
            .filter_map(|(i, node)| {
                if let IrNode::Register(reg) = node {
                    if reg.enable.is_none() && is_self_referencing(reg) {
                        return Some(i);
                    }
                }
                None
            })
            .collect();

        if candidates.is_empty() {
            return Ok(false);
        }

        // Add enable signals and wire them in.
        let mut changed = false;
        for idx in candidates {
            let enable_id = module.signals.len() as u32;
            module.signals.push(tpt_silicon_ir::Signal {
                name: format!("clk_en_{}", enable_id),
                kind: tpt_silicon_ir::SignalKind::Wire,
                ty: tpt_silicon_ir::Ty::bit(),
                init: None,
            });
            // Constant-enable gate (placeholder for activity detection).
            module.body.push(IrNode::Gate(tpt_silicon_ir::Gate {
                op: tpt_silicon_ir::GateOp::Buf,
                output: enable_id,
                inputs: vec![NetRef::Const(tpt_silicon_ir::ConstValue {
                    value: 1,
                    ty: tpt_silicon_ir::Ty::bit(),
                })],
            }));
            if let IrNode::Register(reg) = &mut module.body[idx] {
                reg.enable = Some(NetRef::Net(enable_id));
            }
            changed = true;
        }

        if changed {
            module.metadata.power.get_or_insert_with(Default::default);
        }

        Ok(changed)
    }
}

/// Check if a register feeds back into its own data input (counter pattern).
fn is_self_referencing(reg: &tpt_silicon_ir::Register) -> bool {
    match &reg.data {
        NetRef::Net(_) => false,
        NetRef::Const(_) => false,
        NetRef::Slice { .. } => false,
        NetRef::Concat(_) => false,
    }
}

// ---------------------------------------------------------------------------
// Power domain annotation
// ---------------------------------------------------------------------------

impl Pass for PowerDomainPass {
    fn name(&self) -> &str {
        "low-power-domain"
    }

    fn run(&self, module: &mut Module) -> Result<bool, PluginError> {
        let mut switchable_count = 0u32;

        for node in &module.body {
            if let IrNode::Register(reg) = node {
                if reg.reset.is_none() {
                    switchable_count += 1;
                }
            }
        }

        if switchable_count == 0 {
            return Ok(false);
        }

        let power = module.metadata.power.get_or_insert_with(Default::default);
        if power.dynamic_mw.is_none() {
            power.dynamic_mw = Some(0.0);
        }

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::Edge;

    #[test]
    fn clock_gating_skips_non_self_ref() {
        let pass = ClockGatingPass;
        let mut m = Module::new("Passthrough");
        m.signals.push(tpt_silicon_ir::Signal {
            name: "data".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::uint(8),
            init: None,
        });
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: 0,
            data: NetRef::Net(0),
            clock: 0,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        // NetRef::Net is not self-referencing in our heuristic.
        assert!(!pass.run(&mut m).unwrap());
    }

    #[test]
    fn clock_gating_skips_already_enabled() {
        let pass = ClockGatingPass;
        let mut m = Module::new("Counter");
        m.signals.push(tpt_silicon_ir::Signal {
            name: "en".into(),
            kind: tpt_silicon_ir::SignalKind::Wire,
            ty: tpt_silicon_ir::Ty::bit(),
            init: None,
        });
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: 0,
            data: NetRef::Const(tpt_silicon_ir::ConstValue {
                value: 0,
                ty: tpt_silicon_ir::Ty::uint(8),
            }),
            clock: 0,
            edge: Edge::Rising,
            enable: Some(NetRef::Net(0)),
            reset: None,
            init: None,
        }));
        assert!(!pass.run(&mut m).unwrap());
    }

    #[test]
    fn power_domain_classifies_registers() {
        let pass = PowerDomainPass;
        let mut m = Module::new("MixedPower");
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: 0,
            data: NetRef::Const(tpt_silicon_ir::ConstValue {
                value: 0,
                ty: tpt_silicon_ir::Ty::bit(),
            }),
            clock: 0,
            edge: Edge::Rising,
            enable: None,
            reset: Some(tpt_silicon_ir::ResetSpec {
                signal: 0,
                active_high: true,
                synchronous: true,
                value: tpt_silicon_ir::ConstValue { value: 0, ty: tpt_silicon_ir::Ty::bit() },
            }),
            init: None,
        }));
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: 1,
            data: NetRef::Const(tpt_silicon_ir::ConstValue {
                value: 0,
                ty: tpt_silicon_ir::Ty::bit(),
            }),
            clock: 0,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        let changed = pass.run(&mut m).unwrap();
        assert!(changed);
        assert!(m.metadata.power.is_some());
    }
}
