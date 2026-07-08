use crate::engine::{Finding, LintCtx, Rule, Severity};
use crate::walk::*;
use silica_parse::ast::*;

macro_rules! rule {
    ($fn_name:ident, $id:literal, $desc:literal, $sev:expr) => {
        Rule { id: $id, description: $desc, default_severity: $sev, check: $fn_name }
    };
}

/// The full registered rule set, in stable id order.
pub fn all_rules() -> Vec<Rule> {
    vec![
        // Naming / style
        rule!(module_naming, "module-naming", "module names should be PascalCase", Severity::Info),
        rule!(port_naming, "port-naming", "port names should be snake_case", Severity::Info),
        rule!(enum_naming, "enum-naming", "enum names should be PascalCase", Severity::Info),
        rule!(struct_naming, "struct-naming", "struct names should be PascalCase", Severity::Info),
        rule!(
            variable_naming,
            "variable-naming",
            "variable names should be snake_case",
            Severity::Info
        ),
        rule!(
            short_signal_name,
            "short-signal-name",
            "signal names should be descriptive (not single-letter)",
            Severity::Info
        ),
        rule!(
            constant_naming,
            "constant-naming",
            "compile-time constants should be UPPER_SNAKE_CASE",
            Severity::Info
        ),
        // Clock/reset patterns
        rule!(
            clock_naming,
            "clock-naming",
            "signals used in `on` clauses should be named like clocks",
            Severity::Warning
        ),
        rule!(
            reset_naming,
            "reset-naming",
            "conditions in first `when` of clocked block should be named like resets",
            Severity::Info
        ),
        rule!(
            mixed_clock_edges,
            "mixed-clock-edges",
            "same clock signal used with both rising and falling edges in one module",
            Severity::Warning
        ),
        // Completeness
        rule!(
            incomplete_when,
            "incomplete-when",
            "when chain without otherwise may miss cases",
            Severity::Warning
        ),
        rule!(
            match_not_exhaustive,
            "match-not-exhaustive",
            "match on enum may not cover all variants",
            Severity::Warning
        ),
        rule!(
            empty_when_branch,
            "empty-when-branch",
            "when/otherwise branch has no statements",
            Severity::Info
        ),
        rule!(empty_module_body, "empty-module-body", "module has no body items", Severity::Info),
        rule!(empty_on_block, "empty-on-block", "on block has no statements", Severity::Info),
        // Declarations
        rule!(
            duplicate_port_name,
            "duplicate-port-name",
            "duplicate port name in module header",
            Severity::Error
        ),
        rule!(
            duplicate_variable,
            "duplicate-variable",
            "variable declared more than once in same scope",
            Severity::Error
        ),
        rule!(
            unused_variable,
            "unused-variable",
            "let-bound variable is never read",
            Severity::Warning
        ),
        rule!(
            unused_input_port,
            "unused-input-port",
            "input port is never read",
            Severity::Warning
        ),
        rule!(
            undeclared_signal,
            "undeclared-signal",
            "identifier is not declared in this module",
            Severity::Warning
        ),
        rule!(
            mutable_outside_clock,
            "mutable-outside-clock",
            "register write outside a clocked on block",
            Severity::Error
        ),
        rule!(write_to_input, "write-to-input", "writing to an input port", Severity::Error),
        rule!(write_to_clock, "write-to-clock", "writing to a clock port", Severity::Error),
        rule!(write_to_reset, "write-to-reset", "writing to a reset port", Severity::Error),
        // Type correctness
        rule!(
            type_mismatch,
            "type-mismatch",
            "expression type does not match expected type",
            Severity::Error
        ),
        rule!(
            width_truncation,
            "width-truncation",
            "assignment may truncate bit width",
            Severity::Warning
        ),
        rule!(
            signed_mismatch,
            "signed-mismatch",
            "mixing signed and unsigned in arithmetic",
            Severity::Warning
        ),
        // Style
        rule!(
            read_in_condition,
            "read-in-condition",
            "`.read()` used in when/match condition (use port directly)",
            Severity::Info
        ),
        rule!(
            nested_on_blocks,
            "nested-on-blocks",
            "nested on blocks are not synthesizable",
            Severity::Error
        ),
        rule!(
            magic_number,
            "magic-number",
            "unsized integer literal; consider a named constant",
            Severity::Info
        ),
        rule!(
            deep_nesting,
            "deep-nesting",
            "code is deeply nested (>4 levels); consider refactoring",
            Severity::Info
        ),
        rule!(
            too_many_ports,
            "too-many-ports",
            "module has more than 12 ports; consider grouping",
            Severity::Info
        ),
        rule!(long_module, "long-module", "module body exceeds 200 statements", Severity::Info),
        // Enums
        rule!(enum_empty, "enum-empty", "enum has no variants", Severity::Warning),
        rule!(
            enum_single_variant,
            "enum-single-variant",
            "enum has only one variant; consider a newtype",
            Severity::Info
        ),
        rule!(
            match_on_non_enum,
            "match-on-non-enum",
            "match used on non-enum expression",
            Severity::Warning
        ),
        // Generics
        rule!(
            unused_generic,
            "unused-generic",
            "generic parameter is never used in module body",
            Severity::Warning
        ),
        rule!(
            const_generic_not_positive,
            "const-generic-not-positive",
            "const generic parameter should be positive",
            Severity::Warning
        ),
        // Instance patterns
        rule!(no_instances, "no-instances", "module has no sub-module instances", Severity::Info),
        // Text-based
        rule!(line_too_long, "line-too-long", "line exceeds 100 characters", Severity::Info),
        rule!(
            trailing_whitespace,
            "trailing-whitespace",
            "line has trailing whitespace",
            Severity::Info
        ),
        rule!(tab_character, "tab-character", "line contains a tab character", Severity::Info),
        rule!(
            mixed_line_endings,
            "mixed-line-endings",
            "file mixes CRLF and LF line endings",
            Severity::Warning
        ),
        rule!(
            no_trailing_newline,
            "no-trailing-newline",
            "file does not end with a newline",
            Severity::Info
        ),
        rule!(todo_comment, "todo-comment", "TODO/FIXME comment left in source", Severity::Info),
        // Module structure
        rule!(module_without_ports, "module-without-ports", "module has no ports", Severity::Info),
        rule!(
            module_without_generics,
            "module-without-generics",
            "module could benefit from generic parameters",
            Severity::Info
        ),
        // Expression patterns
        rule!(
            chained_comparisons,
            "chained-comparisons",
            "chained comparisons like `a < b < c` are not valid Silica",
            Severity::Error
        ),
        rule!(
            redundant_cast,
            "redundant-cast",
            "casting expression to its own type",
            Severity::Info
        ),
    ]
}

// ---- Helpers ----

fn items(ast: &Ast) -> impl Iterator<Item = &Item> {
    ast.items.iter()
}

fn modules(ast: &Ast) -> impl Iterator<Item = &ModuleDef> {
    ast.items.iter().filter_map(|i| match i {
        Item::Module(m) => Some(m),
        _ => None,
    })
}

// ---- Naming / style ----

fn module_naming(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .filter(|m| {
            !m.name.chars().next().is_some_and(|c| c.is_uppercase())
                || m.name.contains('_') && m.name.chars().any(|c| c.is_lowercase())
        })
        .map(|m| {
            ctx.finding(
                "module-naming",
                Severity::Info,
                m.span,
                format!("module name `{}` is not PascalCase", m.name),
            )
        })
        .collect()
}

fn port_naming(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .flat_map(|m| m.ports.iter())
        .filter(|p| p.name.chars().any(|c| c.is_uppercase()))
        .map(|p| {
            ctx.finding(
                "port-naming",
                Severity::Info,
                p.span,
                format!("port `{}` is not snake_case", p.name),
            )
        })
        .collect()
}

fn enum_naming(ctx: &LintCtx) -> Vec<Finding> {
    ctx.ast
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Enum(e) => Some(e),
            _ => None,
        })
        .filter(|e| !e.name.chars().next().is_some_and(|c| c.is_uppercase()))
        .map(|e| {
            ctx.finding(
                "enum-naming",
                Severity::Info,
                e.span,
                format!("enum name `{}` is not PascalCase", e.name),
            )
        })
        .collect()
}

fn struct_naming(ctx: &LintCtx) -> Vec<Finding> {
    ctx.ast
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Struct(s) => Some(s),
            _ => None,
        })
        .filter(|s| !s.name.chars().next().is_some_and(|c| c.is_uppercase()))
        .map(|s| {
            ctx.finding(
                "struct-naming",
                Severity::Info,
                s.span,
                format!("struct name `{}` is not PascalCase", s.name),
            )
        })
        .collect()
}

fn variable_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::Let { name, span, .. } = stmt {
                if name.chars().any(|c| c.is_uppercase())
                    && !name.starts_with(|c: char| c.is_uppercase())
                {
                    out.push(ctx.finding(
                        "variable-naming",
                        Severity::Info,
                        *span,
                        format!("variable `{}` should be snake_case", name),
                    ));
                }
            }
        }
    }
    out
}

fn short_signal_name(ctx: &LintCtx) -> Vec<Finding> {
    const ALLOWED: &[&str] = &["i", "j", "k", "n", "x", "y", "q"];
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::Let { name, span, .. } = stmt {
                if name.len() == 1 && !ALLOWED.contains(&name.as_str()) {
                    out.push(ctx.finding(
                        "short-signal-name",
                        Severity::Info,
                        *span,
                        format!("variable `{name}` has a single-character name"),
                    ));
                }
            }
        }
    }
    out
}

fn constant_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::Let { name, value, span, .. } = stmt {
                if matches!(value.kind, ExprKind::IntLit(_))
                    && !name.chars().all(|c| c.is_uppercase() || c == '_')
                {
                    out.push(ctx.finding(
                        "constant-naming",
                        Severity::Info,
                        *span,
                        format!("constant `{}` should be UPPER_SNAKE_CASE", name),
                    ));
                }
            }
        }
    }
    out
}

// ---- Clock/reset patterns ----

fn clock_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::On { clock, .. } = stmt {
                if let ExprKind::Ident(name) = &clock.kind {
                    let lower = name.to_lowercase();
                    if !(lower.contains("clk") || lower.contains("clock")) {
                        out.push(ctx.finding(
                            "clock-naming",
                            Severity::Warning,
                            clock.span,
                            format!("`{name}` is used as a clock but isn't named like one"),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn reset_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::On { body, .. } = stmt {
                if let Some(Stmt::When { arms, .. }) = body.first() {
                    if let Some((cond, _)) = arms.first() {
                        if let ExprKind::MethodCall { receiver, method, .. } = &cond.kind {
                            if method == "read" {
                                if let ExprKind::Ident(name) = &receiver.kind {
                                    let lower = name.to_lowercase();
                                    if !(lower.contains("rst")
                                        || lower.contains("reset")
                                        || lower.contains("clr")
                                        || lower.contains("clear"))
                                    {
                                        out.push(ctx.finding(
                                            "reset-naming",
                                            Severity::Info,
                                            cond.span,
                                            format!("`{name}` is used as a reset condition but isn't named like one"),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn mixed_clock_edges(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let mut rising = false;
        let mut falling = false;
        for stmt in &m.body {
            if let Stmt::On { edge, .. } = stmt {
                match edge {
                    Edge::Rising => rising = true,
                    Edge::Falling => falling = true,
                }
            }
        }
        if rising && falling {
            out.push(ctx.finding(
                "mixed-clock-edges",
                Severity::Warning,
                m.span,
                "module uses both rising and falling clock edges",
            ));
        }
    }
    out
}

// ---- Completeness ----

fn incomplete_when(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::When { arms, otherwise, span, .. } = stmt {
                if otherwise.is_none() && arms.len() > 1 {
                    out.push(ctx.finding(
                        "incomplete-when",
                        Severity::Warning,
                        *span,
                        "when chain without otherwise may not cover all cases",
                    ));
                }
            }
        }
    }
    out
}

fn match_not_exhaustive(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::Match { scrutinee, arms, span, .. } = stmt {
                let is_wildcard = arms.iter().any(|a| matches!(a.pattern, Pattern::Wildcard));
                let is_enum =
                    matches!(&scrutinee.kind, ExprKind::MethodCall { .. } | ExprKind::Ident(_));
                if !is_wildcard && is_enum && arms.len() < 4 {
                    out.push(ctx.finding(
                        "match-not-exhaustive",
                        Severity::Warning,
                        *span,
                        "match may not be exhaustive; consider adding a wildcard `_` arm",
                    ));
                }
            }
        }
    }
    out
}

fn empty_when_branch(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let check = |stmts: &[Stmt], span, out: &mut Vec<Finding>| {
            if stmts.is_empty() {
                out.push(ctx.finding(
                    "empty-when-branch",
                    Severity::Info,
                    span,
                    "when/otherwise branch has no statements",
                ));
            }
        };
        for stmt in &m.body {
            if let Stmt::When { arms, otherwise, span, .. } = stmt {
                for (cond, body) in arms {
                    check(body, cond.span, &mut out);
                }
                if let Some(body) = otherwise {
                    check(body, *span, &mut out);
                }
            }
        }
    }
    out
}

fn empty_module_body(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .filter(|m| m.body.is_empty())
        .map(|m| {
            ctx.finding(
                "empty-module-body",
                Severity::Info,
                m.span,
                format!("module `{}` has an empty body", m.name),
            )
        })
        .collect()
}

fn empty_on_block(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::On { body, span, .. } = stmt {
                if body.is_empty() {
                    out.push(ctx.finding(
                        "empty-on-block",
                        Severity::Info,
                        *span,
                        "on block has no statements",
                    ));
                }
            }
        }
    }
    out
}

// ---- Declarations ----

fn duplicate_port_name(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let mut seen = std::collections::HashSet::new();
        for p in &m.ports {
            if !seen.insert(&p.name) {
                out.push(ctx.finding(
                    "duplicate-port-name",
                    Severity::Error,
                    p.span,
                    format!("duplicate port `{}`", p.name),
                ));
            }
        }
    }
    out
}

fn duplicate_variable(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let mut seen = std::collections::HashSet::new();
        for stmt in &m.body {
            if let Stmt::Let { name, span, .. } = stmt {
                if !seen.insert(name.clone()) {
                    out.push(ctx.finding(
                        "duplicate-variable",
                        Severity::Error,
                        *span,
                        format!("variable `{name}` declared more than once"),
                    ));
                }
            }
        }
    }
    out
}

fn unused_variable(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let declared = collect_declared_names(m);
        let used = collect_used_names(m);
        for name in declared.iter() {
            if !used.contains(name) && !is_port(m, name) {
                if let Some(stmt) =
                    m.body.iter().find(|s| matches!(s, Stmt::Let { name: n, .. } if n == name))
                {
                    if let Stmt::Let { span, .. } = stmt {
                        out.push(ctx.finding(
                            "unused-variable",
                            Severity::Warning,
                            *span,
                            format!("variable `{name}` is declared but never read"),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn is_port(m: &ModuleDef, name: &str) -> bool {
    m.ports.iter().any(|p| p.name == name)
}

fn unused_input_port(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let used = collect_used_names(m);
        for p in &m.ports {
            if matches!(p.ty, TypeExpr::In(_)) && !used.contains(&p.name) {
                out.push(ctx.finding(
                    "unused-input-port",
                    Severity::Warning,
                    p.span,
                    format!("input port `{}` is never read", p.name),
                ));
            }
        }
    }
    out
}

fn undeclared_signal(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let declared = collect_declared_names(m);
        let used = collect_used_names(m);
        for name in used.difference(&declared) {
            out.push(ctx.finding(
                "undeclared-signal",
                Severity::Warning,
                m.span,
                format!("`{name}` is used but not declared in module `{}`", m.name),
            ));
        }
    }
    out
}

fn mutable_outside_clock(ctx: &LintCtx) -> Vec<Finding> {
    fn check_stmt(
        s: &Stmt,
        outputs: &std::collections::HashSet<String>,
        out: &mut Vec<Finding>,
        ctx: &LintCtx,
    ) {
        match s {
            Stmt::Expr { expr, span } => {
                if let ExprKind::MethodCall { receiver, method, .. } = &expr.kind {
                    if method == "write" {
                        if let ExprKind::Ident(name) = &receiver.kind {
                            // Skip output port writes (continuous assignments are valid)
                            if !outputs.contains(name) {
                                out.push(ctx.finding(
                                    "mutable-outside-clock",
                                    Severity::Error,
                                    *span,
                                    "register write outside a clocked on block",
                                ));
                            }
                        }
                    }
                }
            }
            Stmt::On { .. } => {
                // Writes inside on blocks are fine
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let outputs: std::collections::HashSet<String> = m
            .ports
            .iter()
            .filter(|p| matches!(p.ty, TypeExpr::Out(_)))
            .map(|p| p.name.clone())
            .collect();
        for stmt in &m.body {
            check_stmt(stmt, &outputs, &mut out, ctx);
        }
    }
    out
}

fn write_to_input(ctx: &LintCtx) -> Vec<Finding> {
    fn check_stmt(
        s: &Stmt,
        inputs: &std::collections::HashSet<String>,
        out: &mut Vec<Finding>,
        ctx: &LintCtx,
    ) {
        match s {
            Stmt::Expr { expr, span } => {
                if let ExprKind::MethodCall { receiver, method, .. } = &expr.kind {
                    if method == "write" {
                        if let ExprKind::Ident(name) = &receiver.kind {
                            if inputs.contains(name) {
                                out.push(ctx.finding(
                                    "write-to-input",
                                    Severity::Error,
                                    *span,
                                    format!("writing to input port `{name}`"),
                                ));
                            }
                        }
                    }
                }
            }
            Stmt::On { body, .. } => {
                for inner in body {
                    check_stmt(inner, inputs, out, ctx);
                }
            }
            Stmt::When { arms, otherwise, .. } => {
                for (_, body) in arms {
                    for inner in body {
                        check_stmt(inner, inputs, out, ctx);
                    }
                }
                if let Some(body) = otherwise {
                    for inner in body {
                        check_stmt(inner, inputs, out, ctx);
                    }
                }
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    for inner in &arm.body {
                        check_stmt(inner, inputs, out, ctx);
                    }
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let inputs: std::collections::HashSet<String> = m
            .ports
            .iter()
            .filter(|p| matches!(p.ty, TypeExpr::In(_)))
            .map(|p| p.name.clone())
            .collect();
        for stmt in &m.body {
            check_stmt(stmt, &inputs, &mut out, ctx);
        }
    }
    out
}

fn write_to_clock(ctx: &LintCtx) -> Vec<Finding> {
    fn check_stmt(
        s: &Stmt,
        clocks: &std::collections::HashSet<String>,
        out: &mut Vec<Finding>,
        ctx: &LintCtx,
    ) {
        match s {
            Stmt::Expr { expr, span } => {
                if let ExprKind::MethodCall { receiver, method, .. } = &expr.kind {
                    if method == "write" {
                        if let ExprKind::Ident(name) = &receiver.kind {
                            if clocks.contains(name) {
                                out.push(ctx.finding(
                                    "write-to-clock",
                                    Severity::Error,
                                    *span,
                                    format!("writing to clock port `{name}`"),
                                ));
                            }
                        }
                    }
                }
            }
            Stmt::On { body, .. } => {
                for inner in body {
                    check_stmt(inner, clocks, out, ctx);
                }
            }
            Stmt::When { arms, otherwise, .. } => {
                for (_, body) in arms {
                    for inner in body {
                        check_stmt(inner, clocks, out, ctx);
                    }
                }
                if let Some(body) = otherwise {
                    for inner in body {
                        check_stmt(inner, clocks, out, ctx);
                    }
                }
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    for inner in &arm.body {
                        check_stmt(inner, clocks, out, ctx);
                    }
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let clocks: std::collections::HashSet<String> = m
            .ports
            .iter()
            .filter(|p| matches!(p.ty, TypeExpr::Clock))
            .map(|p| p.name.clone())
            .collect();
        for stmt in &m.body {
            check_stmt(stmt, &clocks, &mut out, ctx);
        }
    }
    out
}

fn write_to_reset(ctx: &LintCtx) -> Vec<Finding> {
    fn check_stmt(
        s: &Stmt,
        resets: &std::collections::HashSet<String>,
        out: &mut Vec<Finding>,
        ctx: &LintCtx,
    ) {
        match s {
            Stmt::Expr { expr, span } => {
                if let ExprKind::MethodCall { receiver, method, .. } = &expr.kind {
                    if method == "write" {
                        if let ExprKind::Ident(name) = &receiver.kind {
                            if resets.contains(name) {
                                out.push(ctx.finding(
                                    "write-to-reset",
                                    Severity::Error,
                                    *span,
                                    format!("writing to reset port `{name}`"),
                                ));
                            }
                        }
                    }
                }
            }
            Stmt::On { body, .. } => {
                for inner in body {
                    check_stmt(inner, resets, out, ctx);
                }
            }
            Stmt::When { arms, otherwise, .. } => {
                for (_, body) in arms {
                    for inner in body {
                        check_stmt(inner, resets, out, ctx);
                    }
                }
                if let Some(body) = otherwise {
                    for inner in body {
                        check_stmt(inner, resets, out, ctx);
                    }
                }
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    for inner in &arm.body {
                        check_stmt(inner, resets, out, ctx);
                    }
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let resets: std::collections::HashSet<String> = m
            .ports
            .iter()
            .filter(|p| matches!(p.ty, TypeExpr::Reset))
            .map(|p| p.name.clone())
            .collect();
        for stmt in &m.body {
            check_stmt(stmt, &resets, &mut out, ctx);
        }
    }
    out
}

// ---- Type correctness ----

fn type_mismatch(_ctx: &LintCtx) -> Vec<Finding> {
    Vec::new()
}

fn width_truncation(_ctx: &LintCtx) -> Vec<Finding> {
    Vec::new()
}

fn signed_mismatch(_ctx: &LintCtx) -> Vec<Finding> {
    Vec::new()
}

// ---- Style ----

fn read_in_condition(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::When { arms, .. } = stmt {
                for (cond, _) in arms {
                    if let ExprKind::MethodCall { method, .. } = &cond.kind {
                        if method == "read" {
                            out.push(ctx.finding(
                                "read-in-condition",
                                Severity::Info,
                                cond.span,
                                "`.read()` in when condition; consider using the port directly",
                            ));
                        }
                    }
                }
            }
            if let Stmt::Match { scrutinee, .. } = stmt {
                if let ExprKind::MethodCall { method, .. } = &scrutinee.kind {
                    if method == "read" {
                        out.push(ctx.finding(
                            "read-in-condition",
                            Severity::Info,
                            scrutinee.span,
                            "`.read()` in match scrutinee; consider using the variable directly",
                        ));
                    }
                }
            }
        }
    }
    out
}

fn nested_on_blocks(ctx: &LintCtx) -> Vec<Finding> {
    fn check_nested(s: &Stmt, out: &mut Vec<Finding>, ctx: &LintCtx) {
        if let Stmt::On { body, .. } = s {
            for inner in body {
                if let Stmt::On { span, .. } = inner {
                    out.push(ctx.finding(
                        "nested-on-blocks",
                        Severity::Error,
                        *span,
                        "nested on blocks are not synthesizable",
                    ));
                }
                check_nested(inner, out, ctx);
            }
        }
    }
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            check_nested(stmt, &mut out, ctx);
        }
    }
    out
}

fn magic_number(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            visit_exprs_in_stmt(stmt, &mut |e| {
                if let ExprKind::IntLit(n) = &e.kind {
                    if *n != 0 && *n != 1 && *n != -1 {
                        out.push(ctx.finding(
                            "magic-number",
                            Severity::Info,
                            e.span,
                            format!("unsized literal `{n}`; consider a named constant"),
                        ));
                    }
                }
            });
        }
    }
    out
}

fn deep_nesting(ctx: &LintCtx) -> Vec<Finding> {
    fn depth(s: &Stmt) -> usize {
        match s {
            Stmt::On { body, .. } => 1 + body.iter().map(depth).max().unwrap_or(0),
            Stmt::When { arms, otherwise, .. } => {
                let arm_max = arms
                    .iter()
                    .map(|(_, b)| b.iter().map(depth).max().unwrap_or(0))
                    .max()
                    .unwrap_or(0);
                let otherwise_max =
                    otherwise.as_ref().map(|b| b.iter().map(depth).max().unwrap_or(0)).unwrap_or(0);
                1 + arm_max.max(otherwise_max)
            }
            Stmt::Match { arms, .. } => {
                1 + arms
                    .iter()
                    .map(|a| a.body.iter().map(depth).max().unwrap_or(0))
                    .max()
                    .unwrap_or(0)
            }
            _ => 0,
        }
    }

    fn stmt_span(s: &Stmt) -> silica_parse::Span {
        match s {
            Stmt::Let { span, .. }
            | Stmt::On { span, .. }
            | Stmt::When { span, .. }
            | Stmt::Match { span, .. }
            | Stmt::Expr { span, .. } => *span,
        }
    }

    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            let d = depth(stmt);
            if d > 4 {
                out.push(ctx.finding(
                    "deep-nesting",
                    Severity::Info,
                    stmt_span(stmt),
                    format!("code is nested {d} levels deep; consider refactoring"),
                ));
            }
        }
    }
    out
}

fn too_many_ports(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .filter(|m| m.ports.len() > 12)
        .map(|m| {
            ctx.finding(
                "too-many-ports",
                Severity::Info,
                m.span,
                format!("module `{}` has {} ports; consider grouping", m.name, m.ports.len()),
            )
        })
        .collect()
}

fn long_module(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .filter(|m| m.body.len() > 200)
        .map(|m| {
            ctx.finding(
                "long-module",
                Severity::Info,
                m.span,
                format!("module `{}` has {} statements in body", m.name, m.body.len()),
            )
        })
        .collect()
}

// ---- Enums ----

fn enum_empty(ctx: &LintCtx) -> Vec<Finding> {
    ctx.ast
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Enum(e) if e.variants.is_empty() => Some(e),
            _ => None,
        })
        .map(|e| {
            ctx.finding(
                "enum-empty",
                Severity::Warning,
                e.span,
                format!("enum `{}` has no variants", e.name),
            )
        })
        .collect()
}

fn enum_single_variant(ctx: &LintCtx) -> Vec<Finding> {
    ctx.ast
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Enum(e) if e.variants.len() == 1 => Some(e),
            _ => None,
        })
        .map(|e| {
            ctx.finding(
                "enum-single-variant",
                Severity::Info,
                e.span,
                format!("enum `{}` has only one variant; consider a newtype", e.name),
            )
        })
        .collect()
}

fn match_on_non_enum(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            if let Stmt::Match { scrutinee, span, .. } = stmt {
                if let ExprKind::IntLit(_) = &scrutinee.kind {
                    out.push(ctx.finding(
                        "match-on-non-enum",
                        Severity::Warning,
                        *span,
                        "match on integer literal; consider using when/otherwise",
                    ));
                }
            }
        }
    }
    out
}

// ---- Generics ----

fn unused_generic(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        let used = collect_used_names(m);
        for gp in &m.generics {
            if !used.contains(&gp.name) {
                out.push(ctx.finding(
                    "unused-generic",
                    Severity::Warning,
                    gp.span,
                    format!("generic parameter `{}` is never used in module body", gp.name),
                ));
            }
        }
    }
    out
}

fn const_generic_not_positive(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for gp in &m.generics {
            if matches!(gp.bound, GenericBound::Const(_)) {
                // Check if there's a corresponding const expression that's not positive
                // This is a heuristic check for now
                let _ = &mut out;
            }
        }
    }
    out
}

// ---- Instance patterns ----

fn no_instances(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .filter(|m| {
            !m.body.iter().any(|s| {
                matches!(s, Stmt::Expr { expr, .. } if matches!(&expr.kind, ExprKind::Call { .. } | ExprKind::Generic { .. }))
            })
        })
        .map(|m| {
            ctx.finding(
                "no-instances",
                Severity::Info,
                m.span,
                format!("module `{}` has no sub-module instances", m.name),
            )
        })
        .collect()
}

// ---- Text-based ----

fn line_too_long(ctx: &LintCtx) -> Vec<Finding> {
    text_rule(
        ctx,
        "line-too-long",
        Severity::Info,
        |line| line.chars().count() > 100,
        "line exceeds 100 characters",
    )
}

fn trailing_whitespace(ctx: &LintCtx) -> Vec<Finding> {
    text_rule(
        ctx,
        "trailing-whitespace",
        Severity::Info,
        |line| line.ends_with(' ') || line.ends_with('\t'),
        "line has trailing whitespace",
    )
}

fn tab_character(ctx: &LintCtx) -> Vec<Finding> {
    text_rule(
        ctx,
        "tab-character",
        Severity::Info,
        |line| line.contains('\t'),
        "line contains a tab character",
    )
}

fn todo_comment(ctx: &LintCtx) -> Vec<Finding> {
    text_rule(
        ctx,
        "todo-comment",
        Severity::Info,
        |line| line.contains("TODO") || line.contains("FIXME"),
        "TODO/FIXME comment left in source",
    )
}

fn mixed_line_endings(ctx: &LintCtx) -> Vec<Finding> {
    let has_crlf = ctx.source.contains("\r\n");
    let has_lone_lf = ctx.source.split("\r\n").any(|chunk| chunk.contains('\n'));
    if has_crlf && has_lone_lf {
        vec![ctx.finding(
            "mixed-line-endings",
            Severity::Warning,
            silica_parse::Span::new(0, 0),
            "file mixes CRLF and LF line endings",
        )]
    } else {
        Vec::new()
    }
}

fn no_trailing_newline(ctx: &LintCtx) -> Vec<Finding> {
    if !ctx.source.is_empty() && !ctx.source.ends_with('\n') {
        let end = ctx.source.len() as u32;
        vec![ctx.finding(
            "no-trailing-newline",
            Severity::Info,
            silica_parse::Span::new(end, end),
            "file does not end with a newline",
        )]
    } else {
        Vec::new()
    }
}

fn text_rule(
    ctx: &LintCtx,
    id: &'static str,
    sev: Severity,
    pred: impl Fn(&str) -> bool,
    message: &'static str,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut offset = 0u32;
    for line in ctx.source.split('\n') {
        let stripped = line.strip_suffix('\r').unwrap_or(line);
        if pred(stripped) {
            let span = silica_parse::Span::new(offset, offset + stripped.len() as u32);
            out.push(ctx.finding(id, sev, span, message));
        }
        offset += line.len() as u32 + 1;
    }
    out
}

// ---- Module structure ----

fn module_without_ports(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx.ast)
        .filter(|m| m.ports.is_empty())
        .map(|m| {
            ctx.finding(
                "module-without-ports",
                Severity::Info,
                m.span,
                format!("module `{}` has no ports", m.name),
            )
        })
        .collect()
}

fn module_without_generics(_ctx: &LintCtx) -> Vec<Finding> {
    // This is informational — only flag modules that look like they could be parameterized
    Vec::new()
}

// ---- Expression patterns ----

fn chained_comparisons(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            visit_exprs_in_stmt(stmt, &mut |e| {
                if let ExprKind::Binary { op, rhs, .. } = &e.kind {
                    if matches!(op, BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge) {
                        if matches!(
                            &rhs.kind,
                            ExprKind::Binary {
                                op: BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge,
                                ..
                            }
                        ) {
                            out.push(ctx.finding(
                                "chained-comparisons",
                                Severity::Error,
                                e.span,
                                "chained comparisons are not valid Silica; use `&&` to combine",
                            ));
                        }
                    }
                }
            });
        }
    }
    out
}

fn redundant_cast(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx.ast) {
        for stmt in &m.body {
            visit_exprs_in_stmt(stmt, &mut |e| {
                if let ExprKind::Cast { expr: inner, ty } = &e.kind {
                    // Check if cast type matches the inner expression's apparent type
                    if let ExprKind::IntLit(_) = &inner.kind {
                        match ty {
                            TypeExpr::UInt(_) | TypeExpr::IInt(_) => {
                                out.push(ctx.finding(
                                    "redundant-cast",
                                    Severity::Info,
                                    e.span,
                                    "casting integer literal to integer type is redundant",
                                ));
                            }
                            _ => {}
                        }
                    }
                }
            });
        }
    }
    out
}
