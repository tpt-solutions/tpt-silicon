use std::collections::HashSet;
use tpt_silicon_parse::ast::*;

/// Flattens a module's items, descending into `generate`/`if`/`for` blocks so
/// rules see instances, nets, and always-blocks regardless of generate nesting.
pub fn flatten_items(items: &[ModuleItem]) -> Vec<&ModuleItem> {
    let mut out = Vec::new();
    flatten_items_into(items, &mut out);
    out
}

fn flatten_items_into<'a>(items: &'a [ModuleItem], out: &mut Vec<&'a ModuleItem>) {
    for item in items {
        match item {
            ModuleItem::GenerateBlock(inner) => flatten_items_into(inner, out),
            ModuleItem::GenerateIf(gi) => {
                flatten_items_into(&gi.then_branch, out);
                if let Some(e) = &gi.else_branch {
                    flatten_items_into(e, out);
                }
            }
            ModuleItem::GenerateFor(gf) => flatten_items_into(&gf.body, out),
            other => out.push(other),
        }
    }
}

/// Collects every bare identifier referenced anywhere inside `expr`
/// (excluding field/method names), used by rules that need "is this signal
/// read anywhere" style reachability checks.
pub fn collect_idents_expr(expr: &Expr, out: &mut HashSet<String>) {
    match &expr.kind {
        ExprKind::Number(_) => {}
        ExprKind::Ident(name) => {
            out.insert(name.clone());
        }
        ExprKind::SysCall { args, .. } | ExprKind::Call { args, .. } => {
            for a in args {
                collect_idents_expr(a, out);
            }
        }
        ExprKind::Concat(items) => {
            for i in items {
                collect_idents_expr(i, out);
            }
        }
        ExprKind::Replicate { count, value } => {
            collect_idents_expr(count, out);
            collect_idents_expr(value, out);
        }
        ExprKind::Index { base, index } => {
            collect_idents_expr(base, out);
            collect_idents_expr(index, out);
        }
        ExprKind::PartSelect { base, msb, lsb } => {
            collect_idents_expr(base, out);
            collect_idents_expr(msb, out);
            collect_idents_expr(lsb, out);
        }
        ExprKind::IndexedPartSelect { base, start, width, .. } => {
            collect_idents_expr(base, out);
            collect_idents_expr(start, out);
            collect_idents_expr(width, out);
        }
        ExprKind::Field { base, .. } => collect_idents_expr(base, out),
        ExprKind::Unary { expr, .. } => collect_idents_expr(expr, out),
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_idents_expr(lhs, out);
            collect_idents_expr(rhs, out);
        }
        ExprKind::Ternary { cond, then_branch, else_branch } => {
            collect_idents_expr(cond, out);
            collect_idents_expr(then_branch, out);
            collect_idents_expr(else_branch, out);
        }
    }
}

pub fn collect_idents_stmt(stmt: &Statement, out: &mut HashSet<String>) {
    match stmt {
        Statement::Block(stmts, _) => {
            for s in stmts {
                collect_idents_stmt(s, out);
            }
        }
        Statement::Assign { lhs, rhs, .. } => {
            collect_idents_expr(lhs, out);
            collect_idents_expr(rhs, out);
        }
        Statement::If { cond, then_branch, else_branch, .. } => {
            collect_idents_expr(cond, out);
            collect_idents_stmt(then_branch, out);
            if let Some(e) = else_branch {
                collect_idents_stmt(e, out);
            }
        }
        Statement::Case { scrutinee, arms, .. } => {
            collect_idents_expr(scrutinee, out);
            for arm in arms {
                for l in &arm.labels {
                    collect_idents_expr(l, out);
                }
                collect_idents_stmt(&arm.body, out);
            }
        }
        Statement::For { init, cond, step, body, .. } => {
            collect_idents_stmt(init, out);
            collect_idents_expr(cond, out);
            collect_idents_stmt(step, out);
            collect_idents_stmt(body, out);
        }
        Statement::While { cond, body, .. } | Statement::Repeat { count: cond, body, .. } => {
            collect_idents_expr(cond, out);
            collect_idents_stmt(body, out);
        }
        Statement::Forever { body, .. } => collect_idents_stmt(body, out),
        Statement::VarDecl { decl, .. } => {
            for (_, dims, init) in &decl.names {
                for (a, b) in dims {
                    collect_idents_expr(a, out);
                    collect_idents_expr(b, out);
                }
                if let Some(e) = init {
                    collect_idents_expr(e, out);
                }
            }
        }
        Statement::Call { args, .. } => {
            for a in args {
                collect_idents_expr(a, out);
            }
        }
        Statement::Disable { .. } | Statement::Empty(_) => {}
        Statement::Return { value, .. } => {
            if let Some(v) = value {
                collect_idents_expr(v, out);
            }
        }
        Statement::Timing { delay, body, .. } => {
            if let Some(d) = delay {
                collect_idents_expr(d, out);
            }
            collect_idents_stmt(body, out);
        }
        Statement::Assertion(a) => collect_idents_expr(&a.cond, out),
    }
}

/// Collects every identifier assigned to (blocking or non-blocking) anywhere
/// inside `stmt`, keyed to the base signal name (ignoring bit/part-selects).
pub fn collect_assigned_targets(
    stmt: &Statement,
    out: &mut Vec<(String, tpt_silicon_parse::Span, bool)>,
) {
    match stmt {
        Statement::Block(stmts, _) => {
            for s in stmts {
                collect_assigned_targets(s, out);
            }
        }
        Statement::Assign { op, lhs, .. } => {
            if let Some(name) = base_ident(lhs) {
                out.push((name, lhs.span, matches!(op, AssignOp::NonBlocking)));
            }
        }
        Statement::If { then_branch, else_branch, .. } => {
            collect_assigned_targets(then_branch, out);
            if let Some(e) = else_branch {
                collect_assigned_targets(e, out);
            }
        }
        Statement::Case { arms, .. } => {
            for arm in arms {
                collect_assigned_targets(&arm.body, out);
            }
        }
        Statement::For { body, .. }
        | Statement::While { body, .. }
        | Statement::Repeat { body, .. }
        | Statement::Forever { body, .. } => {
            collect_assigned_targets(body, out);
        }
        Statement::Timing { body, .. } => collect_assigned_targets(body, out),
        _ => {}
    }
}

/// The base signal name of an lvalue expression, stripping any indexing.
pub fn base_ident(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Ident(name) => Some(name.clone()),
        ExprKind::Index { base, .. }
        | ExprKind::PartSelect { base, .. }
        | ExprKind::IndexedPartSelect { base, .. } => base_ident(base),
        ExprKind::Concat(items) => {
            // `{a, b} <= ...` has no single base; report the first for locality.
            items.first().and_then(base_ident)
        }
        _ => None,
    }
}

/// True if `stmt` (or anything nested inside it) contains a blocking `=` assignment.
pub fn contains_blocking(stmt: &Statement) -> bool {
    any_assign(stmt, AssignOp::Blocking)
}

/// True if `stmt` (or anything nested inside it) contains a non-blocking `<=` assignment.
pub fn contains_nonblocking(stmt: &Statement) -> bool {
    any_assign(stmt, AssignOp::NonBlocking)
}

fn any_assign(stmt: &Statement, want: AssignOp) -> bool {
    match stmt {
        Statement::Block(stmts, _) => stmts.iter().any(|s| any_assign(s, want)),
        Statement::Assign { op, .. } => *op == want,
        Statement::If { then_branch, else_branch, .. } => {
            any_assign(then_branch, want)
                || else_branch.as_deref().is_some_and(|e| any_assign(e, want))
        }
        Statement::Case { arms, .. } => arms.iter().any(|a| any_assign(&a.body, want)),
        Statement::For { body, .. }
        | Statement::While { body, .. }
        | Statement::Repeat { body, .. }
        | Statement::Forever { body, .. } => any_assign(body, want),
        Statement::Timing { body, .. } => any_assign(body, want),
        _ => false,
    }
}
