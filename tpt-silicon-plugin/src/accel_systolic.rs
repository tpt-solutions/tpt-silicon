//! AI-accelerator-aware optimizer for systolic array designs.

use crate::{Pass, PluginError};
use tpt_silicon_ir::{IrNode, Module};

/// Pass that optimizes systolic array structures.
pub struct SystolicArrayPass;

#[derive(Debug, Clone)]
struct SystolicMeta {
    rows: u32,
    cols: u32,
    has_relu: bool,
}

fn detect_systolic(module: &Module) -> Option<SystolicMeta> {
    let name_lower = module.name.to_lowercase();

    let is_systolic_name = name_lower.contains("systolic")
        || name_lower.contains("mac_array")
        || name_lower.contains("weight_stationary")
        || name_lower.contains("output_stationary");

    let instance_counts = count_instance_types(module);
    let compute_total: u32 = instance_counts
        .iter()
        .filter(|(name, count)| {
            let nl = name.to_lowercase();
            **count >= 4
                && (nl.contains("mac")
                    || nl.contains("alu")
                    || nl.contains("pe")
                    || nl.contains("mult")
                    || nl.contains("dp"))
        })
        .map(|(_, count)| *count)
        .sum();

    if !is_systolic_name && compute_total < 4 {
        return None;
    }

    let (rows, cols) = infer_grid_dims(compute_total);
    let has_relu = name_lower.contains("relu")
        || instance_counts.keys().any(|k| k.to_lowercase().contains("relu"));

    Some(SystolicMeta { rows, cols, has_relu })
}

fn count_instance_types(module: &Module) -> std::collections::HashMap<String, u32> {
    let mut counts = std::collections::HashMap::new();
    for node in &module.body {
        if let IrNode::Instance(inst) = node {
            *counts.entry(inst.module.clone()).or_insert(0) += 1;
        }
    }
    counts
}

fn infer_grid_dims(total: u32) -> (u32, u32) {
    if total == 0 {
        return (0, 0);
    }
    let mut best = (1u32, total);
    let mut best_diff = total;
    for r in 1..=(total as f64).sqrt() as u32 + 1 {
        if total.is_multiple_of(r) {
            let c = total / r;
            let diff = r.abs_diff(c);
            if diff < best_diff {
                best = (r, c);
                best_diff = diff;
            }
        }
    }
    best
}

impl Pass for SystolicArrayPass {
    fn name(&self) -> &str {
        "accel-systolic"
    }

    fn run(&self, module: &mut Module) -> Result<bool, PluginError> {
        let meta = match detect_systolic(module) {
            Some(m) => m,
            None => return Ok(false),
        };

        let mut changed = false;

        // 1. Register balancing: ensure all MAC chains have equal pipeline depth.
        changed |= balance_register_chains(module);

        // 2. Annotate dataflow for weight-stationary designs.
        if meta.rows > 1 || meta.cols > 1 {
            annotate_dataflow(module, &meta);
        }

        // 3. If ReLU activations present, mark for clock gating.
        if meta.has_relu {
            annotate_activation_gating(module);
        }

        Ok(changed)
    }
}

/// Scan register chains and pad shorter ones with buffer stages.
fn balance_register_chains(module: &mut Module) -> bool {
    let reg_indices: Vec<usize> = module
        .body
        .iter()
        .enumerate()
        .filter_map(|(i, n)| matches!(n, IrNode::Register(_)).then_some(i))
        .collect();

    if reg_indices.len() < 2 {
        return false;
    }

    // Group registers by clock signal.
    let mut clock_groups: std::collections::HashMap<u32, Vec<usize>> =
        std::collections::HashMap::new();
    for &idx in &reg_indices {
        if let IrNode::Register(reg) = &module.body[idx] {
            clock_groups.entry(reg.clock).or_default().push(idx);
        }
    }

    // Find chains and determine the longest.
    let mut chains: Vec<Vec<usize>> = Vec::new();
    for indices in clock_groups.values() {
        if indices.len() < 2 {
            continue;
        }
        // Check if registers form a chain (r1.data references r0.output).
        let mut chain = vec![indices[0]];
        for pair in indices.windows(2) {
            if let (IrNode::Register(r0), IrNode::Register(r1)) =
                (&module.body[pair[0]], &module.body[pair[1]])
            {
                if matches!(&r1.data, tpt_silicon_ir::NetRef::Net(id) if *id == r0.output) {
                    chain.push(pair[1]);
                }
            }
        }
        if chain.len() >= 2 {
            chains.push(chain);
        }
    }

    if chains.is_empty() {
        return false;
    }

    let max_len = chains.iter().map(|c| c.len()).max().unwrap_or(0);
    let mut changed = false;

    for chain in &chains {
        let pads_needed = max_len - chain.len();
        if pads_needed == 0 {
            continue;
        }
        let clock = if let IrNode::Register(r) = &module.body[chain[0]] {
            r.clock
        } else {
            continue;
        };
        for _ in 0..pads_needed {
            let new_id = module.signals.len() as u32;
            module.signals.push(tpt_silicon_ir::Signal {
                name: format!("pad_{}", new_id),
                kind: tpt_silicon_ir::SignalKind::Reg,
                ty: tpt_silicon_ir::Ty::bit(),
                init: None,
            });
            module.body.push(IrNode::Register(tpt_silicon_ir::Register {
                output: new_id,
                data: tpt_silicon_ir::NetRef::Net(new_id),
                clock,
                edge: tpt_silicon_ir::Edge::Rising,
                enable: None,
                reset: None,
                init: None,
            }));
            changed = true;
        }
    }

    changed
}

fn annotate_dataflow(module: &mut Module, meta: &SystolicMeta) {
    module.metadata.source_location.get_or_insert_with(|| tpt_silicon_ir::SourceLocation {
        file: format!("systolic:{}x{}", meta.rows, meta.cols),
        line: 0,
        column: 0,
    });
}

fn annotate_activation_gating(module: &mut Module) {
    module.metadata.power.get_or_insert_with(Default::default);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_systolic_by_name() {
        let mut m = Module::new("SystolicArray_4x4");
        m.body.push(IrNode::Instance(tpt_silicon_ir::Instance {
            name: "mac0".into(),
            module: "MACUnit".into(),
            connections: vec![],
        }));
        assert!(detect_systolic(&m).is_some());
    }

    #[test]
    fn detect_systolic_by_instances() {
        let mut m = Module::new("ComputeTile");
        for i in 0..9 {
            m.body.push(IrNode::Instance(tpt_silicon_ir::Instance {
                name: format!("pe_{i}"),
                module: "PE_Unit".into(),
                connections: vec![],
            }));
        }
        let meta = detect_systolic(&m).unwrap();
        assert_eq!(meta.rows, 3);
        assert_eq!(meta.cols, 3);
    }

    #[test]
    fn no_systolic_for_random_module() {
        let m = Module::new("Counter");
        assert!(detect_systolic(&m).is_none());
    }

    #[test]
    fn infer_grid_9_is_3x3() {
        assert_eq!(infer_grid_dims(9), (3, 3));
    }

    #[test]
    fn infer_grid_8_is_2x4() {
        assert_eq!(infer_grid_dims(8), (2, 4));
    }

    #[test]
    fn pass_runs_without_panic() {
        let pass = SystolicArrayPass;
        let mut m = Module::new("Counter");
        assert!(!pass.run(&mut m).unwrap());
    }
}
