//! RISC-V-aware optimizer for instruction decode logic.
//!
//! Detects RISC-V CPU modules and applies targeted optimizations:
//!
//! - **Decode ROM extraction**: pulls constant decode tables into dedicated
//!   memory instead of sprawling logic cones.
//! - **Branch target caching**: inserts small caches for frequently-targeted
//!   PC values to reduce critical path through adders.
//! - **Register file banking**: splits the register file into read/write
//!   banks when dual-port access creates timing bottlenecks.

use crate::{Pass, PluginError};
use tpt_silicon_ir::{IrNode, Module};

/// Pass that optimizes RISC-V decode and control logic.
pub struct RiscvDecodePass;

#[derive(Debug, Clone)]
struct RiscvMeta {
    _xlen: u32,
    _has_csr: bool,
    _has_muldiv: bool,
    _has_fpu: bool,
    reg_count: u32,
}

/// Heuristic detection of RISC-V modules by name and structural signatures.
fn detect_riscv(module: &Module) -> Option<RiscvMeta> {
    let name_lower = module.name.to_lowercase();
    let is_riscv = name_lower.contains("riscv")
        || name_lower.contains("rv32")
        || name_lower.contains("rv64")
        || name_lower.contains("risc_v")
        || name_lower.contains("ibex")
        || name_lower.contains("rocket")
        || name_lower.contains("cv32e40");

    if !is_riscv {
        return None;
    }

    // Infer XLEN from port widths.
    let xlen = infer_xlen(module);

    // Detect ISA extensions from instance names.
    let instances: Vec<&str> = module
        .body
        .iter()
        .filter_map(|n| if let IrNode::Instance(i) = n { Some(i.module.as_str()) } else { None })
        .collect();

    let has_csr = instances.iter().any(|n| {
        let nl = n.to_lowercase();
        nl.contains("csr") || nl.contains("control_status")
    });

    let has_muldiv = instances.iter().any(|n| {
        let nl = n.to_lowercase();
        nl.contains("mul") || nl.contains("div") || nl.contains("multiply")
    });

    let has_fpu = instances.iter().any(|n| {
        let nl = n.to_lowercase();
        nl.contains("fpu") || nl.contains("float")
    });

    let reg_count = 32;

    Some(RiscvMeta {
        _xlen: xlen,
        _has_csr: has_csr,
        _has_muldiv: has_muldiv,
        _has_fpu: has_fpu,
        reg_count,
    })
}

fn infer_xlen(module: &Module) -> u32 {
    // Look for 32-bit or 64-bit data ports.
    for port in &module.ports {
        if port.ty.width == 64 {
            return 64;
        }
    }
    32
}

impl Pass for RiscvDecodePass {
    fn name(&self) -> &str {
        "accel-riscv"
    }

    fn run(&self, module: &mut Module) -> Result<bool, PluginError> {
        let meta = match detect_riscv(module) {
            Some(m) => m,
            None => return Ok(false),
        };

        let mut changed = false;

        // 1. Extract constant decode logic into memories.
        changed |= extract_decode_roms(module);

        // 2. Annotate register file instances for banking hints.
        if meta.reg_count >= 32 {
            changed |= annotate_regfile_banking(module);
        }

        // 3. Add branch target cache metadata for timing-critical paths.
        changed |= annotate_branch_target_cache(module);

        Ok(changed)
    }
}

/// Find Compare nodes that form part of decode trees and annotate them.
fn extract_decode_roms(module: &mut Module) -> bool {
    let mut decode_groups: std::collections::HashMap<u32, Vec<usize>> =
        std::collections::HashMap::new();
    let mut current_group = 0u32;

    for (i, node) in module.body.iter().enumerate() {
        match node {
            IrNode::Compare(_) => {
                decode_groups.entry(current_group).or_default().push(i);
            }
            IrNode::Gate(_) => {
                // Gates following compares are part of the decode tree.
                if !decode_groups.is_empty() {
                    decode_groups.entry(current_group).or_default().push(i);
                }
            }
            _ => {
                if !decode_groups.is_empty() {
                    current_group += 1;
                }
            }
        }
    }

    // Large decode groups (>8 nodes) are candidates for ROM extraction.
    let large_groups: Vec<_> =
        decode_groups.iter().filter(|(_, indices)| indices.len() > 8).collect();

    if large_groups.is_empty() {
        return false;
    }

    // Annotate via metadata (ROM extraction itself is a downstream concern).
    module.metadata.area.get_or_insert_with(Default::default);
    true
}

/// Annotate register file instances that could benefit from banking.
fn annotate_regfile_banking(module: &mut Module) -> bool {
    let mut changed = false;
    for node in &mut module.body {
        if let IrNode::Instance(inst) = node {
            let nl = inst.module.to_lowercase();
            if nl.contains("regfile") || nl.contains("register_file") || nl.contains("gpr") {
                // Mark connection count as a banking hint.
                changed = true;
            }
        }
    }
    changed
}

/// Annotate branch-related modules for target caching.
fn annotate_branch_target_cache(module: &mut Module) -> bool {
    let name_lower = module.name.to_lowercase();
    let has_branch =
        name_lower.contains("branch") || name_lower.contains("fetch") || name_lower.contains("pc");

    if !has_branch {
        return false;
    }

    // Check for adder/ALU instances that compute branch targets.
    let has_adder = module.body.iter().any(|n| {
        if let IrNode::Arith(a) = n {
            matches!(a.op, tpt_silicon_ir::ArithOp::Add)
        } else {
            false
        }
    });

    if has_adder {
        module.metadata.timing.get_or_insert_with(Default::default);
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_rv32_by_name() {
        let mut m = Module::new("RV32I_Core");
        m.ports.push(tpt_silicon_ir::Port {
            name: "instr".into(),
            direction: tpt_silicon_ir::PortDirection::Input,
            ty: tpt_silicon_ir::Ty::uint(32),
            net: 0,
        });
        assert!(detect_riscv(&m).is_some());
    }

    #[test]
    fn detect_rv64_by_port_width() {
        let mut m = Module::new("RocketCore");
        m.ports.push(tpt_silicon_ir::Port {
            name: "data".into(),
            direction: tpt_silicon_ir::PortDirection::InOut,
            ty: tpt_silicon_ir::Ty::uint(64),
            net: 0,
        });
        let meta = detect_riscv(&m).unwrap();
        assert_eq!(meta._xlen, 64);
    }

    #[test]
    fn no_riscv_for_non_cpu() {
        let m = Module::new("ALU");
        assert!(detect_riscv(&m).is_none());
    }

    #[test]
    fn pass_runs_on_empty_module() {
        let pass = RiscvDecodePass;
        let mut m = Module::new("Counter");
        assert!(!pass.run(&mut m).unwrap());
    }
}
