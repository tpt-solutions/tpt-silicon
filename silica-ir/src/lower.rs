use crate::types::*;
use silica_parse::ast as p;
use silica_typecheck::{CheckedModule, CheckedProgram, VarInfo, VarKind};
use std::collections::HashMap;

/// Lowers a type-checked program into [`IrProgram`]. This is a
/// straight-line lowering (not a graph-based SSA construction): each
/// module body becomes a list of signals/instances/processes/assigns,
/// which is what Phase 1's Verilog backend consumes. A true SSA form with
/// dataflow optimization passes is deferred to Phase 3 (`tpt-synth`).
pub fn lower(program: &CheckedProgram) -> IrProgram {
    let enums = program
        .enums
        .values()
        .map(|e| (e.name.clone(), build_enum_layout(e)))
        .collect::<HashMap<_, _>>();

    let modules = program
        .modules
        .iter()
        .map(|m| lower_module(m, &enums))
        .collect();

    IrProgram { modules, enums }
}

fn bits_for_count(n: usize) -> u32 {
    if n <= 1 {
        0
    } else {
        (usize::BITS - (n - 1).leading_zeros()).max(1)
    }
}

fn field_width(ty: &p::TypeExpr) -> u32 {
    match ty {
        p::TypeExpr::Bit => 1,
        p::TypeExpr::UInt(w) | p::TypeExpr::IInt(w) => *w,
        p::TypeExpr::Fixed(w, _) => *w,
        _ => 1,
    }
}

fn build_enum_layout(def: &p::EnumDef) -> EnumLayout {
    let discriminant_width = bits_for_count(def.variants.len());
    let mut variants = Vec::new();
    let mut payload_width = 0u32;

    for (idx, variant) in def.variants.iter().enumerate() {
        let mut fields = Vec::new();
        let mut offset = 0u32;
        match &variant.kind {
            p::VariantKind::Unit => {}
            p::VariantKind::Tuple(types) => {
                for (i, ty) in types.iter().enumerate() {
                    let w = field_width(ty);
                    fields.push((i.to_string(), lower_type(ty), offset + w - 1, offset));
                    offset += w;
                }
            }
            p::VariantKind::Struct(named_fields) => {
                for (name, ty) in named_fields {
                    let w = field_width(ty);
                    fields.push((name.clone(), lower_type(ty), offset + w - 1, offset));
                    offset += w;
                }
            }
        }
        payload_width = payload_width.max(offset);
        variants.push(EnumVariantLayout {
            name: variant.name.clone(),
            discriminant: idx as u64,
            fields,
        });
    }

    EnumLayout {
        name: def.name.clone(),
        discriminant_width,
        payload_width,
        total_width: (discriminant_width + payload_width).max(1),
        variants,
    }
}

fn lower_type(ty: &p::TypeExpr) -> IrType {
    match ty {
        p::TypeExpr::Bit => IrType::Bit,
        p::TypeExpr::Clock => IrType::Clock,
        p::TypeExpr::Reset => IrType::Reset,
        p::TypeExpr::UInt(w) => IrType::UInt(*w),
        p::TypeExpr::IInt(w) => IrType::IInt(*w),
        p::TypeExpr::Fixed(w, f) => IrType::Fixed(*w, *f),
        p::TypeExpr::Array(elem, size) => {
            IrType::Array(Box::new(lower_type(elem)), const_eval(size).max(0) as u32)
        }
        p::TypeExpr::In(t) | p::TypeExpr::Out(t) | p::TypeExpr::InOut(t) => lower_type(t),
        p::TypeExpr::Reg(t) | p::TypeExpr::Wire(t) => lower_type(t),
        p::TypeExpr::Tuple(types) => {
            // Represented as a flat concatenation; width is the sum of members.
            IrType::UInt(types.iter().map(field_width).sum())
        }
        p::TypeExpr::Named(name, _) => IrType::Named(name.clone()),
    }
}

fn const_eval(expr: &p::Expr) -> i128 {
    match &expr.kind {
        p::ExprKind::IntLit(v) => *v,
        _ => 0,
    }
}

fn lower_direction(d: p::PortDirection) -> PortDirection {
    match d {
        p::PortDirection::In => PortDirection::In,
        p::PortDirection::Out => PortDirection::Out,
        p::PortDirection::InOut => PortDirection::InOut,
        p::PortDirection::Clock => PortDirection::Clock,
        p::PortDirection::Reset => PortDirection::Reset,
    }
}

struct LowerCtx<'a> {
    vars: &'a HashMap<String, VarInfo>,
    enums: &'a HashMap<String, EnumLayout>,
}

fn lower_module(module: &CheckedModule, enums: &HashMap<String, EnumLayout>) -> IrModule {
    let def = &module.def;
    let ctx = LowerCtx {
        vars: &module.vars,
        enums,
    };

    let ports = def
        .ports
        .iter()
        .map(|port| IrPort {
            name: port.name.clone(),
            direction: lower_direction(port.ty.direction().unwrap_or(p::PortDirection::In)),
            ty: lower_type(port.ty.inner()),
        })
        .collect();

    let mut signals = Vec::new();
    let mut instances = Vec::new();
    let mut processes = Vec::new();
    let mut assigns = Vec::new();

    for stmt in &def.body {
        match stmt {
            p::Stmt::Let { name, value, .. } => {
                let Some(info) = ctx.vars.get(name) else {
                    continue;
                };
                match &info.kind {
                    VarKind::Reg => {
                        let init = extract_init_expr(value);
                        signals.push(IrSignal {
                            name: name.clone(),
                            kind: SignalKind::Reg,
                            ty: lower_type(&info.ty),
                            init: lower_expr(init, Some(&lower_type(&info.ty)), &ctx),
                        });
                    }
                    VarKind::Wire => {
                        let init = extract_init_expr(value);
                        signals.push(IrSignal {
                            name: name.clone(),
                            kind: SignalKind::Wire,
                            ty: lower_type(&info.ty),
                            init: lower_expr(init, Some(&lower_type(&info.ty)), &ctx),
                        });
                    }
                    VarKind::Instance(module_name) => {
                        instances.push(IrInstance {
                            name: name.clone(),
                            module: module_name.clone(),
                            connections: lower_instance_args(value, &ctx),
                        });
                    }
                    VarKind::Port(_) | VarKind::GenericParam => {}
                }
            }
            p::Stmt::On { clock, edge, body, .. } => {
                let p::ExprKind::Ident(clock_name) = &clock.kind else {
                    continue;
                };
                processes.push(IrProcess {
                    clock: clock_name.clone(),
                    edge: match edge {
                        p::Edge::Rising => Edge::Rising,
                        p::Edge::Falling => Edge::Falling,
                    },
                    body: lower_stmts(body, &ctx),
                });
            }
            p::Stmt::Expr { expr, .. } => {
                if let Some((target, arg)) = as_write(expr) {
                    let expected = ctx.vars.get(target).map(|v| lower_type(&v.ty));
                    assigns.push(IrAssign {
                        target: target.to_string(),
                        value: lower_expr(arg, expected.as_ref(), &ctx),
                    });
                }
            }
            p::Stmt::When { .. } | p::Stmt::Match { .. } => {
                // Combinational `when`/`match` at module scope isn't in the
                // Phase 1 example set; skip rather than guess a lowering.
            }
        }
    }

    IrModule {
        name: def.name.clone(),
        generics: def.generics.iter().map(|g| g.name.clone()).collect(),
        ports,
        signals,
        instances,
        processes,
        assigns,
        metadata: Metadata::default(),
    }
}

/// `Reg<T>(init)` / `Wire<T>(expr)` both parse as a `Call` around a `Generic`
/// callee; this pulls out the single constructor argument.
fn extract_init_expr(value: &p::Expr) -> &p::Expr {
    if let p::ExprKind::Call { args, .. } = &value.kind {
        if let Some(p::CallArg::Positional(e)) = args.first() {
            return e;
        }
        if let Some(p::CallArg::Named(_, e)) = args.first() {
            return e;
        }
    }
    value
}

fn lower_instance_args(value: &p::Expr, ctx: &LowerCtx) -> Vec<(String, IrExpr)> {
    let p::ExprKind::Call { args, .. } = &value.kind else {
        return Vec::new();
    };
    args.iter()
        .filter_map(|a| match a {
            p::CallArg::Named(name, expr) => Some((name.clone(), lower_expr(expr, None, ctx))),
            p::CallArg::Positional(_) => None,
        })
        .collect()
}

fn as_write(expr: &p::Expr) -> Option<(&str, &p::Expr)> {
    let p::ExprKind::MethodCall {
        receiver,
        method,
        args,
    } = &expr.kind
    else {
        return None;
    };
    if method != "write" {
        return None;
    }
    let p::ExprKind::Ident(name) = &receiver.kind else {
        return None;
    };
    args.first().map(|a| (name.as_str(), a))
}

fn lower_stmts(stmts: &[p::Stmt], ctx: &LowerCtx) -> Vec<IrStmt> {
    stmts.iter().filter_map(|s| lower_stmt(s, ctx)).collect()
}

fn lower_stmt(stmt: &p::Stmt, ctx: &LowerCtx) -> Option<IrStmt> {
    match stmt {
        p::Stmt::Expr { expr, .. } => {
            let (target, arg) = as_write(expr)?;
            let expected = ctx.vars.get(target).map(|v| lower_type(&v.ty));
            Some(IrStmt::Assign(IrAssign {
                target: target.to_string(),
                value: lower_expr(arg, expected.as_ref(), ctx),
            }))
        }
        p::Stmt::When { arms, otherwise, .. } => {
            let mut else_branch = otherwise.as_ref().map(|b| lower_stmts(b, ctx));
            for (cond, body) in arms.iter().rev() {
                let then_branch = lower_stmts(body, ctx);
                else_branch = Some(vec![IrStmt::If {
                    cond: lower_expr(cond, Some(&IrType::Bit), ctx),
                    then_branch,
                    else_branch,
                }]);
            }
            else_branch.and_then(|mut v| if v.len() == 1 { v.pop() } else { None })
        }
        p::Stmt::Match { scrutinee, arms, .. } => lower_match(scrutinee, arms, ctx),
        p::Stmt::Let { .. } | p::Stmt::On { .. } => None,
    }
}

fn lower_match(scrutinee: &p::Expr, arms: &[p::MatchArm], ctx: &LowerCtx) -> Option<IrStmt> {
    let enum_name = match scrutinee_type(scrutinee, ctx)? {
        IrType::Named(name) => name,
        _ => return None,
    };
    let layout = ctx.enums.get(&enum_name)?.clone();
    let scrutinee_expr = lower_expr(scrutinee, None, ctx);

    let disc_expr = if layout.payload_width == 0 {
        scrutinee_expr.clone()
    } else {
        IrExpr::Slice {
            base: Box::new(scrutinee_expr.clone()),
            hi: layout.total_width - 1,
            lo: layout.payload_width,
        }
    };

    let case_arms = arms
        .iter()
        .map(|arm| lower_case_arm(arm, &layout, &scrutinee_expr, ctx))
        .collect();

    Some(IrStmt::Case {
        scrutinee: disc_expr,
        arms: case_arms,
    })
}

/// Best-effort "what type does this expression naturally have" lookup, used
/// to size integer-literal operands of comparisons/logical ops correctly
/// (their own result is always `Bit`, so the outer `expected` type must not
/// be propagated down to them the way it is for arithmetic operators).
fn natural_type(expr: &p::Expr, ctx: &LowerCtx) -> Option<IrType> {
    match &expr.kind {
        p::ExprKind::MethodCall { receiver, .. } => natural_type(receiver, ctx),
        p::ExprKind::Ident(name) => ctx.vars.get(name).map(|v| lower_type(&v.ty)),
        p::ExprKind::Cast { ty, .. } => Some(lower_type(ty)),
        p::ExprKind::Index { .. } => Some(IrType::Bit),
        p::ExprKind::Binary { op, lhs, rhs } if is_arithmetic(*op) => {
            natural_type(lhs, ctx).or_else(|| natural_type(rhs, ctx))
        }
        _ => None,
    }
}

fn is_arithmetic(op: p::BinOp) -> bool {
    matches!(
        op,
        p::BinOp::Add
            | p::BinOp::Sub
            | p::BinOp::Mul
            | p::BinOp::Div
            | p::BinOp::Rem
            | p::BinOp::BitAnd
            | p::BinOp::BitOr
            | p::BinOp::BitXor
    )
}

fn scrutinee_type(expr: &p::Expr, ctx: &LowerCtx) -> Option<IrType> {
    natural_type(expr, ctx)
}

fn lower_case_arm(
    arm: &p::MatchArm,
    layout: &EnumLayout,
    scrutinee_expr: &IrExpr,
    ctx: &LowerCtx,
) -> CaseArm {
    match &arm.pattern {
        p::Pattern::Wildcard | p::Pattern::Ident(_) => CaseArm {
            discriminant: None,
            body: lower_stmts(&arm.body, ctx),
        },
        p::Pattern::Variant { path, fields } => {
            let variant_name = path.rsplit("::").next().unwrap_or(path.as_str());
            let Some(variant) = layout.variants.iter().find(|v| v.name == variant_name) else {
                return CaseArm {
                    discriminant: None,
                    body: lower_stmts(&arm.body, ctx),
                };
            };
            let mut body = lower_stmts(&arm.body, ctx);
            let bindings: Vec<(String, u32, u32)> = match fields {
                p::VariantPatternFields::Unit => Vec::new(),
                p::VariantPatternFields::Tuple(pats) => pats
                    .iter()
                    .enumerate()
                    .filter_map(|(i, pat)| match pat {
                        p::Pattern::Ident(bind) => variant
                            .fields
                            .iter()
                            .find(|(fname, ..)| fname == &i.to_string())
                            .map(|(_, _, hi, lo)| (bind.clone(), *hi, *lo)),
                        _ => None,
                    })
                    .collect(),
                p::VariantPatternFields::Struct(named) => named
                    .iter()
                    .filter_map(|(fname, pat)| {
                        let bind = match pat {
                            p::Pattern::Ident(b) => b.clone(),
                            _ => fname.clone(),
                        };
                        variant
                            .fields
                            .iter()
                            .find(|(vf, ..)| vf == fname)
                            .map(|(_, _, hi, lo)| (bind, *hi, *lo))
                    })
                    .collect(),
            };
            for (bind_name, hi, lo) in bindings {
                let replacement = IrExpr::Slice {
                    base: Box::new(scrutinee_expr.clone()),
                    hi,
                    lo,
                };
                body = substitute_stmts(body, &bind_name, &replacement);
            }
            CaseArm {
                discriminant: Some(variant.discriminant),
                body,
            }
        }
        p::Pattern::IntLit(v) => CaseArm {
            discriminant: Some(*v as u64),
            body: lower_stmts(&arm.body, ctx),
        },
        p::Pattern::BoolLit(v) => CaseArm {
            discriminant: Some(*v as u64),
            body: lower_stmts(&arm.body, ctx),
        },
    }
}

fn substitute_stmts(stmts: Vec<IrStmt>, name: &str, replacement: &IrExpr) -> Vec<IrStmt> {
    stmts
        .into_iter()
        .map(|s| substitute_stmt(s, name, replacement))
        .collect()
}

fn substitute_stmt(stmt: IrStmt, name: &str, replacement: &IrExpr) -> IrStmt {
    match stmt {
        IrStmt::Assign(IrAssign { target, value }) => IrStmt::Assign(IrAssign {
            target,
            value: substitute_expr(value, name, replacement),
        }),
        IrStmt::If {
            cond,
            then_branch,
            else_branch,
        } => IrStmt::If {
            cond: substitute_expr(cond, name, replacement),
            then_branch: substitute_stmts(then_branch, name, replacement),
            else_branch: else_branch.map(|b| substitute_stmts(b, name, replacement)),
        },
        IrStmt::Case { scrutinee, arms } => IrStmt::Case {
            scrutinee: substitute_expr(scrutinee, name, replacement),
            arms: arms
                .into_iter()
                .map(|arm| CaseArm {
                    discriminant: arm.discriminant,
                    body: substitute_stmts(arm.body, name, replacement),
                })
                .collect(),
        },
    }
}

fn substitute_expr(expr: IrExpr, name: &str, replacement: &IrExpr) -> IrExpr {
    match expr {
        IrExpr::Ident(ref n) if n == name => replacement.clone(),
        IrExpr::Binary { op, lhs, rhs } => IrExpr::Binary {
            op,
            lhs: Box::new(substitute_expr(*lhs, name, replacement)),
            rhs: Box::new(substitute_expr(*rhs, name, replacement)),
        },
        IrExpr::Unary { op, expr } => IrExpr::Unary {
            op,
            expr: Box::new(substitute_expr(*expr, name, replacement)),
        },
        IrExpr::Cast { expr, ty } => IrExpr::Cast {
            expr: Box::new(substitute_expr(*expr, name, replacement)),
            ty,
        },
        IrExpr::Index { base, index } => IrExpr::Index {
            base: Box::new(substitute_expr(*base, name, replacement)),
            index: Box::new(substitute_expr(*index, name, replacement)),
        },
        IrExpr::Slice { base, hi, lo } => IrExpr::Slice {
            base: Box::new(substitute_expr(*base, name, replacement)),
            hi,
            lo,
        },
        IrExpr::Concat(items) => IrExpr::Concat(
            items
                .into_iter()
                .map(|e| substitute_expr(e, name, replacement))
                .collect(),
        ),
        IrExpr::When { arms, otherwise } => IrExpr::When {
            arms: arms
                .into_iter()
                .map(|(c, v)| {
                    (
                        substitute_expr(c, name, replacement),
                        substitute_expr(v, name, replacement),
                    )
                })
                .collect(),
            otherwise: Box::new(substitute_expr(*otherwise, name, replacement)),
        },
        other => other,
    }
}

fn lower_expr(expr: &p::Expr, expected: Option<&IrType>, ctx: &LowerCtx) -> IrExpr {
    match &expr.kind {
        p::ExprKind::IntLit(v) => {
            IrExpr::IntLit(*v, expected.cloned().unwrap_or(IrType::UInt(32)))
        }
        p::ExprKind::FloatLit(v) => IrExpr::IntLit(
            (*v * 256.0) as i128,
            expected.cloned().unwrap_or(IrType::Fixed(16, 8)),
        ),
        p::ExprKind::BoolLit(v) => IrExpr::BoolLit(*v),
        p::ExprKind::Ident(name) => IrExpr::Ident(name.clone()),
        // `.read()` (and any other method, in this subset) just unwraps to
        // the underlying signal; there is nothing else to lower it to.
        p::ExprKind::MethodCall { receiver, .. } => lower_expr(receiver, expected, ctx),
        p::ExprKind::Field { receiver, .. } => lower_expr(receiver, expected, ctx),
        p::ExprKind::Binary { op, lhs, rhs } => {
            // Comparisons/logical ops always produce `Bit`, so the operands'
            // width must come from their own natural type, not from
            // `expected` (which describes the *result*'s expected type).
            let operand_expected = if is_arithmetic(*op) {
                expected
                    .cloned()
                    .or_else(|| natural_type(lhs, ctx))
                    .or_else(|| natural_type(rhs, ctx))
            } else {
                natural_type(lhs, ctx).or_else(|| natural_type(rhs, ctx))
            };
            let lhs_ir = lower_expr(lhs, operand_expected.as_ref(), ctx);
            let rhs_ir = lower_expr(rhs, operand_expected.as_ref(), ctx);
            IrExpr::Binary {
                op: lower_binop(*op),
                lhs: Box::new(lhs_ir),
                rhs: Box::new(rhs_ir),
            }
        }
        p::ExprKind::Unary { op, expr } => IrExpr::Unary {
            op: match op {
                p::UnOp::Not => UnOp::Not,
                p::UnOp::Neg => UnOp::Neg,
            },
            expr: Box::new(lower_expr(expr, expected, ctx)),
        },
        p::ExprKind::Cast { expr, ty } => IrExpr::Cast {
            expr: Box::new(lower_expr(expr, None, ctx)),
            ty: lower_type(ty),
        },
        p::ExprKind::Index { base, index } => IrExpr::Index {
            base: Box::new(lower_expr(base, None, ctx)),
            index: Box::new(lower_expr(index, None, ctx)),
        },
        p::ExprKind::WhenExpr { arms, otherwise } => IrExpr::When {
            arms: arms
                .iter()
                .map(|(c, v)| {
                    (
                        lower_expr(c, Some(&IrType::Bit), ctx),
                        lower_expr(v, expected, ctx),
                    )
                })
                .collect(),
            otherwise: Box::new(lower_expr(otherwise, expected, ctx)),
        },
        p::ExprKind::Path(segments) => lower_enum_literal(segments, &[], ctx),
        p::ExprKind::StructLit { path, fields } => lower_enum_literal(
            std::slice::from_ref(path),
            &fields.iter().map(|(n, e)| (n.clone(), e)).collect::<Vec<_>>(),
            ctx,
        ),
        p::ExprKind::Array(items) => IrExpr::Concat(
            items.iter().map(|e| lower_expr(e, None, ctx)).collect(),
        ),
        p::ExprKind::ArrayRepeat { value, count } => {
            let n = const_eval(count).max(0) as usize;
            let v = lower_expr(value, None, ctx);
            IrExpr::Concat(std::iter::repeat_n(v, n).collect())
        }
        p::ExprKind::Call { .. } | p::ExprKind::Generic { .. } => IrExpr::IntLit(0, IrType::Bit),
    }
}

fn lower_enum_literal(path: &[String], fields: &[(String, &p::Expr)], ctx: &LowerCtx) -> IrExpr {
    let variant_name = path.last().cloned().unwrap_or_default();
    let Some(layout) = ctx
        .enums
        .values()
        .find(|l| l.variants.iter().any(|v| v.name == variant_name))
    else {
        return IrExpr::IntLit(0, IrType::Bit);
    };
    let variant = layout
        .variants
        .iter()
        .find(|v| v.name == variant_name)
        .unwrap();
    let disc = IrExpr::IntLit(
        variant.discriminant as i128,
        IrType::UInt(layout.discriminant_width.max(1)),
    );
    if layout.payload_width == 0 {
        return disc;
    }
    let mut payload_bits = vec![IrExpr::IntLit(0, IrType::Bit); layout.payload_width as usize];
    for (fname, ty, hi, lo) in &variant.fields {
        let value_expr = fields
            .iter()
            .find(|(n, _)| n == fname)
            .map(|(_, e)| lower_expr(e, Some(ty), ctx))
            .unwrap_or(IrExpr::IntLit(0, ty.clone()));
        // Represent the field as a single concatenated chunk at its slot;
        // exact bit-for-bit packing is refined by the Verilog backend.
        payload_bits[(*lo) as usize] = value_expr;
        for bit in payload_bits.iter_mut().take(*hi as usize).skip(*lo as usize + 1) {
            *bit = IrExpr::IntLit(0, IrType::Bit);
        }
    }
    IrExpr::Concat(vec![disc, IrExpr::Concat(payload_bits)])
}

fn lower_binop(op: p::BinOp) -> BinOp {
    match op {
        p::BinOp::Add => BinOp::Add,
        p::BinOp::Sub => BinOp::Sub,
        p::BinOp::Mul => BinOp::Mul,
        p::BinOp::Div => BinOp::Div,
        p::BinOp::Rem => BinOp::Rem,
        p::BinOp::And => BinOp::And,
        p::BinOp::Or => BinOp::Or,
        p::BinOp::BitAnd => BinOp::BitAnd,
        p::BinOp::BitOr => BinOp::BitOr,
        p::BinOp::BitXor => BinOp::BitXor,
        p::BinOp::Eq => BinOp::Eq,
        p::BinOp::Ne => BinOp::Ne,
        p::BinOp::Lt => BinOp::Lt,
        p::BinOp::Gt => BinOp::Gt,
        p::BinOp::Le => BinOp::Le,
        p::BinOp::Ge => BinOp::Ge,
    }
}
