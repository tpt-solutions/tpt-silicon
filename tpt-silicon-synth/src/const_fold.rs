//! Technology-independent constant folding and propagation.
//!
//! Evaluates any `Gate`/`Arith`/`Compare`/`Mux` node whose inputs are all
//! `NetRef::Const` (or, for `Mux`, whose `sel` is const) and rewrites it to
//! a `Buf` of the computed constant. A second sweep then propagates nets
//! that are *entirely* driven by such a `Buf(Const)` into their use sites
//! and deletes the now-dead producer node.

use std::collections::HashMap;
use tpt_silicon_ir::{ArithOp, CompareOp, ConstValue, GateOp, IrNode, Module, NetId, NetRef, Ty};

pub fn const_fold(module: &mut Module) {
    loop {
        let folded = fold_pass(module);
        let propagated = propagate_and_dce(module);
        if !folded && !propagated {
            break;
        }
    }
}

fn const_of(nr: &NetRef) -> Option<ConstValue> {
    match nr {
        NetRef::Const(c) => Some(*c),
        _ => None,
    }
}

fn mask(width: u32) -> i128 {
    if width >= 128 {
        -1
    } else {
        (1i128 << width) - 1
    }
}

fn eval_gate(op: GateOp, inputs: &[ConstValue], out_ty: Ty) -> Option<ConstValue> {
    let m = mask(out_ty.width);
    let v = match (op, inputs) {
        (GateOp::And, [a, b]) => (a.value & b.value) & m,
        (GateOp::Or, [a, b]) => (a.value | b.value) & m,
        (GateOp::Xor, [a, b]) => (a.value ^ b.value) & m,
        (GateOp::Nand, [a, b]) => !(a.value & b.value) & m,
        (GateOp::Nor, [a, b]) => !(a.value | b.value) & m,
        (GateOp::Xnor, [a, b]) => !(a.value ^ b.value) & m,
        (GateOp::Not, [a]) => !a.value & m,
        (GateOp::Buf, [a]) => a.value & m,
        _ => return None,
    };
    Some(ConstValue { value: v, ty: out_ty })
}

fn eval_arith(op: ArithOp, lhs: ConstValue, rhs: ConstValue, out_ty: Ty) -> Option<ConstValue> {
    let m = mask(out_ty.width);
    let v = match op {
        ArithOp::Add => lhs.value.wrapping_add(rhs.value),
        ArithOp::Sub => lhs.value.wrapping_sub(rhs.value),
        ArithOp::Mul => lhs.value.wrapping_mul(rhs.value),
        ArithOp::Div => {
            if rhs.value == 0 {
                return None;
            }
            lhs.value.wrapping_div(rhs.value)
        }
        ArithOp::Rem => {
            if rhs.value == 0 {
                return None;
            }
            lhs.value.wrapping_rem(rhs.value)
        }
        ArithOp::Shl => lhs.value.wrapping_shl(rhs.value as u32),
        ArithOp::Shr => lhs.value.wrapping_shr(rhs.value as u32),
    };
    Some(ConstValue { value: v & m, ty: out_ty })
}

fn eval_compare(op: CompareOp, lhs: ConstValue, rhs: ConstValue) -> ConstValue {
    let v = match op {
        CompareOp::Eq => lhs.value == rhs.value,
        CompareOp::Ne => lhs.value != rhs.value,
        CompareOp::Lt => lhs.value < rhs.value,
        CompareOp::Gt => lhs.value > rhs.value,
        CompareOp::Le => lhs.value <= rhs.value,
        CompareOp::Ge => lhs.value >= rhs.value,
    };
    ConstValue { value: v as i128, ty: Ty::bit() }
}

/// Runs one sweep, folding any fully-constant node into `Buf(Const)`.
/// Returns whether anything changed.
fn fold_pass(module: &mut Module) -> bool {
    let mut changed = false;
    let signals = module.signals.clone();
    let out_ty = |net: NetId| signals[net as usize].ty;
    for node in &mut module.body {
        let folded = match node {
            IrNode::Gate(g) => {
                let consts: Option<Vec<ConstValue>> = g.inputs.iter().map(const_of).collect();
                consts.and_then(|cs| eval_gate(g.op, &cs, out_ty(g.output))).map(|c| (g.output, c))
            }
            IrNode::Arith(a) => match (const_of(&a.lhs), const_of(&a.rhs)) {
                (Some(l), Some(r)) => {
                    eval_arith(a.op, l, r, out_ty(a.output)).map(|c| (a.output, c))
                }
                _ => None,
            },
            IrNode::Compare(c) => match (const_of(&c.lhs), const_of(&c.rhs)) {
                (Some(l), Some(r)) => Some((c.output, eval_compare(c.op, l, r))),
                _ => None,
            },
            IrNode::Mux(mx) => {
                if let Some(sel) = const_of(&mx.sel) {
                    let idx = (sel.value as usize).min(mx.inputs.len() - 1);
                    const_of(&mx.inputs[idx]).map(|c| (mx.output, c))
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some((output, value)) = folded {
            let already_folded = matches!(
                node,
                IrNode::Gate(g) if g.op == GateOp::Buf && g.inputs == [NetRef::Const(value)]
            );
            if !already_folded {
                *node = IrNode::Gate(tpt_silicon_ir::Gate {
                    op: GateOp::Buf,
                    output,
                    inputs: vec![NetRef::Const(value)],
                });
                changed = true;
            }
        }
    }
    changed
}

/// Nets driven solely by exactly one `Buf(Const)` node in `body`, and not a
/// module output port (whose net identity must survive for external
/// visibility) or register/memory output (mutable state, not a pure alias).
fn constant_nets(module: &Module) -> HashMap<NetId, ConstValue> {
    let mut driver_count: HashMap<NetId, u32> = HashMap::new();
    let mut const_driver: HashMap<NetId, ConstValue> = HashMap::new();
    for node in &module.body {
        let output = match node {
            IrNode::Gate(g) => Some(g.output),
            IrNode::Arith(a) => Some(a.output),
            IrNode::Compare(c) => Some(c.output),
            IrNode::Mux(mx) => Some(mx.output),
            IrNode::Register(r) => Some(r.output),
            _ => None,
        };
        if let Some(o) = output {
            *driver_count.entry(o).or_insert(0) += 1;
        }
        if let IrNode::Gate(g) = node {
            if g.op == GateOp::Buf {
                if let NetRef::Const(c) = &g.inputs[0] {
                    const_driver.insert(g.output, *c);
                }
            }
        }
    }
    let output_ports: std::collections::HashSet<NetId> = module
        .ports
        .iter()
        .filter(|p| p.direction != tpt_silicon_ir::PortDirection::Input)
        .map(|p| p.net)
        .collect();

    const_driver
        .into_iter()
        .filter(|(net, _)| driver_count.get(net) == Some(&1) && !output_ports.contains(net))
        .collect()
}

fn substitute(nr: &mut NetRef, consts: &HashMap<NetId, ConstValue>) -> bool {
    match nr {
        NetRef::Net(id) => {
            if let Some(c) = consts.get(id) {
                *nr = NetRef::Const(*c);
                true
            } else {
                false
            }
        }
        NetRef::Const(_) => false,
        NetRef::Slice { base, .. } => substitute(base, consts),
        NetRef::Concat(items) => {
            let mut changed = false;
            for i in items {
                changed |= substitute(i, consts);
            }
            changed
        }
    }
}

/// Substitutes propagatable constant nets into their use sites, then
/// removes producer nodes whose output is no longer referenced anywhere
/// (and isn't a port). Returns whether anything changed.
fn propagate_and_dce(module: &mut Module) -> bool {
    let consts = constant_nets(module);
    if consts.is_empty() {
        return false;
    }
    let mut changed = false;
    for node in &mut module.body {
        changed |= substitute_node_inputs(node, &consts);
    }

    // Drop the now-orphaned Buf(Const) producers (their output is no longer
    // referenced by anything after substitution, and it's not a port).
    let used: std::collections::HashSet<NetId> =
        module.body.iter().flat_map(collect_used_nets).collect();
    let output_ports: std::collections::HashSet<NetId> = module
        .ports
        .iter()
        .filter(|p| p.direction != tpt_silicon_ir::PortDirection::Input)
        .map(|p| p.net)
        .collect();
    let before = module.body.len();
    module.body.retain(|node| match node {
        IrNode::Gate(g) if g.op == GateOp::Buf && consts.contains_key(&g.output) => {
            used.contains(&g.output) || output_ports.contains(&g.output)
        }
        _ => true,
    });
    changed |= module.body.len() != before;
    changed
}

fn substitute_node_inputs(node: &mut IrNode, consts: &HashMap<NetId, ConstValue>) -> bool {
    match node {
        IrNode::Gate(g) => {
            let mut changed = false;
            for i in &mut g.inputs {
                changed |= substitute(i, consts);
            }
            changed
        }
        IrNode::Arith(a) => substitute(&mut a.lhs, consts) | substitute(&mut a.rhs, consts),
        IrNode::Compare(c) => substitute(&mut c.lhs, consts) | substitute(&mut c.rhs, consts),
        IrNode::Mux(mx) => {
            let mut ch = substitute(&mut mx.sel, consts);
            for i in &mut mx.inputs {
                ch |= substitute(i, consts);
            }
            ch
        }
        IrNode::Register(r) => substitute(&mut r.data, consts),
        IrNode::Instance(inst) => {
            inst.connections.iter_mut().fold(false, |acc, (_, nr)| substitute(nr, consts) || acc)
        }
        IrNode::Memory(mem) => {
            let mut ch = false;
            for w in &mut mem.write_ports {
                ch |= substitute(&mut w.addr, consts);
                ch |= substitute(&mut w.data, consts);
                if let Some(e) = &mut w.enable {
                    ch |= substitute(e, consts);
                }
            }
            for r in &mut mem.read_ports {
                ch |= substitute(&mut r.addr, consts);
            }
            ch
        }
        IrNode::Assign(a) => {
            // Behavioral nodes reference `Expr`, not `NetRef`; const-fold
            // only operates post-elaboration, so these are left untouched.
            let _ = a;
            false
        }
        IrNode::Always(_) => false,
    }
}

fn collect_used_nets(node: &IrNode) -> Vec<NetId> {
    fn from_netref(nr: &NetRef, out: &mut Vec<NetId>) {
        match nr {
            NetRef::Net(id) => out.push(*id),
            NetRef::Const(_) => {}
            NetRef::Slice { base, .. } => from_netref(base, out),
            NetRef::Concat(items) => items.iter().for_each(|i| from_netref(i, out)),
        }
    }
    let mut out = Vec::new();
    match node {
        IrNode::Gate(g) => g.inputs.iter().for_each(|i| from_netref(i, &mut out)),
        IrNode::Arith(a) => {
            from_netref(&a.lhs, &mut out);
            from_netref(&a.rhs, &mut out);
        }
        IrNode::Compare(c) => {
            from_netref(&c.lhs, &mut out);
            from_netref(&c.rhs, &mut out);
        }
        IrNode::Mux(mx) => {
            from_netref(&mx.sel, &mut out);
            mx.inputs.iter().for_each(|i| from_netref(i, &mut out));
        }
        IrNode::Register(r) => {
            from_netref(&r.data, &mut out);
            out.push(r.clock);
            if let Some(e) = &r.enable {
                from_netref(e, &mut out);
            }
        }
        IrNode::Instance(inst) => {
            inst.connections.iter().for_each(|(_, nr)| from_netref(nr, &mut out))
        }
        IrNode::Memory(mem) => {
            for w in &mem.write_ports {
                from_netref(&w.addr, &mut out);
                from_netref(&w.data, &mut out);
                out.push(w.clock);
                if let Some(e) = &w.enable {
                    from_netref(e, &mut out);
                }
            }
            for r in &mem.read_ports {
                from_netref(&r.addr, &mut out);
            }
        }
        IrNode::Assign(_) | IrNode::Always(_) => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Gate, Module, Signal, SignalKind};

    #[test]
    fn folds_constant_and_gate_to_buf() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "o".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(tpt_silicon_ir::Port {
            name: "o".into(),
            direction: tpt_silicon_ir::PortDirection::Output,
            ty: Ty::bit(),
            net: 0,
        });
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::And,
            output: 0,
            inputs: vec![
                NetRef::Const(ConstValue { value: 1, ty: Ty::bit() }),
                NetRef::Const(ConstValue { value: 1, ty: Ty::bit() }),
            ],
        }));
        const_fold(&mut m);
        assert_eq!(m.body.len(), 1);
        match &m.body[0] {
            IrNode::Gate(g) => {
                assert_eq!(g.op, GateOp::Buf);
                assert_eq!(g.inputs, vec![NetRef::Const(ConstValue { value: 1, ty: Ty::bit() })]);
            }
            other => panic!("expected Gate, got {other:?}"),
        }
    }

    #[test]
    fn propagates_constant_through_downstream_gate_and_removes_dead_producer() {
        let mut m = Module::new("M");
        // net0 = const1 AND const1 -> folds to Buf(1)
        // net1 = net0 OR const0 -> after propagation, becomes Buf-eligible too
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "b".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(tpt_silicon_ir::Port {
            name: "b".into(),
            direction: tpt_silicon_ir::PortDirection::Output,
            ty: Ty::bit(),
            net: 1,
        });
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::And,
            output: 0,
            inputs: vec![
                NetRef::Const(ConstValue { value: 1, ty: Ty::bit() }),
                NetRef::Const(ConstValue { value: 1, ty: Ty::bit() }),
            ],
        }));
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::Or,
            output: 1,
            inputs: vec![NetRef::Net(0), NetRef::Const(ConstValue { value: 0, ty: Ty::bit() })],
        }));
        const_fold(&mut m);
        // net0's producer should be gone (fully propagated into net1's gate, unused elsewhere).
        let net0_producers =
            m.body.iter().filter(|n| matches!(n, IrNode::Gate(g) if g.output == 0)).count();
        assert_eq!(net0_producers, 0);
        match &m.body[0] {
            IrNode::Gate(g) => assert_eq!(g.output, 1),
            other => panic!("unexpected node: {other:?}"),
        }
    }
}
