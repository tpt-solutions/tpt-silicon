//! Sequential optimization. Currently implements equivalent-register
//! merging: two `Register` nodes with identical (data, clock, edge, enable,
//! reset, init) compute the same next state on every cycle, so all but one
//! can be deleted and its uses rewritten to the survivor.
//!
//! Full retiming (moving register boundaries across combinational logic to
//! balance pipeline stages) is future work — tracked as a TODO rather than
//! attempted here, since it needs a timing model this phase doesn't build.

use std::collections::HashMap;
use tpt_silicon_ir::{IrNode, Module, NetId, NetRef, Register};

pub fn dedupe_registers(module: &mut Module) {
    let output_ports: std::collections::HashSet<NetId> =
        module.ports.iter().map(|p| p.net).collect();

    let mut canonical: HashMap<RegKey, NetId> = HashMap::new();
    let mut replace: HashMap<NetId, NetId> = HashMap::new();
    let mut to_remove: Vec<usize> = Vec::new();

    for (i, node) in module.body.iter().enumerate() {
        if let IrNode::Register(r) = node {
            // Never merge away a register whose net is externally visible
            // as a port; keep it as the canonical entry for its key instead.
            let key = RegKey::from(r);
            match canonical.get(&key) {
                Some(&existing) if !output_ports.contains(&r.output) => {
                    replace.insert(r.output, existing);
                    to_remove.push(i);
                }
                _ => {
                    canonical.insert(key, r.output);
                }
            }
        }
    }

    if replace.is_empty() {
        return;
    }

    for i in to_remove.into_iter().rev() {
        module.body.remove(i);
    }
    for node in &mut module.body {
        rewrite_node(node, &replace);
    }
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct RegKey {
    data: NetRef,
    clock: NetId,
    edge: tpt_silicon_ir::Edge,
    enable: Option<NetRef>,
    reset: Option<(NetId, bool, bool, i128)>,
    init: Option<i128>,
}

impl From<&Register> for RegKey {
    fn from(r: &Register) -> Self {
        RegKey {
            data: r.data.clone(),
            clock: r.clock,
            edge: r.edge,
            enable: r.enable.clone(),
            reset: r
                .reset
                .as_ref()
                .map(|rs| (rs.signal, rs.active_high, rs.synchronous, rs.value.value)),
            init: r.init.map(|c| c.value),
        }
    }
}

fn rewrite_netref(nr: &mut NetRef, replace: &HashMap<NetId, NetId>) {
    match nr {
        NetRef::Net(id) => {
            if let Some(&new_id) = replace.get(id) {
                *id = new_id;
            }
        }
        NetRef::Const(_) => {}
        NetRef::Slice { base, .. } => rewrite_netref(base, replace),
        NetRef::Concat(items) => items.iter_mut().for_each(|i| rewrite_netref(i, replace)),
    }
}

fn rewrite_node(node: &mut IrNode, replace: &HashMap<NetId, NetId>) {
    match node {
        IrNode::Gate(g) => g.inputs.iter_mut().for_each(|i| rewrite_netref(i, replace)),
        IrNode::Arith(a) => {
            rewrite_netref(&mut a.lhs, replace);
            rewrite_netref(&mut a.rhs, replace);
        }
        IrNode::Compare(c) => {
            rewrite_netref(&mut c.lhs, replace);
            rewrite_netref(&mut c.rhs, replace);
        }
        IrNode::Mux(mx) => {
            rewrite_netref(&mut mx.sel, replace);
            mx.inputs.iter_mut().for_each(|i| rewrite_netref(i, replace));
        }
        IrNode::Register(r) => rewrite_netref(&mut r.data, replace),
        IrNode::Instance(inst) => {
            inst.connections.iter_mut().for_each(|(_, nr)| rewrite_netref(nr, replace))
        }
        IrNode::Memory(mem) => {
            for w in &mut mem.write_ports {
                rewrite_netref(&mut w.addr, replace);
                rewrite_netref(&mut w.data, replace);
            }
            for r in &mut mem.read_ports {
                rewrite_netref(&mut r.addr, replace);
            }
        }
        IrNode::Assign(_) | IrNode::Always(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Edge, Gate, GateOp, Port, PortDirection, Signal, SignalKind, Ty};

    #[test]
    fn merges_identical_registers_and_rewrites_uses() {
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
            name: "q1".into(),
            kind: SignalKind::Reg,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "q2".into(),
            kind: SignalKind::Reg,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "o".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(Port {
            name: "o".into(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: 4,
        });

        m.body.push(IrNode::Register(Register {
            output: 2,
            data: NetRef::Net(1),
            clock: 0,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        m.body.push(IrNode::Register(Register {
            output: 3,
            data: NetRef::Net(1),
            clock: 0,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        // o = q1 XOR q2 (both should end up referencing the surviving register).
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::Xor,
            output: 4,
            inputs: vec![NetRef::Net(2), NetRef::Net(3)],
        }));

        dedupe_registers(&mut m);

        let reg_count = m.body.iter().filter(|n| matches!(n, IrNode::Register(_))).count();
        assert_eq!(reg_count, 1);
        match m.body.last().unwrap() {
            IrNode::Gate(g) => assert_eq!(g.inputs, vec![NetRef::Net(2), NetRef::Net(2)]),
            other => panic!("unexpected: {other:?}"),
        }
    }
}
