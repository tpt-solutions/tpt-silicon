use silica_parse::ast::*;
use std::collections::HashSet;

/// Collect all identifiers used in an expression.
pub fn collect_idents_expr(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Ident(name) => {
            out.insert(name.clone());
        }
        ExprKind::MethodCall { receiver, args, .. } => {
            collect_idents_expr(receiver, out);
            args.iter().for_each(|a| collect_idents_expr(a, out));
        }
        ExprKind::Field { receiver, .. } => collect_idents_expr(receiver, out),
        ExprKind::Call { callee, args } => {
            collect_idents_expr(callee, out);
            args.iter().for_each(|a| {
                if let CallArg::Positional(e) = a {
                    collect_idents_expr(e, out);
                }
            });
        }
        ExprKind::Generic { base, .. } => collect_idents_expr(base, out),
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_idents_expr(lhs, out);
            collect_idents_expr(rhs, out);
        }
        ExprKind::Unary { expr, .. } => collect_idents_expr(expr, out),
        ExprKind::Cast { expr, .. } => collect_idents_expr(expr, out),
        ExprKind::Index { base, index } => {
            collect_idents_expr(base, out);
            collect_idents_expr(index, out);
        }
        ExprKind::Array(elems) => elems.iter().for_each(|e| collect_idents_expr(e, out)),
        ExprKind::ArrayRepeat { value, count } => {
            collect_idents_expr(value, out);
            collect_idents_expr(count, out);
        }
        ExprKind::WhenExpr { arms, otherwise } => {
            arms.iter().for_each(|(c, v)| {
                collect_idents_expr(c, out);
                collect_idents_expr(v, out);
            });
            collect_idents_expr(otherwise, out);
        }
        ExprKind::StructLit { fields, .. } => {
            fields.iter().for_each(|(_, v)| collect_idents_expr(v, out));
        }
        _ => {}
    }
}

/// Collect all identifiers used in a statement tree.
pub fn collect_idents_stmt(s: &Stmt, out: &mut HashSet<String>) {
    match s {
        Stmt::Let { value, .. } => collect_idents_expr(value, out),
        Stmt::On { clock, body, .. } => {
            collect_idents_expr(clock, out);
            body.iter().for_each(|s| collect_idents_stmt(s, out));
        }
        Stmt::When { arms, otherwise, .. } => {
            for (cond, body) in arms {
                collect_idents_expr(cond, out);
                body.iter().for_each(|s| collect_idents_stmt(s, out));
            }
            if let Some(body) = otherwise {
                body.iter().for_each(|s| collect_idents_stmt(s, out));
            }
        }
        Stmt::Match { scrutinee, arms, .. } => {
            collect_idents_expr(scrutinee, out);
            for arm in arms {
                arm.body.iter().for_each(|s| collect_idents_stmt(s, out));
            }
        }
        Stmt::Expr { expr, .. } => collect_idents_expr(expr, out),
    }
}

/// Walk a statement tree, calling `f` on each statement.
pub fn visit_stmt_tree<'a>(s: &'a Stmt, f: &mut dyn FnMut(&'a Stmt)) {
    f(s);
    match s {
        Stmt::On { body, .. } => body.iter().for_each(|s| visit_stmt_tree(s, f)),
        Stmt::When { arms, otherwise, .. } => {
            for (_, body) in arms {
                body.iter().for_each(|s| visit_stmt_tree(s, f));
            }
            if let Some(body) = otherwise {
                body.iter().for_each(|s| visit_stmt_tree(s, f));
            }
        }
        Stmt::Match { arms, .. } => {
            for arm in arms {
                arm.body.iter().for_each(|s| visit_stmt_tree(s, f));
            }
        }
        _ => {}
    }
}

/// Walk all expressions in a statement.
pub fn visit_exprs_in_stmt(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    match s {
        Stmt::Let { value, .. } => visit_expr_tree(value, f),
        Stmt::On { clock, body, .. } => {
            visit_expr_tree(clock, f);
            body.iter().for_each(|s| visit_exprs_in_stmt(s, f));
        }
        Stmt::When { arms, otherwise, .. } => {
            for (cond, body) in arms {
                visit_expr_tree(cond, f);
                body.iter().for_each(|s| visit_exprs_in_stmt(s, f));
            }
            if let Some(body) = otherwise {
                body.iter().for_each(|s| visit_exprs_in_stmt(s, f));
            }
        }
        Stmt::Match { scrutinee, arms, .. } => {
            visit_expr_tree(scrutinee, f);
            for arm in arms {
                arm.body.iter().for_each(|s| visit_exprs_in_stmt(s, f));
            }
        }
        Stmt::Expr { expr, .. } => visit_expr_tree(expr, f),
    }
}

/// Walk an expression tree.
pub fn visit_expr_tree<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(e);
    match &e.kind {
        ExprKind::MethodCall { receiver, args, .. } => {
            visit_expr_tree(receiver, f);
            args.iter().for_each(|a| visit_expr_tree(a, f));
        }
        ExprKind::Field { receiver, .. } => visit_expr_tree(receiver, f),
        ExprKind::Call { callee, args } => {
            visit_expr_tree(callee, f);
            args.iter().for_each(|a| {
                if let CallArg::Positional(e) = a {
                    visit_expr_tree(e, f);
                }
            });
        }
        ExprKind::Generic { base, .. } => visit_expr_tree(base, f),
        ExprKind::Binary { lhs, rhs, .. } => {
            visit_expr_tree(lhs, f);
            visit_expr_tree(rhs, f);
        }
        ExprKind::Unary { expr, .. } => visit_expr_tree(expr, f),
        ExprKind::Cast { expr, .. } => visit_expr_tree(expr, f),
        ExprKind::Index { base, index } => {
            visit_expr_tree(base, f);
            visit_expr_tree(index, f);
        }
        ExprKind::Array(elems) => elems.iter().for_each(|e| visit_expr_tree(e, f)),
        ExprKind::ArrayRepeat { value, count } => {
            visit_expr_tree(value, f);
            visit_expr_tree(count, f);
        }
        ExprKind::WhenExpr { arms, otherwise } => {
            arms.iter().for_each(|(c, v)| {
                visit_expr_tree(c, f);
                visit_expr_tree(v, f);
            });
            visit_expr_tree(otherwise, f);
        }
        ExprKind::StructLit { fields, .. } => {
            fields.iter().for_each(|(_, v)| visit_expr_tree(v, f));
        }
        _ => {}
    }
}

/// Collect all variable names declared in a module (ports + let bindings).
pub fn collect_declared_names(m: &ModuleDef) -> HashSet<String> {
    let mut names = HashSet::new();
    for p in &m.ports {
        names.insert(p.name.clone());
    }
    for stmt in &m.body {
        collect_declared_names_stmt(stmt, &mut names);
    }
    names
}

fn collect_declared_names_stmt(s: &Stmt, out: &mut HashSet<String>) {
    match s {
        Stmt::Let { name, .. } => {
            out.insert(name.clone());
        }
        Stmt::On { body, .. } => body.iter().for_each(|s| collect_declared_names_stmt(s, out)),
        Stmt::When { arms, otherwise, .. } => {
            for (_, body) in arms {
                body.iter().for_each(|s| collect_declared_names_stmt(s, out));
            }
            if let Some(body) = otherwise {
                body.iter().for_each(|s| collect_declared_names_stmt(s, out));
            }
        }
        Stmt::Match { arms, .. } => {
            for arm in arms {
                arm.body.iter().for_each(|s| collect_declared_names_stmt(s, out));
            }
        }
        Stmt::Expr { .. } => {}
    }
}

/// Collect all identifiers used in a module body.
pub fn collect_used_names(m: &ModuleDef) -> HashSet<String> {
    let mut used = HashSet::new();
    for stmt in &m.body {
        collect_idents_stmt(stmt, &mut used);
    }
    used
}

/// Check if a `when` chain is exhaustive (has an `otherwise` branch).
pub fn when_is_exhaustive(stmts: &[Stmt]) -> bool {
    for s in stmts {
        if let Stmt::When { otherwise, .. } = s {
            if otherwise.is_none() {
                return false;
            }
        }
    }
    true
}
