//! Lowers Silica IR (`tpt-silica-ir`, a typed flattened RTL representation) into
//! TPT IR (`tpt-silicon-ir`, the shared format between `tpt-silicon-synth`/`tpt-silicon-sim`), in
//! parallel to `tpt-silica-verilog`'s Verilog backend. Unlike Verilog codegen,
//! this produces a structured IR the rest of the TPT Silicon suite can keep
//! transforming rather than a text dump.

use std::collections::HashMap;
use tpt_silicon_ir::{
    Always, Assign as TptAssign, BinOp as TptBinOp, CaseArm as TptCaseArm, ConstValue,
    Edge as TptEdge, Expr as TptExpr, Instance as TptInstance, IrNode, Module as TptModule, NetId,
    Port as TptPort, PortDirection, Program as TptProgram, Signal as TptSignal,
    SignalKind as TptSignalKind, Stmt as TptStmt, Ty, UnOp as TptUnOp,
};

use tpt_silica_ir::{
    BinOp, CaseArm, Edge, EnumLayout, IrAssign, IrExpr, IrModule, IrProgram, IrStmt, IrType,
    PortDirection as SilicaPortDirection, SignalKind, UnOp,
};

#[derive(Debug, thiserror::Error)]
pub enum LowerError {
    #[error("undeclared signal `{0}` in Silica IR")]
    UndeclaredSignal(String),
    #[error("instance port connection is not a plain net reference: {0:?}")]
    InvalidNetRef(IrExpr),
}

/// Lowers a whole Silica program to TPT IR. The first module (matching
/// `tpt-silica-verilog`'s convention of one Verilog file per program) is not
/// assumed to be top; callers pick `top` themselves if needed.
pub fn lower_program(program: &IrProgram) -> Result<TptProgram, LowerError> {
    let modules = program
        .modules
        .iter()
        .map(|m| lower_module(m, &program.enums))
        .collect::<Result<_, _>>()?;
    Ok(TptProgram { modules, top: None })
}

struct NetTable {
    ids: HashMap<String, NetId>,
}

impl NetTable {
    fn get(&self, name: &str) -> Result<NetId, LowerError> {
        self.ids.get(name).copied().ok_or_else(|| LowerError::UndeclaredSignal(name.to_string()))
    }
}

fn lower_module(
    m: &IrModule,
    enums: &HashMap<String, EnumLayout>,
) -> Result<TptModule, LowerError> {
    let mut signals = Vec::new();
    let mut ids = HashMap::new();
    let mut ports = Vec::new();

    for port in &m.ports {
        let net = signals.len() as NetId;
        let ty = lower_type(&port.ty, enums);
        signals.push(TptSignal {
            name: port.name.clone(),
            kind: TptSignalKind::Wire,
            ty,
            init: None,
        });
        ids.insert(port.name.clone(), net);
        ports.push(TptPort {
            name: port.name.clone(),
            direction: lower_port_direction(port.direction),
            ty,
            net,
        });
    }

    for signal in &m.signals {
        let net = signals.len() as NetId;
        let ty = lower_type(&signal.ty, enums);
        let kind = match signal.kind {
            SignalKind::Reg => TptSignalKind::Reg,
            SignalKind::Wire => TptSignalKind::Wire,
        };
        let init = match kind {
            TptSignalKind::Reg => const_eval_literal(&signal.init, enums),
            TptSignalKind::Wire => None,
        };
        signals.push(TptSignal { name: signal.name.clone(), kind, ty, init });
        ids.insert(signal.name.clone(), net);
    }

    let table = NetTable { ids };
    let mut body = Vec::new();

    // `Wire<T>(expr)` signals carry their continuous driving expression in
    // `signal.init` (tpt-silica-verilog inlines it as `wire x = expr;`; here we
    // emit the equivalent explicit continuous assign). These must come
    // first in body order: `tpt-silicon-sim` evaluates combinational nodes in a
    // single forward pass, so a wire's driver has to precede its readers.
    for signal in &m.signals {
        if signal.kind == SignalKind::Wire {
            body.push(IrNode::Assign(TptAssign {
                target: table.get(&signal.name)?,
                value: expr_to_expr(&signal.init, &table, enums)?,
            }));
        }
    }

    for inst in &m.instances {
        body.push(IrNode::Instance(TptInstance {
            name: inst.name.clone(),
            module: inst.module.clone(),
            connections: inst
                .connections
                .iter()
                .map(|(port, expr)| Ok((port.clone(), expr_to_netref(expr, &table, enums)?)))
                .collect::<Result<_, LowerError>>()?,
        }));
    }

    for process in &m.processes {
        body.push(IrNode::Always(Always {
            clock: table.get(&process.clock)?,
            edge: match process.edge {
                Edge::Rising => TptEdge::Rising,
                Edge::Falling => TptEdge::Falling,
            },
            body: process
                .body
                .iter()
                .map(|s| lower_stmt(s, &table, enums))
                .collect::<Result<_, _>>()?,
        }));
    }

    for assign in &m.assigns {
        body.push(IrNode::Assign(lower_assign(assign, &table, enums)?));
    }

    Ok(TptModule {
        name: m.name.clone(),
        generics: m.generics.clone(),
        ports,
        signals,
        body,
        fabric: Vec::new(),
        metadata: tpt_silicon_ir::Metadata {
            source_location: None,
            timing: m
                .metadata
                .timing_ns
                .map(|ns| tpt_silicon_ir::TimingInfo { critical_path_ns: Some(ns) }),
            power: m
                .metadata
                .power_mw
                .map(|mw| tpt_silicon_ir::PowerInfo { dynamic_mw: Some(mw), static_mw: None }),
            area: m
                .metadata
                .area_um2
                .map(|a| tpt_silicon_ir::AreaInfo { cell_count: None, area_um2: Some(a) }),
        },
    })
}

fn lower_port_direction(d: SilicaPortDirection) -> PortDirection {
    match d {
        SilicaPortDirection::In | SilicaPortDirection::Clock | SilicaPortDirection::Reset => {
            PortDirection::Input
        }
        SilicaPortDirection::Out => PortDirection::Output,
        SilicaPortDirection::InOut => PortDirection::InOut,
    }
}

fn lower_type(ty: &IrType, enums: &HashMap<String, EnumLayout>) -> Ty {
    Ty { width: ty.width(enums).max(1), signed: ty.is_signed() }
}

/// Evaluates a `Reg<T>(literal)` initializer to a `ConstValue`. Only plain
/// integer/bool literals are handled (covers every initializer in the
/// current Silica examples); anything richer (e.g. an enum-variant
/// constructor) is left as `None`, meaning the register starts as `X` in
/// simulation rather than a computed reset value — a documented
/// simplification, not a silent truncation.
fn const_eval_literal(e: &IrExpr, enums: &HashMap<String, EnumLayout>) -> Option<ConstValue> {
    match e {
        IrExpr::IntLit(v, ty) => Some(ConstValue { value: *v, ty: lower_type(ty, enums) }),
        IrExpr::BoolLit(v) => Some(ConstValue { value: *v as i128, ty: Ty::bit() }),
        _ => None,
    }
}

fn lower_assign(
    a: &IrAssign,
    table: &NetTable,
    enums: &HashMap<String, EnumLayout>,
) -> Result<TptAssign, LowerError> {
    Ok(TptAssign { target: table.get(&a.target)?, value: expr_to_expr(&a.value, table, enums)? })
}

fn lower_stmt(
    s: &IrStmt,
    table: &NetTable,
    enums: &HashMap<String, EnumLayout>,
) -> Result<TptStmt, LowerError> {
    match s {
        IrStmt::Assign(a) => Ok(TptStmt::Assign {
            target: table.get(&a.target)?,
            value: expr_to_expr(&a.value, table, enums)?,
        }),
        IrStmt::If { cond, then_branch, else_branch } => Ok(TptStmt::If {
            cond: expr_to_expr(cond, table, enums)?,
            then_branch: then_branch
                .iter()
                .map(|s| lower_stmt(s, table, enums))
                .collect::<Result<_, _>>()?,
            else_branch: else_branch
                .as_ref()
                .map(|b| b.iter().map(|s| lower_stmt(s, table, enums)).collect::<Result<_, _>>())
                .transpose()?
                .unwrap_or_default(),
        }),
        IrStmt::Case { scrutinee, arms } => Ok(TptStmt::Case {
            scrutinee: expr_to_expr(scrutinee, table, enums)?,
            arms: arms.iter().map(|a| lower_case_arm(a, table, enums)).collect::<Result<_, _>>()?,
        }),
    }
}

fn lower_case_arm(
    a: &CaseArm,
    table: &NetTable,
    enums: &HashMap<String, EnumLayout>,
) -> Result<TptCaseArm, LowerError> {
    Ok(TptCaseArm {
        value: a.discriminant.map(|d| ConstValue { value: d as i128, ty: Ty::uint(64) }),
        body: a.body.iter().map(|s| lower_stmt(s, table, enums)).collect::<Result<_, _>>()?,
    })
}

fn expr_to_expr(
    e: &IrExpr,
    table: &NetTable,
    enums: &HashMap<String, EnumLayout>,
) -> Result<TptExpr, LowerError> {
    match e {
        IrExpr::IntLit(v, ty) => {
            Ok(TptExpr::Const(ConstValue { value: *v, ty: lower_type(ty, enums) }))
        }
        IrExpr::BoolLit(v) => Ok(TptExpr::Const(ConstValue { value: *v as i128, ty: Ty::bit() })),
        IrExpr::Ident(name) => Ok(TptExpr::Ref(table.get(name)?)),
        IrExpr::Binary { op, lhs, rhs } => Ok(TptExpr::Binary {
            op: lower_binop(*op),
            lhs: Box::new(expr_to_expr(lhs, table, enums)?),
            rhs: Box::new(expr_to_expr(rhs, table, enums)?),
        }),
        IrExpr::Unary { op, expr } => Ok(TptExpr::Unary {
            op: lower_unop(*op),
            expr: Box::new(expr_to_expr(expr, table, enums)?),
        }),
        IrExpr::Cast { expr, ty } => Ok(TptExpr::Cast {
            expr: Box::new(expr_to_expr(expr, table, enums)?),
            ty: lower_type(ty, enums),
        }),
        IrExpr::Index { base, index } => Ok(TptExpr::Index {
            base: Box::new(expr_to_expr(base, table, enums)?),
            index: Box::new(expr_to_expr(index, table, enums)?),
        }),
        IrExpr::Slice { base, hi, lo } => Ok(TptExpr::Slice {
            base: Box::new(expr_to_expr(base, table, enums)?),
            hi: *hi,
            lo: *lo,
        }),
        IrExpr::Concat(items) => Ok(TptExpr::Concat(
            items.iter().map(|e| expr_to_expr(e, table, enums)).collect::<Result<_, _>>()?,
        )),
        IrExpr::When { arms, otherwise } => Ok(TptExpr::Cond {
            arms: arms
                .iter()
                .map(|(c, v)| Ok((expr_to_expr(c, table, enums)?, expr_to_expr(v, table, enums)?)))
                .collect::<Result<_, LowerError>>()?,
            default: Box::new(expr_to_expr(otherwise, table, enums)?),
        }),
    }
}

/// Converts a Silica expression into a net-only [`tpt_silicon_ir::NetRef`], for
/// contexts (like instance port connections) that don't carry computation.
/// Any non-trivial subexpression collapses to a `Const` fallback of `0`
/// is *not* performed silently — instead we only accept the net-only subset
/// (`Ident`/`IntLit`/`Slice`/`Concat`) and error on anything richer, since
/// Silica's typechecker only allows plain signal references or literals as
/// instance port arguments.
fn expr_to_netref(
    e: &IrExpr,
    table: &NetTable,
    enums: &HashMap<String, EnumLayout>,
) -> Result<tpt_silicon_ir::NetRef, LowerError> {
    match e {
        IrExpr::Ident(name) => Ok(tpt_silicon_ir::NetRef::Net(table.get(name)?)),
        IrExpr::IntLit(v, ty) => {
            Ok(tpt_silicon_ir::NetRef::Const(ConstValue { value: *v, ty: lower_type(ty, enums) }))
        }
        IrExpr::BoolLit(v) => {
            Ok(tpt_silicon_ir::NetRef::Const(ConstValue { value: *v as i128, ty: Ty::bit() }))
        }
        IrExpr::Slice { base, hi, lo } => Ok(tpt_silicon_ir::NetRef::Slice {
            base: Box::new(expr_to_netref(base, table, enums)?),
            hi: *hi,
            lo: *lo,
        }),
        IrExpr::Concat(items) => Ok(tpt_silicon_ir::NetRef::Concat(
            items.iter().map(|e| expr_to_netref(e, table, enums)).collect::<Result<_, _>>()?,
        )),
        other => Err(LowerError::InvalidNetRef(other.clone())),
    }
}

fn lower_binop(op: BinOp) -> TptBinOp {
    match op {
        BinOp::Add => TptBinOp::Add,
        BinOp::Sub => TptBinOp::Sub,
        BinOp::Mul => TptBinOp::Mul,
        BinOp::Div => TptBinOp::Div,
        BinOp::Rem => TptBinOp::Rem,
        BinOp::And => TptBinOp::LogAnd,
        BinOp::Or => TptBinOp::LogOr,
        BinOp::BitAnd => TptBinOp::BitAnd,
        BinOp::BitOr => TptBinOp::BitOr,
        BinOp::BitXor => TptBinOp::BitXor,
        BinOp::Eq => TptBinOp::Eq,
        BinOp::Ne => TptBinOp::Ne,
        BinOp::Lt => TptBinOp::Lt,
        BinOp::Gt => TptBinOp::Gt,
        BinOp::Le => TptBinOp::Le,
        BinOp::Ge => TptBinOp::Ge,
    }
}

fn lower_unop(op: UnOp) -> TptUnOp {
    match op {
        UnOp::Not => TptUnOp::LogNot,
        UnOp::Neg => TptUnOp::Neg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(src: &str) -> IrProgram {
        let (ast, parse_diags) = tpt_silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new(), "parse errors: {parse_diags:?}");
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new(), "check errors: {check_diags:?}");
        tpt_silica_ir::lower(&checked)
    }

    #[test]
    fn lowers_counter_to_tpt_ir() {
        let tpt_silica_ir = build(
            r#"
            module Counter(
                clk: Clock,
                rst: Reset,
                enable: In<Bit>,
                count: Out<u8>,
            ) {
                let counter = Reg<u8>(0);

                on clk.rising {
                    when rst.read() {
                        counter.write(0);
                    } otherwise when enable.read() {
                        counter.write(counter.read() + 1);
                    }
                }

                count.write(counter.read());
            }
        "#,
        );
        let tpt = lower_program(&tpt_silica_ir).unwrap();
        assert_eq!(tpt.modules.len(), 1);
        let m = &tpt.modules[0];
        assert_eq!(m.name, "Counter");
        assert_eq!(m.ports.len(), 4);
        // 4 ports + 1 register signal.
        assert_eq!(m.signals.len(), 5);
        let counter_net = m.signals.iter().position(|s| s.name == "counter").unwrap() as NetId;
        assert_eq!(m.signals[counter_net as usize].kind, TptSignalKind::Reg);
        assert_eq!(m.signals[counter_net as usize].ty, Ty::uint(8));

        let always_count = m.body.iter().filter(|n| matches!(n, IrNode::Always(_))).count();
        assert_eq!(always_count, 1);
        let assign_count = m.body.iter().filter(|n| matches!(n, IrNode::Assign(_))).count();
        assert_eq!(assign_count, 1);
    }

    #[test]
    fn round_trips_through_tpt_ir_serialization() {
        let tpt_silica_ir = build(
            r#"
            module M(clk: Clock, a: In<u8>, b: Out<u8>) {
                b.write(a.read());
            }
        "#,
        );
        let tpt = lower_program(&tpt_silica_ir).unwrap();
        let bytes = tpt_silicon_ir::to_bytes(&tpt).unwrap();
        let back = tpt_silicon_ir::from_bytes(&bytes).unwrap();
        assert_eq!(tpt, back);
    }

    #[test]
    fn lowers_module_instantiation_to_instance_node() {
        let tpt_silica_ir = build(
            r#"
            module Sub(clk: Clock, a: In<u8>, b: Out<u8>) {
                b.write(a.read());
            }
            module Top(clk: Clock, x: In<u8>, y: Out<u8>) {
                let inst = Sub(clk: clk, a: x, b: y);
            }
        "#,
        );
        let tpt = lower_program(&tpt_silica_ir).unwrap();
        let top = tpt.modules.iter().find(|m| m.name == "Top").unwrap();
        let inst = top.body.iter().find_map(|n| match n {
            IrNode::Instance(i) => Some(i),
            _ => None,
        });
        assert!(inst.is_some());
        assert_eq!(inst.unwrap().module, "Sub");
        assert_eq!(inst.unwrap().connections.len(), 3);
    }
}
