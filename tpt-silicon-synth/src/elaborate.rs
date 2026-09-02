//! Elaboration: lowers behavioral RTL nodes (`Assign`/`Always` over [`Expr`]
//! trees) into a flat, net-only structural netlist (`Gate`/`Arith`/
//! `Compare`/`Mux`/`Register`), the first stage of `tpt-silicon-synth`.
//!
//! Continuous assigns flatten directly. Clocked (`Always`) processes are
//! elaborated per assigned register: the process body is walked to build a
//! single "next state" mux-tree expression per register, using standard
//! procedural-override semantics (later assignments win, unassigned control
//! paths fall back to holding the register's current value), then that
//! expression is flattened like any other.

use tpt_silicon_ir::{
    Always, Arith, ArithOp, BinOp, Compare, CompareOp, ConstValue, Expr, Gate, GateOp, IrNode,
    Module, Mux, NetId, NetRef, Program, Register, Signal, SignalKind, Stmt, Ty, UnOp,
};

pub fn elaborate(program: &Program) -> Program {
    Program {
        modules: program.modules.iter().map(elaborate_module).collect(),
        top: program.top.clone(),
    }
}

struct Builder<'a> {
    signals: &'a mut Vec<Signal>,
    body: &'a mut Vec<IrNode>,
    counter: u32,
}

impl Builder<'_> {
    fn fresh_net(&mut self, ty: Ty) -> NetId {
        let id = self.signals.len() as NetId;
        let name = format!("__t{}", self.counter);
        self.counter += 1;
        self.signals.push(Signal { name, kind: SignalKind::Wire, ty, init: None });
        id
    }
}

fn elaborate_module(m: &Module) -> Module {
    let mut out = m.clone();
    out.body = Vec::new();
    let orig_body = &m.body;
    let mut builder = Builder { signals: &mut out.signals, body: &mut out.body, counter: 0 };

    for node in orig_body {
        match node {
            IrNode::Instance(inst) => builder.body.push(IrNode::Instance(inst.clone())),
            IrNode::Assign(a) => {
                let value = flatten_expr(&a.value, &mut builder, m);
                builder.body.push(IrNode::Gate(Gate {
                    op: GateOp::Buf,
                    output: a.target,
                    inputs: vec![value],
                }));
            }
            IrNode::Always(a) => elaborate_always(a, &mut builder, m),
            // Already-structural nodes are left as-is, so re-running
            // elaboration on a previously-synthesized module is a no-op.
            structural => builder.body.push(structural.clone()),
        }
    }
    out
}

fn elaborate_always(a: &Always, b: &mut Builder, m: &Module) {
    let mut targets = Vec::new();
    collect_assign_targets(&a.body, &mut targets);
    for target in targets {
        let fallback = Expr::Ref(target);
        let next = build_next_state(&a.body, target, fallback);
        let data = flatten_expr(&next, b, m);
        b.body.push(IrNode::Register(Register {
            output: target,
            data,
            clock: a.clock,
            edge: a.edge,
            enable: None,
            reset: None,
            init: m.signals[target as usize].init,
        }));
    }
}

fn collect_assign_targets(stmts: &[Stmt], out: &mut Vec<NetId>) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign { target, .. } => {
                if !out.contains(target) {
                    out.push(*target);
                }
            }
            Stmt::If { then_branch, else_branch, .. } => {
                collect_assign_targets(then_branch, out);
                collect_assign_targets(else_branch, out);
            }
            Stmt::Case { arms, .. } => {
                for arm in arms {
                    collect_assign_targets(&arm.body, out);
                }
            }
        }
    }
}

/// Builds the combinational "next value" expression for `target` by folding
/// `stmts` in program order: a matching `Assign` overwrites the running
/// value, and `If`/`Case` branch into a `Cond` between the two paths'
/// resulting values, defaulting to the value carried in from before the
/// branch (i.e. "hold" if this path doesn't touch `target`).
fn build_next_state(stmts: &[Stmt], target: NetId, fallback: Expr) -> Expr {
    let mut current = fallback;
    for stmt in stmts {
        current = apply_stmt(stmt, target, current);
    }
    current
}

fn apply_stmt(stmt: &Stmt, target: NetId, prev: Expr) -> Expr {
    match stmt {
        Stmt::Assign { target: t, value } => {
            if *t == target {
                value.clone()
            } else {
                prev
            }
        }
        Stmt::If { cond, then_branch, else_branch } => {
            let then_val = build_next_state(then_branch, target, prev.clone());
            let else_val = build_next_state(else_branch, target, prev.clone());
            if then_val == prev && else_val == prev {
                prev
            } else {
                Expr::Cond { arms: vec![(cond.clone(), then_val)], default: Box::new(else_val) }
            }
        }
        Stmt::Case { scrutinee, arms } => {
            let mut cond_arms = Vec::new();
            let mut default = prev.clone();
            let mut touched = false;
            for arm in arms {
                let val = build_next_state(&arm.body, target, prev.clone());
                match &arm.value {
                    Some(c) => {
                        if val != prev {
                            touched = true;
                        }
                        cond_arms.push((
                            Expr::Binary {
                                op: BinOp::Eq,
                                lhs: Box::new(scrutinee.clone()),
                                rhs: Box::new(Expr::Const(*c)),
                            },
                            val,
                        ));
                    }
                    None => {
                        if val != prev {
                            touched = true;
                        }
                        default = val;
                    }
                }
            }
            if !touched {
                prev
            } else {
                Expr::Cond { arms: cond_arms, default: Box::new(default) }
            }
        }
    }
}

fn infer_width(e: &Expr, m: &Module) -> u32 {
    match e {
        Expr::Const(c) => c.ty.width,
        Expr::Ref(id) => m.signals[*id as usize].ty.width,
        Expr::Binary { op, lhs, rhs } => match op {
            BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Gt
            | BinOp::Le
            | BinOp::Ge
            | BinOp::LogAnd
            | BinOp::LogOr => 1,
            _ => infer_width(lhs, m).max(infer_width(rhs, m)),
        },
        Expr::Unary { op, expr } => match op {
            UnOp::LogNot => 1,
            UnOp::BitNot | UnOp::Neg => infer_width(expr, m),
        },
        Expr::Cast { ty, .. } => ty.width,
        Expr::Slice { hi, lo, .. } => hi - lo + 1,
        Expr::Index { .. } => 1,
        Expr::Concat(items) => items.iter().map(|e| infer_width(e, m)).sum(),
        Expr::Cond { default, .. } => infer_width(default, m),
    }
}

fn resize_netref(v: NetRef, from_width: u32, to_width: u32) -> NetRef {
    use std::cmp::Ordering;
    match to_width.cmp(&from_width) {
        Ordering::Equal => v,
        Ordering::Less => NetRef::Slice { base: Box::new(v), hi: to_width - 1, lo: 0 },
        Ordering::Greater => {
            // Zero-extension for both signed and unsigned casts: a correct
            // sign-extension of a non-constant value needs an MSB-replicate
            // primitive this pass doesn't generate yet. Tracked as a known
            // simplification.
            let pad = to_width - from_width;
            NetRef::Concat(vec![NetRef::Const(ConstValue { value: 0, ty: Ty::uint(pad) }), v])
        }
    }
}

fn flatten_expr(e: &Expr, b: &mut Builder, m: &Module) -> NetRef {
    match e {
        Expr::Const(c) => NetRef::Const(*c),
        Expr::Ref(id) => NetRef::Net(*id),
        Expr::Binary { op, lhs, rhs } => {
            let lref = flatten_expr(lhs, b, m);
            let rref = flatten_expr(rhs, b, m);
            let lw = infer_width(lhs, m);
            let rw = infer_width(rhs, m);
            let out_width = match op {
                BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Gt
                | BinOp::Le
                | BinOp::Ge
                | BinOp::LogAnd
                | BinOp::LogOr => 1,
                _ => lw.max(rw),
            };
            let out = b.fresh_net(Ty::uint(out_width));
            let node = match op {
                BinOp::BitAnd | BinOp::LogAnd => {
                    IrNode::Gate(Gate { op: GateOp::And, output: out, inputs: vec![lref, rref] })
                }
                BinOp::BitOr | BinOp::LogOr => {
                    IrNode::Gate(Gate { op: GateOp::Or, output: out, inputs: vec![lref, rref] })
                }
                BinOp::BitXor => {
                    IrNode::Gate(Gate { op: GateOp::Xor, output: out, inputs: vec![lref, rref] })
                }
                BinOp::Add => {
                    IrNode::Arith(Arith { op: ArithOp::Add, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Sub => {
                    IrNode::Arith(Arith { op: ArithOp::Sub, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Mul => {
                    IrNode::Arith(Arith { op: ArithOp::Mul, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Div => {
                    IrNode::Arith(Arith { op: ArithOp::Div, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Rem => {
                    IrNode::Arith(Arith { op: ArithOp::Rem, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Shl => {
                    IrNode::Arith(Arith { op: ArithOp::Shl, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Shr => {
                    IrNode::Arith(Arith { op: ArithOp::Shr, output: out, lhs: lref, rhs: rref })
                }
                BinOp::Eq => IrNode::Compare(Compare {
                    op: CompareOp::Eq,
                    output: out,
                    lhs: lref,
                    rhs: rref,
                }),
                BinOp::Ne => IrNode::Compare(Compare {
                    op: CompareOp::Ne,
                    output: out,
                    lhs: lref,
                    rhs: rref,
                }),
                BinOp::Lt => IrNode::Compare(Compare {
                    op: CompareOp::Lt,
                    output: out,
                    lhs: lref,
                    rhs: rref,
                }),
                BinOp::Gt => IrNode::Compare(Compare {
                    op: CompareOp::Gt,
                    output: out,
                    lhs: lref,
                    rhs: rref,
                }),
                BinOp::Le => IrNode::Compare(Compare {
                    op: CompareOp::Le,
                    output: out,
                    lhs: lref,
                    rhs: rref,
                }),
                BinOp::Ge => IrNode::Compare(Compare {
                    op: CompareOp::Ge,
                    output: out,
                    lhs: lref,
                    rhs: rref,
                }),
            };
            b.body.push(node);
            NetRef::Net(out)
        }
        Expr::Unary { op, expr } => {
            let inner = flatten_expr(expr, b, m);
            let w = infer_width(expr, m);
            match op {
                UnOp::LogNot => {
                    let out = b.fresh_net(Ty::bit());
                    b.body.push(IrNode::Gate(Gate {
                        op: GateOp::Not,
                        output: out,
                        inputs: vec![inner],
                    }));
                    NetRef::Net(out)
                }
                UnOp::BitNot => {
                    let out = b.fresh_net(Ty::uint(w));
                    b.body.push(IrNode::Gate(Gate {
                        op: GateOp::Not,
                        output: out,
                        inputs: vec![inner],
                    }));
                    NetRef::Net(out)
                }
                UnOp::Neg => {
                    let out = b.fresh_net(Ty::uint(w));
                    let zero = NetRef::Const(ConstValue { value: 0, ty: Ty::uint(w) });
                    b.body.push(IrNode::Arith(Arith {
                        op: ArithOp::Sub,
                        output: out,
                        lhs: zero,
                        rhs: inner,
                    }));
                    NetRef::Net(out)
                }
            }
        }
        Expr::Cast { expr, ty } => {
            let inner = flatten_expr(expr, b, m);
            let w = infer_width(expr, m);
            resize_netref(inner, w, ty.width)
        }
        Expr::Slice { base, hi, lo } => {
            let inner = flatten_expr(base, b, m);
            NetRef::Slice { base: Box::new(inner), hi: *hi, lo: *lo }
        }
        Expr::Index { base, index } => {
            let base_ref = flatten_expr(base, b, m);
            let idx_ref = flatten_expr(index, b, m);
            let w = infer_width(base, m);
            let out = b.fresh_net(Ty::bit());
            let inputs: Vec<NetRef> = (0..w)
                .map(|bit| NetRef::Slice { base: Box::new(base_ref.clone()), hi: bit, lo: bit })
                .collect();
            b.body.push(IrNode::Mux(Mux { output: out, sel: idx_ref, inputs }));
            NetRef::Net(out)
        }
        Expr::Concat(items) => {
            NetRef::Concat(items.iter().map(|e| flatten_expr(e, b, m)).collect())
        }
        Expr::Cond { arms, default } => {
            let mut acc = flatten_expr(default, b, m);
            for (cond, val) in arms.iter().rev() {
                let cond_ref = flatten_expr(cond, b, m);
                let val_ref = flatten_expr(val, b, m);
                let w = infer_width(val, m);
                let out = b.fresh_net(Ty::uint(w));
                b.body.push(IrNode::Mux(Mux {
                    output: out,
                    sel: cond_ref,
                    inputs: vec![acc, val_ref],
                }));
                acc = NetRef::Net(out);
            }
            acc
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Edge, Port, PortDirection};

    fn dff_with_reset() -> Module {
        // on clk.rising { if (rst) { q = 0 } else { q = d } }
        let mut m = Module::new("M");
        let clk = 0;
        let rst = 1;
        let d = 2;
        let q = 3;
        m.signals.push(Signal {
            name: "clk".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "rst".into(),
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
            name: "q".into(),
            kind: SignalKind::Reg,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(Port {
            name: "clk".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: clk,
        });
        m.ports.push(Port {
            name: "rst".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: rst,
        });
        m.ports.push(Port {
            name: "d".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: d,
        });
        m.ports.push(Port {
            name: "q".into(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: q,
        });
        m.body.push(IrNode::Always(Always {
            clock: clk,
            edge: Edge::Rising,
            body: vec![Stmt::If {
                cond: Expr::Ref(rst),
                then_branch: vec![Stmt::Assign {
                    target: q,
                    value: Expr::Const(ConstValue { value: 0, ty: Ty::bit() }),
                }],
                else_branch: vec![Stmt::Assign { target: q, value: Expr::Ref(d) }],
            }],
        }));
        m
    }

    #[test]
    fn elaborates_conditional_process_into_single_register_with_mux_data() {
        let program = Program { modules: vec![dff_with_reset()], top: None };
        let out = elaborate(&program);
        let m = &out.modules[0];
        let regs: Vec<_> = m
            .body
            .iter()
            .filter_map(|n| match n {
                IrNode::Register(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(regs.len(), 1);
        assert_eq!(regs[0].output, 3);
        // data should reference a freshly created mux net, not d or const directly.
        assert!(matches!(regs[0].data, NetRef::Net(_)));
        let muxes = m.body.iter().filter(|n| matches!(n, IrNode::Mux(_))).count();
        assert_eq!(muxes, 1);
    }

    #[test]
    fn holds_value_on_untouched_branch() {
        // on clk.rising { if (en) { q = d } }  -- no else, so q holds itself.
        let mut m = Module::new("M");
        let clk = 0;
        let en = 1;
        let d = 2;
        let q = 3;
        m.signals.push(Signal {
            name: "clk".into(),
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
            name: "d".into(),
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
        m.body.push(IrNode::Always(Always {
            clock: clk,
            edge: Edge::Rising,
            body: vec![Stmt::If {
                cond: Expr::Ref(en),
                then_branch: vec![Stmt::Assign { target: q, value: Expr::Ref(d) }],
                else_branch: vec![],
            }],
        }));
        let program = Program { modules: vec![m], top: None };
        let out = elaborate(&program);
        let out_m = &out.modules[0];
        let mux = out_m
            .body
            .iter()
            .find_map(|n| match n {
                IrNode::Mux(mx) => Some(mx),
                _ => None,
            })
            .unwrap();
        // inputs[0] (else/false path) should fall back to holding q itself.
        assert_eq!(mux.inputs[0], NetRef::Net(q));
        assert_eq!(mux.inputs[1], NetRef::Net(d));
    }
}
