//! Scan-chain insertion: transforms every `Register` in the top module's
//! elaborated netlist into a mux-D scan cell.
//!
//! Per flop `q` with functional data `D` (and optional enable `EN`):
//!
//! ```text
//! hold  = EN ? D : q        (only when the register had an enable)
//! d'    = scan_enable ? SI : hold
//! q     = clock edge → d'
//! ```
//!
//! Vector registers are bit-blasted: each bit becomes its own scan flop
//! (`q__0`, `q__1`, …), and a `Buf` gate re-combines them into the original
//! wide net so every downstream full-width or sliced reference keeps
//! working. Within a register, bit 0 enters the chain first; registers are
//! chained in body order, grouped into one chain per (clock, edge) domain
//! with per-domain `scan_in`/`scan_out` ports and one shared `scan_enable`.

use crate::DftError;
use serde::{Deserialize, Serialize};
use tpt_silicon_ir::{
    ConstValue, Edge, Gate, GateOp, IrNode, Module, Mux, NetId, NetRef, Port, PortDirection,
    Program, Register, ResetSpec, Signal, SignalKind, Ty,
};

/// One scan flop in a chain: the net holding its captured value, in chain
/// order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanCell {
    /// Bit `i` of the stimulus/response vectors belongs to cell `i`.
    pub flop_net: NetId,
    /// Human-readable cell name (the register/bit it came from).
    pub name: String,
}

/// One scan chain: the scan flops of a single (clock, edge) domain, in
/// shift order. Feeding the stimulus bit `N - 1 - i` on shift edge `i`
/// leaves `stimulus[i]` in `cells[i]` after the shift-in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanChain {
    /// Name of the clock net this chain clocks on.
    pub clock: String,
    pub edge: Edge,
    pub scan_enable: String,
    pub scan_in: String,
    pub scan_out: String,
    /// Scan cells in shift order (cell 0 is nearest `scan_out`).
    pub cells: Vec<ScanCell>,
}

/// The DFT-inserted program plus its chain description.
#[derive(Debug, Clone)]
pub struct ScanInsertion {
    pub program: Program,
    pub chains: Vec<ScanChain>,
}

/// Insert mux-D scan chains into the top module of an elaborated program.
/// A single-module program with `top: None` (what `tpt-silicon-synth::elaborate`
/// produces for single-design inputs) is accepted.
pub fn insert_scan(program: &Program) -> Result<ScanInsertion, DftError> {
    let top_name = match &program.top {
        Some(top) => top.clone(),
        None if program.modules.len() == 1 => program.modules[0].name.clone(),
        None => return Err(DftError::NoTopModule),
    };
    let module =
        program.module(&top_name).ok_or_else(|| DftError::TopModuleMissing(top_name.clone()))?;

    // Group register body indexes by (clock, edge), first-appearance order.
    let mut domains: Vec<(NetId, Edge, Vec<usize>)> = Vec::new();
    for (index, node) in module.body.iter().enumerate() {
        if let IrNode::Register(r) = node {
            match domains.iter_mut().find(|(clk, edge, _)| *clk == r.clock && *edge == r.edge) {
                Some((_, _, indexes)) => indexes.push(index),
                None => domains.push((r.clock, r.edge, vec![index])),
            }
        }
    }
    if domains.is_empty() {
        return Err(DftError::NoScanCells);
    }

    // Start the output module as a copy; new nets append to the arena, so
    // all original NetIds stay valid.
    let mut out = Module::new(&module.name);
    out.generics = module.generics.clone();
    out.ports = module.ports.clone();
    out.signals = module.signals.clone();
    out.metadata = module.metadata.clone();

    let scan_enable_net = push_named(&mut out, "scan_enable", SignalKind::Wire);
    out.ports.push(Port {
        name: "scan_enable".into(),
        direction: PortDirection::Input,
        ty: Ty::bit(),
        net: scan_enable_net,
    });

    // Per-domain scan_in nets must exist before the body pass reads them;
    // each also gets its input port.
    let mut scan_in_nets = Vec::with_capacity(domains.len());
    for domain_index in 0..domains.len() {
        let (scan_in_name, _) = domain_port_names(domains.len(), domain_index);
        let scan_in_net = push_named(&mut out, &scan_in_name, SignalKind::Wire);
        out.ports.push(Port {
            name: scan_in_name,
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: scan_in_net,
        });
        scan_in_nets.push(scan_in_net);
    }

    // Single deterministic pass over the original body: registers become
    // scan-flop structures at their original position (so the
    // dependency-ordered evaluation order `tpt-silicon-sim` relies on is kept),
    // everything else is copied verbatim.
    let original_body = module.body.clone();
    let mut previous_cell: Vec<NetId> = scan_in_nets.clone();
    let mut chain_cells: Vec<Vec<ScanCell>> = domains.iter().map(|_| Vec::new()).collect();
    for (body_index, node) in original_body.iter().enumerate() {
        match node {
            IrNode::Register(reg) => {
                let domain_index = domains
                    .iter()
                    .position(|(_, _, indexes)| indexes.contains(&body_index))
                    .expect("register indexed a domain above");
                let (new_prev, cells) =
                    emit_scan_flops(&mut out, reg, previous_cell[domain_index], scan_enable_net);
                previous_cell[domain_index] = new_prev;
                chain_cells[domain_index].extend(cells);
            }
            other => out.body.push(other.clone()),
        }
    }

    // Close the chains: per-domain scan_out ports backed by the last cell.
    let mut chains = Vec::with_capacity(domains.len());
    for (domain_index, (clock_net, edge, _)) in domains.iter().enumerate() {
        let (scan_in_name, scan_out_name) = domain_port_names(domains.len(), domain_index);
        let last_cell_net = chain_cells[domain_index]
            .last()
            .expect("each domain has at least one register")
            .flop_net;
        out.ports.push(Port {
            name: scan_out_name.clone(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: last_cell_net,
        });
        chains.push(ScanChain {
            clock: module.signals[*clock_net as usize].name.clone(),
            edge: *edge,
            scan_enable: "scan_enable".into(),
            scan_in: scan_in_name,
            scan_out: scan_out_name,
            cells: chain_cells[domain_index].clone(),
        });
    }

    let mut new_program = program.clone();
    *new_program.module_mut(&module.name).expect("top module exists") = out;
    Ok(ScanInsertion { program: new_program, chains })
}

fn domain_port_names(domain_count: usize, domain_index: usize) -> (String, String) {
    if domain_count == 1 {
        ("scan_in".to_string(), "scan_out".to_string())
    } else {
        (format!("scan_in_{domain_index}"), format!("scan_out_{domain_index}"))
    }
}

/// Emit the scan structure for one original register (possibly wide),
/// returning the net that becomes the next cell's scan-in, plus the new
/// cells in shift order.
fn emit_scan_flops(
    out: &mut Module,
    reg: &Register,
    scan_in_net: NetId,
    scan_enable_net: NetId,
) -> (NetId, Vec<ScanCell>) {
    let width = out.signals[reg.output as usize].ty.width;
    let base_name = out.signals[reg.output as usize].name.clone();
    let mut cells = Vec::new();
    let mut previous = scan_in_net;

    // Wide registers: fresh per-bit outputs; the original wide net is
    // re-driven by a Buf over the concatenation afterwards. Narrow (1-bit)
    // registers keep their original output net.
    let per_bit_outputs: Vec<NetId> = if width == 1 {
        vec![reg.output]
    } else {
        (0..width).map(|i| push_named(out, &format!("{base_name}__{i}"), SignalKind::Reg)).collect()
    };

    for (i, &q_net) in per_bit_outputs.iter().enumerate() {
        let data_i = slice_netref(&reg.data, i, width);
        let functional = match &reg.enable {
            Some(en) => {
                let hold = push_named(out, &format!("{base_name}__hold{i}"), SignalKind::Wire);
                out.body.push(IrNode::Mux(Mux {
                    output: hold,
                    sel: slice_netref(en, i, width),
                    // sel 0 → hold q, sel 1 → capture data (bitwise enable).
                    inputs: vec![NetRef::Net(q_net), data_i],
                }));
                NetRef::Net(hold)
            }
            None => data_i,
        };
        let scan_d = push_named(out, &format!("{base_name}__sd{i}"), SignalKind::Wire);
        out.body.push(IrNode::Mux(Mux {
            output: scan_d,
            sel: NetRef::Net(scan_enable_net),
            // sel 0 → functional, sel 1 → shift (scan_enable active).
            inputs: vec![functional, NetRef::Net(previous)],
        }));
        out.body.push(IrNode::Register(Register {
            output: q_net,
            data: NetRef::Net(scan_d),
            clock: reg.clock,
            edge: reg.edge,
            enable: None,
            reset: reg.reset.as_ref().map(|r| slice_reset(r, i)),
            init: reg
                .init
                .as_ref()
                .map(|c| ConstValue { value: (c.value >> i) & 1, ty: Ty::bit() }),
        }));
        cells.push(ScanCell { flop_net: q_net, name: format!("{base_name}[{i}]") });
        previous = q_net;
    }

    if width > 1 {
        // Re-drive the original wide net from the per-bit outputs so
        // downstream full-width and sliced references are unchanged.
        // Concat is MSB-first, so the recombination is [q_{w-1}, …, q_0].
        let concat =
            NetRef::Concat(per_bit_outputs.iter().rev().map(|&net| NetRef::Net(net)).collect());
        out.body.push(IrNode::Gate(Gate {
            op: GateOp::Buf,
            output: reg.output,
            inputs: vec![concat],
        }));
        let signal = &mut out.signals[reg.output as usize];
        signal.kind = SignalKind::Wire;
        signal.init = None;
    }

    (previous, cells)
}

fn push_named(module: &mut Module, name: &str, kind: SignalKind) -> NetId {
    let net = module.signals.len() as NetId;
    module.signals.push(Signal { name: name.to_string(), kind, ty: Ty::bit(), init: None });
    net
}

/// Bit `i` of a net-level value: slices structural refs for wide nets;
/// single-bit widths pass through untouched.
fn slice_netref(reference: &NetRef, i: usize, width: u32) -> NetRef {
    if width == 1 {
        return reference.clone();
    }
    NetRef::Slice { base: Box::new(reference.clone()), hi: i as u32, lo: i as u32 }
}

fn slice_reset(reset: &ResetSpec, i: usize) -> ResetSpec {
    ResetSpec {
        signal: reset.signal,
        active_high: reset.active_high,
        synchronous: reset.synchronous,
        value: ConstValue { value: (reset.value.value >> i) & 1, ty: Ty::bit() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::Program;

    /// An elaborated 2-flop design: two 1-bit registers on one clock.
    fn two_flop_program() -> Program {
        let mut m = Module::new("Two");
        let mut net = |name: &str, kind: SignalKind| {
            let id = m.signals.len() as NetId;
            m.signals.push(Signal { name: name.into(), kind, ty: Ty::bit(), init: None });
            id
        };
        let clk = net("clk", SignalKind::Wire);
        m.ports.push(Port {
            name: "clk".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: clk,
        });
        let d1 = net("d1", SignalKind::Wire);
        m.ports.push(Port {
            name: "d1".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: d1,
        });
        let q1 = net("q1", SignalKind::Reg);
        m.ports.push(Port {
            name: "q1".into(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: q1,
        });
        let d2 = net("d2", SignalKind::Wire);
        let q2 = net("q2", SignalKind::Reg);
        m.ports.push(Port {
            name: "q2".into(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: q2,
        });
        m.body.push(IrNode::Register(Register {
            output: q1,
            data: NetRef::Net(d1),
            clock: clk,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::And,
            output: d2,
            inputs: vec![NetRef::Net(q1), NetRef::Net(d1)],
        }));
        m.body.push(IrNode::Register(Register {
            output: q2,
            data: NetRef::Net(d2),
            clock: clk,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        Program { modules: vec![m], top: Some("Two".into()) }
    }

    #[test]
    fn chains_both_flops_in_order_and_adds_scan_ports() {
        let insertion = insert_scan(&two_flop_program()).expect("insert");
        assert_eq!(insertion.chains.len(), 1);
        let chain = &insertion.chains[0];
        assert_eq!(chain.clock, "clk");
        assert_eq!(chain.cells.len(), 2);
        assert_eq!(chain.cells[0].name, "q1[0]");
        assert_eq!(chain.cells[1].name, "q2[0]");

        let m = insertion.program.module("Two").unwrap();
        let names: Vec<&str> = m.ports.iter().map(|p| p.name.as_str()).collect();
        assert!(
            names.contains(&"scan_enable")
                && names.contains(&"scan_in")
                && names.contains(&"scan_out"),
            "ports: {names:?}"
        );
        // scan_out is backed by the last cell's net.
        let scan_out = m.ports.iter().find(|p| p.name == "scan_out").unwrap();
        assert_eq!(scan_out.net, chain.cells[1].flop_net);
    }

    #[test]
    fn no_registers_is_an_error() {
        let mut m = Module::new("Comb");
        let a = {
            m.signals.push(Signal {
                name: "a".into(),
                kind: SignalKind::Wire,
                ty: Ty::bit(),
                init: None,
            });
            0
        };
        m.ports.push(Port {
            name: "a".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: a,
        });
        let program = Program { modules: vec![m], top: Some("Comb".into()) };
        assert!(matches!(insert_scan(&program), Err(DftError::NoScanCells)));
    }
}
