//! Technology mapping onto the SkyWater 130nm open PDK's `sky130_fd_sc_hd`
//! standard cell library.
//!
//! Sky130 cells are single-bit; our `Gate`/`Register` primitives are
//! word-level (they operate across a net's full width), so mapping expands
//! each into one library cell instance per bit, wiring pin connections to
//! bit-slices of the original nets. This reuses [`tpt_silicon_ir::IrNode::Instance`]
//! rather than adding new IR node types — a mapped design is just a netlist
//! of cell instances, which is exactly what `Instance` already models.
//!
//! Scope: 2-input `And`/`Or`/`Xor`/`Nand`/`Nor`/`Xnor`, 1-input `Not`/`Buf`,
//! 2-input `Mux`, and plain `Register`s (no `enable`/`reset`) are mapped.
//! Word-level `Arith`/`Compare`/wider `Mux`/`Memory` nodes, and registers
//! with `enable`/`reset`, are left as-is — real flows generate those from
//! dedicated adder/comparator/register-file generators rather than
//! hand-picking individual std cells, which is out of scope here.

use tpt_silicon_ir::{GateOp, Instance, IrNode, Module, NetRef};

const AND2: &str = "sky130_fd_sc_hd__and2_1";
const OR2: &str = "sky130_fd_sc_hd__or2_1";
const XOR2: &str = "sky130_fd_sc_hd__xor2_1";
const NAND2: &str = "sky130_fd_sc_hd__nand2_1";
const NOR2: &str = "sky130_fd_sc_hd__nor2_1";
const XNOR2: &str = "sky130_fd_sc_hd__xnor2_1";
const INV: &str = "sky130_fd_sc_hd__inv_1";
const BUF: &str = "sky130_fd_sc_hd__buf_1";
const MUX2: &str = "sky130_fd_sc_hd__mux2_1";
const DFF: &str = "sky130_fd_sc_hd__dfxtp_1";

pub fn tech_map(module: &mut Module) {
    let mut new_body = Vec::with_capacity(module.body.len());
    let mut counter = 0u32;
    let mut fresh_name = |kind: &str| {
        let n = format!("__cell_{kind}_{counter}");
        counter += 1;
        n
    };

    for node in module.body.drain(..) {
        match node {
            IrNode::Gate(g) if is_mappable_gate(g.op) => {
                let width = module.signals[g.output as usize].ty.width;
                for bit in 0..width {
                    let out_bit = bit_slice(&NetRef::Net(g.output), bit);
                    let ins: Vec<NetRef> = g.inputs.iter().map(|i| bit_slice(i, bit)).collect();
                    new_body.push(gate_instance(g.op, &mut fresh_name, ins, out_bit));
                }
            }
            IrNode::Mux(mx) if mx.inputs.len() == 2 => {
                let width = module.signals[mx.output as usize].ty.width;
                for bit in 0..width {
                    let out_bit = bit_slice(&NetRef::Net(mx.output), bit);
                    let a0 = bit_slice(&mx.inputs[0], bit);
                    let a1 = bit_slice(&mx.inputs[1], bit);
                    new_body.push(IrNode::Instance(Instance {
                        name: fresh_name("mux2"),
                        module: MUX2.to_string(),
                        connections: vec![
                            ("A0".into(), a0),
                            ("A1".into(), a1),
                            ("S".into(), mx.sel.clone()),
                            ("X".into(), out_bit),
                        ],
                    }));
                }
            }
            IrNode::Register(ref r) if r.enable.is_none() && r.reset.is_none() => {
                let width = module.signals[r.output as usize].ty.width;
                for bit in 0..width {
                    let out_bit = bit_slice(&NetRef::Net(r.output), bit);
                    let d_bit = bit_slice(&r.data, bit);
                    new_body.push(IrNode::Instance(Instance {
                        name: fresh_name("dff"),
                        module: DFF.to_string(),
                        connections: vec![
                            ("D".into(), d_bit),
                            ("CLK".into(), NetRef::Net(r.clock)),
                            ("Q".into(), out_bit),
                        ],
                    }));
                }
            }
            other => new_body.push(other),
        }
    }

    let cell_count = new_body
        .iter()
        .filter(|n| matches!(n, IrNode::Instance(i) if i.module.starts_with("sky130_fd_sc_hd__")))
        .count() as u32;
    module.body = new_body;
    module.metadata.area =
        Some(tpt_silicon_ir::AreaInfo { cell_count: Some(cell_count), area_um2: None });
}

fn is_mappable_gate(op: GateOp) -> bool {
    matches!(
        op,
        GateOp::And
            | GateOp::Or
            | GateOp::Xor
            | GateOp::Nand
            | GateOp::Nor
            | GateOp::Xnor
            | GateOp::Not
            | GateOp::Buf
    )
}

fn gate_instance(
    op: GateOp,
    fresh_name: &mut impl FnMut(&str) -> String,
    inputs: Vec<NetRef>,
    output: NetRef,
) -> IrNode {
    let (cell, pins): (&str, Vec<&str>) = match op {
        GateOp::And => (AND2, vec!["A", "B", "X"]),
        GateOp::Or => (OR2, vec!["A", "B", "X"]),
        GateOp::Xor => (XOR2, vec!["A", "B", "X"]),
        GateOp::Nand => (NAND2, vec!["A", "B", "Y"]),
        GateOp::Nor => (NOR2, vec!["A", "B", "Y"]),
        GateOp::Xnor => (XNOR2, vec!["A", "B", "X"]),
        GateOp::Not => (INV, vec!["A", "Y"]),
        GateOp::Buf => (BUF, vec!["A", "X"]),
    };
    let mut connections: Vec<(String, NetRef)> =
        inputs.into_iter().zip(pins.iter()).map(|(net, pin)| (pin.to_string(), net)).collect();
    connections.push((pins.last().unwrap().to_string(), output));
    IrNode::Instance(Instance { name: fresh_name(cell), module: cell.to_string(), connections })
}

fn bit_slice(nr: &NetRef, bit: u32) -> NetRef {
    NetRef::Slice { base: Box::new(nr.clone()), hi: bit, lo: bit }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Gate, IrNode, Signal, SignalKind, Ty};

    #[test]
    fn maps_2bit_and_gate_to_two_and2_cells() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(2),
            init: None,
        });
        m.signals.push(Signal {
            name: "b".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(2),
            init: None,
        });
        m.signals.push(Signal {
            name: "o".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(2),
            init: None,
        });
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::And,
            output: 2,
            inputs: vec![NetRef::Net(0), NetRef::Net(1)],
        }));
        tech_map(&mut m);
        let cells: Vec<_> = m
            .body
            .iter()
            .filter_map(|n| match n {
                IrNode::Instance(i) if i.module == AND2 => Some(i),
                _ => None,
            })
            .collect();
        assert_eq!(cells.len(), 2);
        assert_eq!(m.metadata.area.as_ref().unwrap().cell_count, Some(2));
    }

    #[test]
    fn maps_plain_register_to_dff_per_bit() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "clk".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "d".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(4),
            init: None,
        });
        m.signals.push(Signal {
            name: "q".into(),
            kind: SignalKind::Reg,
            ty: Ty::uint(4),
            init: None,
        });
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: 2,
            data: NetRef::Net(1),
            clock: 0,
            edge: tpt_silicon_ir::Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        tech_map(&mut m);
        let dffs =
            m.body.iter().filter(|n| matches!(n, IrNode::Instance(i) if i.module == DFF)).count();
        assert_eq!(dffs, 4);
    }

    #[test]
    fn leaves_registers_with_enable_unmapped() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "clk".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "d".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "en".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "q".into(),
            kind: SignalKind::Reg,
            ty: Ty::bit(),
            init: None,
        });
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: 3,
            data: NetRef::Net(1),
            clock: 0,
            edge: tpt_silicon_ir::Edge::Rising,
            enable: Some(NetRef::Net(2)),
            reset: None,
            init: None,
        }));
        tech_map(&mut m);
        assert!(matches!(m.body[0], IrNode::Register(_)));
    }
}
