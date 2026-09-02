//! Technology-independent boolean simplification: local algebraic
//! identities on `Gate` nodes (double-negation elimination, `x op x`,
//! identity/annihilator constants). Runs after [`crate::const_fold`], which
//! already turns any fully-constant gate into a `Buf`; this pass instead
//! looks at each gate's *producer* nets to find structural redundancy.

use std::collections::HashMap;
use tpt_silicon_ir::{ConstValue, Gate, GateOp, IrNode, Module, NetId, NetRef};

pub fn bool_simplify(module: &mut Module) {
    loop {
        let producer = build_producer_map(module);
        let mut rewrites: HashMap<usize, Gate> = HashMap::new();
        for (i, node) in module.body.iter().enumerate() {
            if let IrNode::Gate(g) = node {
                if let Some(simplified) = simplify_gate(g, &producer, module) {
                    rewrites.insert(i, simplified);
                }
            }
        }
        if rewrites.is_empty() {
            break;
        }
        for (i, g) in rewrites {
            module.body[i] = IrNode::Gate(g);
        }
    }
}

fn build_producer_map(module: &Module) -> HashMap<NetId, Gate> {
    let mut map = HashMap::new();
    for node in &module.body {
        if let IrNode::Gate(g) = node {
            map.insert(g.output, g.clone());
        }
    }
    map
}

fn is_zero(c: &ConstValue) -> bool {
    c.value & mask(c.ty.width) == 0
}

fn is_all_ones(c: &ConstValue) -> bool {
    c.value & mask(c.ty.width) == mask(c.ty.width)
}

fn mask(width: u32) -> i128 {
    if width >= 128 {
        -1
    } else {
        (1i128 << width) - 1
    }
}

fn simplify_gate(g: &Gate, producer: &HashMap<NetId, Gate>, module: &Module) -> Option<Gate> {
    match (g.op, g.inputs.as_slice()) {
        (GateOp::Not, [NetRef::Net(id)]) => {
            let inner = producer.get(id)?;
            if inner.op == GateOp::Not && inner.inputs.len() == 1 {
                Some(Gate {
                    op: GateOp::Buf,
                    output: g.output,
                    inputs: vec![inner.inputs[0].clone()],
                })
            } else {
                None
            }
        }
        (GateOp::And | GateOp::Or | GateOp::Xor, [a, b]) if a == b => Some(match g.op {
            GateOp::Xor => Gate {
                op: GateOp::Buf,
                output: g.output,
                inputs: vec![NetRef::Const(ConstValue {
                    value: 0,
                    ty: module.signals[g.output as usize].ty,
                })],
            },
            _ => Gate { op: GateOp::Buf, output: g.output, inputs: vec![a.clone()] },
        }),
        (GateOp::And | GateOp::Or | GateOp::Xor, [a, b]) => {
            if let NetRef::Const(c) = b {
                simplify_with_const(g.op, a, c, g.output)
            } else if let NetRef::Const(c) = a {
                simplify_with_const(g.op, b, c, g.output)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn simplify_with_const(op: GateOp, other: &NetRef, c: &ConstValue, output: NetId) -> Option<Gate> {
    match op {
        GateOp::And => {
            if is_zero(c) {
                Some(Gate { op: GateOp::Buf, output, inputs: vec![NetRef::Const(*c)] })
            } else if is_all_ones(c) {
                Some(Gate { op: GateOp::Buf, output, inputs: vec![other.clone()] })
            } else {
                None
            }
        }
        GateOp::Or => {
            if is_zero(c) {
                Some(Gate { op: GateOp::Buf, output, inputs: vec![other.clone()] })
            } else if is_all_ones(c) {
                Some(Gate { op: GateOp::Buf, output, inputs: vec![NetRef::Const(*c)] })
            } else {
                None
            }
        }
        GateOp::Xor => {
            if is_zero(c) {
                Some(Gate { op: GateOp::Buf, output, inputs: vec![other.clone()] })
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Signal, SignalKind, Ty};

    #[test]
    fn eliminates_double_negation() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "n1".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "n2".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::Not,
            output: 1,
            inputs: vec![NetRef::Net(0)],
        }));
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::Not,
            output: 2,
            inputs: vec![NetRef::Net(1)],
        }));
        bool_simplify(&mut m);
        match &m.body[1] {
            IrNode::Gate(g) => {
                assert_eq!(g.op, GateOp::Buf);
                assert_eq!(g.inputs, vec![NetRef::Net(0)]);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn simplifies_and_with_all_ones_constant() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(8),
            init: None,
        });
        m.signals.push(Signal {
            name: "o".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(8),
            init: None,
        });
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::And,
            output: 1,
            inputs: vec![
                NetRef::Net(0),
                NetRef::Const(ConstValue { value: 0xff, ty: Ty::uint(8) }),
            ],
        }));
        bool_simplify(&mut m);
        match &m.body[0] {
            IrNode::Gate(g) => {
                assert_eq!(g.op, GateOp::Buf);
                assert_eq!(g.inputs, vec![NetRef::Net(0)]);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn simplifies_xor_of_identical_operands_to_zero() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "o".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.body.push(IrNode::Gate(Gate {
            op: GateOp::Xor,
            output: 1,
            inputs: vec![NetRef::Net(0), NetRef::Net(0)],
        }));
        bool_simplify(&mut m);
        match &m.body[0] {
            IrNode::Gate(g) => {
                assert_eq!(g.op, GateOp::Buf);
                assert_eq!(g.inputs, vec![NetRef::Const(ConstValue { value: 0, ty: Ty::bit() })]);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
