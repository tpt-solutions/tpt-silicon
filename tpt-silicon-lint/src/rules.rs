use crate::engine::{Finding, Fix, LintCtx, Rule, Severity};
use crate::walk::*;
use std::collections::{HashMap, HashSet};
use tpt_silicon_parse::ast::*;

macro_rules! rule {
    ($fn_name:ident, $id:literal, $desc:literal, $sev:expr) => {
        Rule { id: $id, description: $desc, default_severity: $sev, check: $fn_name, fix: None }
    };
    ($fn_name:ident, $id:literal, $desc:literal, $sev:expr, fix: $fix_fn:ident) => {
        Rule {
            id: $id,
            description: $desc,
            default_severity: $sev,
            check: $fn_name,
            fix: Some($fix_fn),
        }
    };
}

/// The full registered rule set, in stable id order.
pub fn all_rules() -> Vec<Rule> {
    vec![
        rule!(
            module_naming,
            "module-naming",
            "module names should be PascalCase or snake_case, not mixed",
            Severity::Info
        ),
        rule!(
            port_naming,
            "port-naming",
            "port names should not contain uppercase letters",
            Severity::Info
        ),
        rule!(
            parameter_uppercase,
            "parameter-uppercase",
            "parameters should be UPPER_SNAKE_CASE",
            Severity::Info
        ),
        rule!(
            instance_naming,
            "instance-naming",
            "instance names should start with `u_` or `i_`",
            Severity::Info
        ),
        rule!(
            short_signal_name,
            "short-signal-name",
            "signal names should be more descriptive than a single letter",
            Severity::Info
        ),
        rule!(
            clock_naming,
            "clock-naming",
            "signals used with posedge/negedge should be named like a clock",
            Severity::Warning
        ),
        rule!(
            missing_default_case,
            "missing-default-case",
            "case statement has no default arm",
            Severity::Warning
        ),
        rule!(
            casex_discouraged,
            "casex-discouraged",
            "casex can match X/Z ambiguously; prefer casez or case",
            Severity::Warning
        ),
        rule!(
            blocking_in_always_ff,
            "blocking-in-always-ff",
            "always_ff block uses blocking assignment",
            Severity::Error
        ),
        rule!(
            nonblocking_in_comb,
            "nonblocking-in-comb",
            "combinational block uses non-blocking assignment",
            Severity::Error
        ),
        rule!(
            mixed_assignment_styles,
            "mixed-assignment-styles",
            "always block mixes blocking and non-blocking assignments",
            Severity::Error
        ),
        rule!(
            incomplete_if_in_comb,
            "incomplete-if-in-comb",
            "if without else in combinational block may infer a latch",
            Severity::Warning
        ),
        rule!(
            incomplete_case_in_comb,
            "incomplete-case-in-comb",
            "case without default in combinational block may infer a latch",
            Severity::Warning
        ),
        rule!(empty_module_body, "empty-module-body", "module has no body items", Severity::Info, fix: fix_empty_module_body),
        rule!(
            duplicate_port_name,
            "duplicate-port-name",
            "duplicate port name in module header",
            Severity::Error,
            fix: fix_duplicate_port_name
        ),
        rule!(
            duplicate_parameter_name,
            "duplicate-parameter-name",
            "duplicate parameter name",
            Severity::Error
        ),
        rule!(
            duplicate_net_declaration,
            "duplicate-net-declaration",
            "signal declared more than once",
            Severity::Error
        ),
        rule!(
            unused_parameter,
            "unused-parameter",
            "parameter is never referenced",
            Severity::Info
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
            "identifier is not declared anywhere in this module",
            Severity::Warning
        ),
        rule!(
            empty_sensitivity_list,
            "empty-sensitivity-list",
            "always block has an empty explicit sensitivity list",
            Severity::Error
        ),
        rule!(
            prefer_always_comb,
            "prefer-always-comb",
            "`always @*` can be written as `always_comb`",
            Severity::Info
        ),
        rule!(
            prefer_always_ff,
            "prefer-always-ff",
            "clocked `always @(posedge ...)` can be written as `always_ff`",
            Severity::Info
        ),
        rule!(
            sensitivity_mixes_edge_and_level,
            "sensitivity-mixes-edge-and-level",
            "sensitivity list mixes edge-triggered and level-triggered items",
            Severity::Warning
        ),
        rule!(
            multiple_drivers,
            "multiple-drivers",
            "signal is driven by more than one continuous assignment",
            Severity::Error
        ),
        rule!(
            reg_driven_by_assign,
            "reg-driven-by-assign",
            "reg-typed signal is driven by a continuous assign",
            Severity::Error
        ),
        rule!(
            wire_driven_in_always,
            "wire-driven-in-always",
            "wire-typed signal is assigned inside a procedural block",
            Severity::Error
        ),
        rule!(
            initial_block_present,
            "initial-block-present",
            "initial blocks are typically not synthesizable",
            Severity::Info
        ),
        rule!(
            function_missing_return_assignment,
            "function-missing-return-assignment",
            "function body never assigns its own name",
            Severity::Warning
        ),
        rule!(
            unsafe_x_comparison,
            "unsafe-x-comparison",
            "use of == / != against a literal containing x/z bits",
            Severity::Warning
        ),
        rule!(
            case_equality_used,
            "case-equality-used",
            "=== / !== are simulation-only operators, not synthesizable",
            Severity::Info
        ),
        rule!(
            magic_number,
            "magic-number",
            "unsized decimal literal in procedural code; consider a named parameter",
            Severity::Info
        ),
        rule!(line_too_long, "line-too-long", "line exceeds 100 characters", Severity::Info),
        rule!(
            trailing_whitespace,
            "trailing-whitespace",
            "line has trailing whitespace",
            Severity::Info,
            fix: fix_trailing_whitespace
        ),
        rule!(tab_character, "tab-character", "line contains a tab character", Severity::Info, fix: fix_tab_character),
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
        rule!(
            synthesis_pragma,
            "synthesis-pragma",
            "full_case/parallel_case pragmas can hide real bugs",
            Severity::Warning
        ),
        rule!(
            generate_block_missing_label,
            "generate-block-missing-label",
            "generate for-loop block has no `: label`",
            Severity::Info
        ),
        rule!(
            instance_missing_connections,
            "instance-missing-connections",
            "module instance has no port connections",
            Severity::Warning
        ),
        rule!(
            positional_port_connections,
            "positional-port-connections",
            "instance uses positional port connections; prefer named `.port(signal)`",
            Severity::Info
        ),
        rule!(
            positional_parameter_overrides,
            "positional-parameter-overrides",
            "instance uses positional parameter overrides; prefer named `.PARAM(value)`",
            Severity::Info
        ),
        rule!(
            contradictory_edges,
            "contradictory-edges",
            "sensitivity list has both posedge and negedge of the same signal",
            Severity::Error
        ),
        rule!(
            empty_generate_body,
            "empty-generate-body",
            "generate if/for block has no items",
            Severity::Info
        ),
        rule!(
            assign_to_input_port,
            "assign-to-input-port",
            "input port is driven from inside its own module",
            Severity::Error
        ),
        rule!(
            empty_if_branch,
            "empty-if-branch",
            "if branch is an empty statement",
            Severity::Info
        ),
        rule!(
            reset_naming,
            "reset-naming",
            "signal qualified by `if (rst)`-style condition should be named like a reset",
            Severity::Info
        ),
        rule!(
            interface_without_modport,
            "interface-without-modport",
            "interface declares no modports",
            Severity::Info
        ),
        rule!(
            class_without_methods,
            "class-without-methods",
            "class has fields but no methods",
            Severity::Info
        ),
    ]
}

fn modules<'a>(ctx: &'a LintCtx<'a>) -> impl Iterator<Item = &'a Module> {
    ctx.file.items.iter().filter_map(|i| match i {
        Item::Module(m) => Some(m),
        _ => None,
    })
}

// ---- Naming / style (AST) ----

fn module_naming(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx)
        .filter(|m| {
            !m.name.chars().next().is_some_and(|c| c.is_alphabetic()) || m.name.contains("__")
        })
        .map(|m| {
            ctx.finding(
                "module-naming",
                Severity::Info,
                m.span,
                format!("module name `{}` is unconventional", m.name),
            )
        })
        .collect()
}

fn port_naming(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx)
        .flat_map(|m| m.ports.iter())
        .filter(|p| p.name.chars().any(|c| c.is_uppercase()))
        .map(|p| {
            ctx.finding(
                "port-naming",
                Severity::Info,
                p.span,
                format!("port `{}` contains uppercase letters", p.name),
            )
        })
        .collect()
}

fn parameter_uppercase(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx)
        .flat_map(|m| {
            m.params.iter().chain(m.items.iter().filter_map(|i| match i {
                ModuleItem::Param(p) => Some(p),
                _ => None,
            }))
        })
        .filter(|p| p.name.chars().any(|c| c.is_lowercase()))
        .map(|p| {
            ctx.finding(
                "parameter-uppercase",
                Severity::Info,
                p.span,
                format!("parameter `{}` should be UPPER_SNAKE_CASE", p.name),
            )
        })
        .collect()
}

fn instance_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::Instance(inst) = item {
                for ii in &inst.instances {
                    if !(ii.instance_name.starts_with("u_") || ii.instance_name.starts_with("i_")) {
                        out.push(ctx.finding(
                            "instance-naming",
                            Severity::Info,
                            ii.span,
                            format!(
                                "instance `{}` does not start with `u_`/`i_`",
                                ii.instance_name
                            ),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn short_signal_name(ctx: &LintCtx) -> Vec<Finding> {
    const ALLOWED: &[&str] = &["i", "j", "k", "n", "x", "y", "q"];
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::NetDecl(decl) = item {
                for (name, _, _) in &decl.names {
                    if name.len() == 1 && !ALLOWED.contains(&name.as_str()) {
                        out.push(ctx.finding(
                            "short-signal-name",
                            Severity::Info,
                            decl.span,
                            format!("signal `{name}` has a single-character name"),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn clock_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if let Sensitivity::List(items) = &ab.sensitivity {
                    for si in items {
                        if si.edge == Some(Edge::Posedge) {
                            if let ExprKind::Ident(name) = &si.expr.kind {
                                let lower = name.to_lowercase();
                                if !(lower.contains("clk") || lower.contains("clock")) {
                                    out.push(ctx.finding(
                                        "clock-naming",
                                        Severity::Warning,
                                        si.expr.span,
                                        format!("`{name}` is used as a posedge clock but isn't named like one"),
                                    ));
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

fn reset_naming(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if ab.kind != AlwaysKind::AlwaysFF && ab.kind != AlwaysKind::Always {
                    continue;
                }
                // Heuristic: the first statement of a clocked block being a
                // bare `if (cond)` is almost always the reset check.
                let first = match &ab.body {
                    Statement::Block(stmts, _) => stmts.first(),
                    other => Some(other),
                };
                if let Some(Statement::If { cond, .. }) = first {
                    if let Some(name) = base_ident(cond) {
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
    out
}

fn interface_without_modport(ctx: &LintCtx) -> Vec<Finding> {
    ctx.file
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Interface(iface) if iface.modports.is_empty() => Some(ctx.finding(
                "interface-without-modport",
                Severity::Info,
                iface.span,
                format!("interface `{}` declares no modports", iface.name),
            )),
            _ => None,
        })
        .collect()
}

fn class_without_methods(ctx: &LintCtx) -> Vec<Finding> {
    ctx.file
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Class(c) if !c.fields.is_empty() && c.methods.is_empty() => Some(ctx.finding(
                "class-without-methods",
                Severity::Info,
                c.span,
                format!("class `{}` has fields but no methods", c.name),
            )),
            _ => None,
        })
        .collect()
}

// ---- Case / latch correctness ----

fn missing_default_case(ctx: &LintCtx) -> Vec<Finding> {
    collect_from_statements(ctx, |stmt, out, ctx| {
        if let Statement::Case { arms, span, .. } = stmt {
            if !arms.iter().any(|a| a.is_default) {
                out.push(ctx.finding(
                    "missing-default-case",
                    Severity::Warning,
                    *span,
                    "case statement has no default arm",
                ));
            }
        }
    })
}

fn casex_discouraged(ctx: &LintCtx) -> Vec<Finding> {
    collect_from_statements(ctx, |stmt, out, ctx| {
        if let Statement::Case { kind: CaseKind::CaseX, span, .. } = stmt {
            out.push(ctx.finding(
                "casex-discouraged",
                Severity::Warning,
                *span,
                "casex can match X/Z ambiguously",
            ));
        }
    })
}

fn blocking_in_always_ff(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if ab.kind == AlwaysKind::AlwaysFF && contains_blocking(&ab.body) {
                    out.push(ctx.finding(
                        "blocking-in-always-ff",
                        Severity::Error,
                        ab.span,
                        "always_ff block uses blocking `=` assignment",
                    ));
                }
            }
        }
    }
    out
}

fn nonblocking_in_comb(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if matches!(ab.kind, AlwaysKind::AlwaysComb | AlwaysKind::AlwaysLatch)
                    && contains_nonblocking(&ab.body)
                {
                    out.push(ctx.finding(
                        "nonblocking-in-comb",
                        Severity::Error,
                        ab.span,
                        "combinational block uses non-blocking `<=` assignment",
                    ));
                }
            }
        }
    }
    out
}

fn mixed_assignment_styles(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if contains_blocking(&ab.body) && contains_nonblocking(&ab.body) {
                    out.push(ctx.finding(
                        "mixed-assignment-styles",
                        Severity::Error,
                        ab.span,
                        "always block mixes blocking and non-blocking assignments",
                    ));
                }
            }
        }
    }
    out
}

fn incomplete_if_in_comb(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if matches!(ab.kind, AlwaysKind::AlwaysComb) {
                    find_incomplete_ifs(&ab.body, ctx, &mut out);
                }
            }
        }
    }
    out
}

fn find_incomplete_ifs(stmt: &Statement, ctx: &LintCtx, out: &mut Vec<Finding>) {
    match stmt {
        Statement::Block(stmts, _) => stmts.iter().for_each(|s| find_incomplete_ifs(s, ctx, out)),
        Statement::If { then_branch, else_branch, span, .. } => {
            if else_branch.is_none() {
                out.push(ctx.finding(
                    "incomplete-if-in-comb",
                    Severity::Warning,
                    *span,
                    "if without else in always_comb may infer a latch",
                ));
            }
            find_incomplete_ifs(then_branch, ctx, out);
            if let Some(e) = else_branch {
                find_incomplete_ifs(e, ctx, out);
            }
        }
        Statement::Case { arms, .. } => {
            arms.iter().for_each(|a| find_incomplete_ifs(&a.body, ctx, out))
        }
        _ => {}
    }
}

fn incomplete_case_in_comb(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if matches!(ab.kind, AlwaysKind::AlwaysComb) {
                    find_incomplete_cases(&ab.body, ctx, &mut out);
                }
            }
        }
    }
    out
}

fn find_incomplete_cases(stmt: &Statement, ctx: &LintCtx, out: &mut Vec<Finding>) {
    match stmt {
        Statement::Block(stmts, _) => stmts.iter().for_each(|s| find_incomplete_cases(s, ctx, out)),
        Statement::If { then_branch, else_branch, .. } => {
            find_incomplete_cases(then_branch, ctx, out);
            if let Some(e) = else_branch {
                find_incomplete_cases(e, ctx, out);
            }
        }
        Statement::Case { arms, span, .. } => {
            if !arms.iter().any(|a| a.is_default) {
                out.push(ctx.finding(
                    "incomplete-case-in-comb",
                    Severity::Warning,
                    *span,
                    "case without default in always_comb may infer a latch",
                ));
            }
            arms.iter().for_each(|a| find_incomplete_cases(&a.body, ctx, out));
        }
        _ => {}
    }
}

// ---- Declarations ----

fn empty_module_body(ctx: &LintCtx) -> Vec<Finding> {
    modules(ctx)
        .filter(|m| m.items.is_empty())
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

fn duplicate_port_name(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let mut seen = HashSet::new();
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

fn duplicate_parameter_name(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let mut seen = HashSet::new();
        for p in m.params.iter().chain(m.items.iter().filter_map(|i| match i {
            ModuleItem::Param(p) => Some(p),
            _ => None,
        })) {
            if !seen.insert(&p.name) {
                out.push(ctx.finding(
                    "duplicate-parameter-name",
                    Severity::Error,
                    p.span,
                    format!("duplicate parameter `{}`", p.name),
                ));
            }
        }
    }
    out
}

fn duplicate_net_declaration(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let mut seen: HashSet<String> = m.ports.iter().map(|p| p.name.clone()).collect();
        for item in flatten_items(&m.items) {
            if let ModuleItem::NetDecl(decl) = item {
                for (name, _, _) in &decl.names {
                    if !seen.insert(name.clone()) {
                        out.push(ctx.finding(
                            "duplicate-net-declaration",
                            Severity::Error,
                            decl.span,
                            format!("signal `{name}` declared more than once"),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn unused_parameter(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let mut used = HashSet::new();
        collect_module_uses(m, &mut used);
        for p in m.params.iter() {
            if !used.contains(&p.name) {
                out.push(ctx.finding(
                    "unused-parameter",
                    Severity::Info,
                    p.span,
                    format!("parameter `{}` is never referenced", p.name),
                ));
            }
        }
    }
    out
}

fn unused_input_port(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let mut used = HashSet::new();
        collect_module_uses(m, &mut used);
        for p in m.ports.iter().filter(|p| p.direction == Direction::Input) {
            if !used.contains(&p.name) {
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
    for m in modules(ctx) {
        let mut declared: HashSet<String> = m.ports.iter().map(|p| p.name.clone()).collect();
        declared.extend(m.params.iter().map(|p| p.name.clone()));
        for item in flatten_items(&m.items) {
            match item {
                ModuleItem::NetDecl(decl) => {
                    declared.extend(decl.names.iter().map(|(n, _, _)| n.clone()))
                }
                ModuleItem::Param(p) => {
                    declared.insert(p.name.clone());
                }
                ModuleItem::Genvar(names) => declared.extend(names.iter().cloned()),
                ModuleItem::Function(f) => {
                    declared.insert(f.name.clone());
                }
                ModuleItem::Task(t) => {
                    declared.insert(t.name.clone());
                }
                ModuleItem::Typedef(t) => {
                    declared.insert(t.name.clone());
                }
                ModuleItem::Instance(inst) => {
                    declared.extend(inst.instances.iter().map(|i| i.instance_name.clone()))
                }
                ModuleItem::GenerateFor(gf) => {
                    declared.insert(gf.var.clone());
                }
                _ => {}
            }
        }
        let mut used = HashSet::new();
        collect_module_uses(m, &mut used);
        for name in used.difference(&declared) {
            out.push(ctx.finding("undeclared-signal", Severity::Warning, m.span, format!("`{name}` is used but not declared in module `{}` (may be a cross-module reference)", m.name)));
        }
    }
    out
}

fn collect_module_uses(m: &Module, out: &mut HashSet<String>) {
    for item in flatten_items(&m.items) {
        match item {
            ModuleItem::ContinuousAssign(a) => {
                collect_idents_expr(&a.lhs, out);
                collect_idents_expr(&a.rhs, out);
            }
            ModuleItem::AlwaysBlock(ab) => {
                if let Sensitivity::List(items) = &ab.sensitivity {
                    for si in items {
                        collect_idents_expr(&si.expr, out);
                    }
                }
                collect_idents_stmt(&ab.body, out);
            }
            ModuleItem::InitialBlock(s) | ModuleItem::FinalBlock(s) => collect_idents_stmt(s, out),
            ModuleItem::Instance(inst) => {
                for ov in &inst.param_overrides {
                    collect_idents_expr(&ov.1, out);
                }
                for ii in &inst.instances {
                    for (_, expr) in &ii.connections {
                        if let Some(e) = expr {
                            collect_idents_expr(e, out);
                        }
                    }
                }
            }
            ModuleItem::NetDecl(decl) => {
                for (_, _, init) in &decl.names {
                    if let Some(e) = init {
                        collect_idents_expr(e, out);
                    }
                }
            }
            ModuleItem::Assertion(a) => collect_idents_expr(&a.cond, out),
            _ => {}
        }
    }
}

// ---- Sensitivity lists ----

fn empty_sensitivity_list(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if let Sensitivity::List(items) = &ab.sensitivity {
                    if items.is_empty() {
                        out.push(ctx.finding(
                            "empty-sensitivity-list",
                            Severity::Error,
                            ab.span,
                            "always block has an empty sensitivity list `@()`",
                        ));
                    }
                }
            }
        }
    }
    out
}

fn prefer_always_comb(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if ab.kind == AlwaysKind::Always && matches!(ab.sensitivity, Sensitivity::Star) {
                    out.push(ctx.finding(
                        "prefer-always-comb",
                        Severity::Info,
                        ab.span,
                        "`always @*` can be written as `always_comb`",
                    ));
                }
            }
        }
    }
    out
}

fn prefer_always_ff(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if ab.kind == AlwaysKind::Always {
                    if let Sensitivity::List(items) = &ab.sensitivity {
                        if items.iter().any(|si| si.edge.is_some()) {
                            out.push(ctx.finding(
                                "prefer-always-ff",
                                Severity::Info,
                                ab.span,
                                "clocked `always @(posedge ...)` can be written as `always_ff`",
                            ));
                        }
                    }
                }
            }
        }
    }
    out
}

fn sensitivity_mixes_edge_and_level(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if let Sensitivity::List(items) = &ab.sensitivity {
                    let has_edge = items.iter().any(|si| si.edge.is_some());
                    let has_level = items.iter().any(|si| si.edge.is_none());
                    if has_edge && has_level {
                        out.push(ctx.finding(
                            "sensitivity-mixes-edge-and-level",
                            Severity::Warning,
                            ab.span,
                            "sensitivity list mixes edge-triggered and level-triggered items",
                        ));
                    }
                }
            }
        }
    }
    out
}

fn contradictory_edges(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                if let Sensitivity::List(items) = &ab.sensitivity {
                    let mut seen: HashMap<String, Edge> = HashMap::new();
                    for si in items {
                        if let (Some(edge), ExprKind::Ident(name)) = (si.edge, &si.expr.kind) {
                            if let Some(prev) = seen.get(name) {
                                if *prev != edge {
                                    out.push(ctx.finding(
                                        "contradictory-edges",
                                        Severity::Error,
                                        ab.span,
                                        format!("`{name}` appears with both posedge and negedge in the same sensitivity list"),
                                    ));
                                }
                            }
                            seen.insert(name.clone(), edge);
                        }
                    }
                }
            }
        }
    }
    out
}

// ---- Drivers ----

fn multiple_drivers(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let mut driven: HashMap<String, usize> = HashMap::new();
        for item in flatten_items(&m.items) {
            if let ModuleItem::ContinuousAssign(a) = item {
                if let Some(name) = base_ident(&a.lhs) {
                    *driven.entry(name).or_insert(0) += 1;
                }
            }
        }
        for (name, count) in driven {
            if count > 1 {
                out.push(ctx.finding(
                    "multiple-drivers",
                    Severity::Error,
                    m.span,
                    format!("`{name}` is driven by {count} continuous assign statements"),
                ));
            }
        }
    }
    out
}

fn reg_driven_by_assign(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let regs: HashSet<String> = flatten_items(&m.items)
            .into_iter()
            .filter_map(|i| match i {
                ModuleItem::NetDecl(decl) if decl.kind == NetKind::Reg => {
                    Some(decl.names.iter().map(|(n, _, _)| n.clone()))
                }
                _ => None,
            })
            .flatten()
            .chain(m.ports.iter().filter(|p| p.ty.kind == NetKind::Reg).map(|p| p.name.clone()))
            .collect();
        for item in flatten_items(&m.items) {
            if let ModuleItem::ContinuousAssign(a) = item {
                if let Some(name) = base_ident(&a.lhs) {
                    if regs.contains(&name) {
                        out.push(ctx.finding(
                            "reg-driven-by-assign",
                            Severity::Error,
                            a.span,
                            format!("`{name}` is declared `reg` but driven by a continuous assign"),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn wire_driven_in_always(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let wires: HashSet<String> = flatten_items(&m.items)
            .into_iter()
            .filter_map(|i| match i {
                ModuleItem::NetDecl(decl) if decl.kind == NetKind::Wire => {
                    Some(decl.names.iter().map(|(n, _, _)| n.clone()))
                }
                _ => None,
            })
            .flatten()
            .collect();
        for item in flatten_items(&m.items) {
            if let ModuleItem::AlwaysBlock(ab) = item {
                let mut targets = Vec::new();
                collect_assigned_targets(&ab.body, &mut targets);
                for (name, span, _) in targets {
                    if wires.contains(&name) {
                        out.push(ctx.finding("wire-driven-in-always", Severity::Error, span, format!("`{name}` is declared `wire` but assigned inside a procedural block")));
                    }
                }
            }
        }
    }
    out
}

fn assign_to_input_port(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        let inputs: HashSet<String> = m
            .ports
            .iter()
            .filter(|p| p.direction == Direction::Input)
            .map(|p| p.name.clone())
            .collect();
        for item in flatten_items(&m.items) {
            match item {
                ModuleItem::ContinuousAssign(a) => {
                    if let Some(name) = base_ident(&a.lhs) {
                        if inputs.contains(&name) {
                            out.push(ctx.finding(
                                "assign-to-input-port",
                                Severity::Error,
                                a.span,
                                format!("input port `{name}` is driven by an assign"),
                            ));
                        }
                    }
                }
                ModuleItem::AlwaysBlock(ab) => {
                    let mut targets = Vec::new();
                    collect_assigned_targets(&ab.body, &mut targets);
                    for (name, span, _) in targets {
                        if inputs.contains(&name) {
                            out.push(ctx.finding(
                                "assign-to-input-port",
                                Severity::Error,
                                span,
                                format!("input port `{name}` is driven inside a procedural block"),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

// ---- Misc structural ----

fn initial_block_present(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::InitialBlock(s) = item {
                out.push(ctx.finding(
                    "initial-block-present",
                    Severity::Info,
                    s.span(),
                    "initial blocks are typically not synthesizable",
                ));
            }
        }
    }
    out
}

fn function_missing_return_assignment(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::Function(f) = item {
                let mut targets = Vec::new();
                collect_assigned_targets(&f.body, &mut targets);
                let has_return = has_return_stmt(&f.body);
                if !has_return && !targets.iter().any(|(n, _, _)| n == &f.name) {
                    out.push(ctx.finding(
                        "function-missing-return-assignment",
                        Severity::Warning,
                        f.span,
                        format!(
                            "function `{}` never assigns its own name or returns a value",
                            f.name
                        ),
                    ));
                }
            }
        }
    }
    out
}

fn has_return_stmt(stmt: &Statement) -> bool {
    match stmt {
        Statement::Block(stmts, _) => stmts.iter().any(has_return_stmt),
        Statement::Return { .. } => true,
        Statement::If { then_branch, else_branch, .. } => {
            has_return_stmt(then_branch) || else_branch.as_deref().is_some_and(has_return_stmt)
        }
        Statement::Case { arms, .. } => arms.iter().any(|a| has_return_stmt(&a.body)),
        _ => false,
    }
}

fn unsafe_x_comparison(ctx: &LintCtx) -> Vec<Finding> {
    collect_from_statements(ctx, |stmt, out, ctx| {
        visit_exprs_in_stmt(stmt, &mut |e| {
            if let ExprKind::Binary { op, lhs, rhs } = &e.kind {
                if matches!(op, BinOp::Eq | BinOp::Ne) && (is_x_literal(lhs) || is_x_literal(rhs)) {
                    out.push(ctx.finding(
                        "unsafe-x-comparison",
                        Severity::Warning,
                        e.span,
                        "use === / !== when comparing against x/z bits",
                    ));
                }
            }
        });
    })
}

fn is_x_literal(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Number(n) if n.value.is_none() && n.raw.chars().any(|c| matches!(c, 'x' | 'X' | 'z' | 'Z')))
}

fn case_equality_used(ctx: &LintCtx) -> Vec<Finding> {
    collect_from_statements(ctx, |stmt, out, ctx| {
        visit_exprs_in_stmt(stmt, &mut |e| {
            if let ExprKind::Binary { op, .. } = &e.kind {
                if matches!(op, BinOp::CaseEq | BinOp::CaseNe) {
                    out.push(ctx.finding(
                        "case-equality-used",
                        Severity::Info,
                        e.span,
                        "=== / !== are simulation-only, not synthesizable",
                    ));
                }
            }
        });
    })
}

fn magic_number(ctx: &LintCtx) -> Vec<Finding> {
    collect_from_statements(ctx, |stmt, out, ctx| {
        visit_exprs_in_stmt(stmt, &mut |e| {
            if let ExprKind::Number(n) = &e.kind {
                if n.width.is_none() {
                    if let Some(v) = n.value {
                        if v != 0 && v != 1 {
                            out.push(ctx.finding(
                                "magic-number",
                                Severity::Info,
                                e.span,
                                format!("unsized literal `{}` in procedural code", n.raw),
                            ));
                        }
                    }
                }
            }
        });
    })
}

fn generate_block_missing_label(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in &m.items {
            if let ModuleItem::GenerateFor(gf) = item {
                if gf.block_name.is_none() {
                    out.push(ctx.finding(
                        "generate-block-missing-label",
                        Severity::Info,
                        gf.span,
                        "generate for-loop has no `: label`",
                    ));
                }
            }
        }
    }
    out
}

fn instance_missing_connections(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::Instance(inst) = item {
                for ii in &inst.instances {
                    if ii.connections.is_empty() {
                        out.push(ctx.finding(
                            "instance-missing-connections",
                            Severity::Warning,
                            ii.span,
                            format!("instance `{}` has no port connections", ii.instance_name),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn positional_port_connections(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::Instance(inst) = item {
                for ii in &inst.instances {
                    let positional =
                        ii.connections.iter().filter(|(name, _)| name.is_none()).count();
                    if positional > 2 {
                        out.push(ctx.finding(
                            "positional-port-connections",
                            Severity::Info,
                            ii.span,
                            format!(
                                "instance `{}` uses {positional} positional port connections",
                                ii.instance_name
                            ),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn positional_parameter_overrides(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            if let ModuleItem::Instance(inst) = item {
                if inst.param_overrides.iter().any(|(name, _)| name.is_none()) {
                    out.push(ctx.finding(
                        "positional-parameter-overrides",
                        Severity::Info,
                        inst.span,
                        "instance uses positional parameter overrides",
                    ));
                }
            }
        }
    }
    out
}

fn empty_generate_body(ctx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in &m.items {
            match item {
                ModuleItem::GenerateIf(gi) if gi.then_branch.is_empty() => {
                    out.push(ctx.finding(
                        "empty-generate-body",
                        Severity::Info,
                        gi.span,
                        "generate if branch has no items",
                    ));
                }
                ModuleItem::GenerateFor(gf) if gf.body.is_empty() => {
                    out.push(ctx.finding(
                        "empty-generate-body",
                        Severity::Info,
                        gf.span,
                        "generate for-loop body has no items",
                    ));
                }
                _ => {}
            }
        }
    }
    out
}

fn empty_if_branch(ctx: &LintCtx) -> Vec<Finding> {
    collect_from_statements(ctx, |stmt, out, ctx| {
        visit_stmt_tree(stmt, &mut |s| {
            if let Statement::If { then_branch, .. } = s {
                let is_empty = match then_branch.as_ref() {
                    Statement::Empty(_) => true,
                    Statement::Block(v, _) => v.is_empty(),
                    _ => false,
                };
                if is_empty {
                    out.push(ctx.finding(
                        "empty-if-branch",
                        Severity::Info,
                        s.span(),
                        "if branch is empty",
                    ));
                }
            }
        });
    })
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

fn synthesis_pragma(ctx: &LintCtx) -> Vec<Finding> {
    text_rule(
        ctx,
        "synthesis-pragma",
        Severity::Warning,
        |line| line.contains("full_case") || line.contains("parallel_case"),
        "full_case/parallel_case pragmas can hide real bugs",
    )
}

fn mixed_line_endings(ctx: &LintCtx) -> Vec<Finding> {
    let has_crlf = ctx.source.contains("\r\n");
    let has_lone_lf = ctx.source.split("\r\n").any(|chunk| chunk.contains('\n'));
    if has_crlf && has_lone_lf {
        vec![ctx.finding(
            "mixed-line-endings",
            Severity::Warning,
            tpt_silicon_parse::Span::new(0, 0),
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
            tpt_silicon_parse::Span::new(end, end),
            "file does not end with a newline",
        )]
    } else {
        Vec::new()
    }
}

// ---- Auto-fix functions ----

/// Tab width used when replacing tab characters (configurable via env in future).
const TAB_WIDTH: usize = 4;

fn fix_trailing_whitespace(_source: &str, finding: &Finding) -> Option<Fix> {
    let start = finding.span.start;
    let end = finding.span.end;
    Some(Fix { start, end, replacement: String::new() })
}

fn fix_tab_character(source: &str, finding: &Finding) -> Option<Fix> {
    let start = finding.span.start as usize;
    let end = finding.span.end as usize;
    let line_text = &source[start..end];
    let fixed = line_text.replace('\t', &" ".repeat(TAB_WIDTH));
    Some(Fix { start: start as u32, end: end as u32, replacement: fixed })
}

fn fix_empty_module_body(source: &str, finding: &Finding) -> Option<Fix> {
    // The span covers the entire module. We need to find the `endmodule` keyword
    // and insert a TODO comment before it.
    let module_text = &source[finding.span.start as usize..finding.span.end as usize];
    // Find "endmodule" (case-insensitive would be nice but Verilog keywords are lowercase)
    let endmod_pos = module_text.rfind("endmodule")?;
    let insert_offset = finding.span.start as usize + endmod_pos;
    // Determine indentation: use the indentation of the endmodule line
    let before_endmod = &source[..insert_offset];
    let line_start = before_endmod.rfind('\n').map(|p| p + 1).unwrap_or(0);
    let indent = &source[line_start..insert_offset];
    Some(Fix {
        start: insert_offset as u32,
        end: insert_offset as u32,
        replacement: format!("{}// TODO: implement\n    ", indent),
    })
}

fn fix_duplicate_port_name(source: &str, finding: &Finding) -> Option<Fix> {
    // The span covers the duplicate port declaration. We need to rename the port
    // by appending `_2` to its name.
    let span_text = &source[finding.span.start as usize..finding.span.end as usize];
    // Extract the port name from the message: `duplicate port `{name}``
    let name = finding.message.trim_start_matches("duplicate port `").trim_end_matches('`');
    // Replace the first occurrence of the name with name_2 in the span
    if let Some(pos) = span_text.find(name) {
        let abs_start = finding.span.start as usize + pos;
        Some(Fix {
            start: abs_start as u32,
            end: (abs_start + name.len()) as u32,
            replacement: format!("{name}_2"),
        })
    } else {
        None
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
            let span = tpt_silicon_parse::Span::new(offset, offset + stripped.len() as u32);
            out.push(ctx.finding(id, sev, span, message));
        }
        offset += line.len() as u32 + 1;
    }
    out
}

// ---- Shared statement-walking plumbing ----

fn all_statements<'a>(ctx: &'a LintCtx) -> Vec<&'a Statement> {
    let mut out = Vec::new();
    for m in modules(ctx) {
        for item in flatten_items(&m.items) {
            match item {
                ModuleItem::AlwaysBlock(ab) => out.push(&ab.body),
                ModuleItem::InitialBlock(s) | ModuleItem::FinalBlock(s) => out.push(s),
                ModuleItem::Function(f) => out.push(&f.body),
                ModuleItem::Task(t) => out.push(&t.body),
                _ => {}
            }
        }
    }
    out
}

fn collect_from_statements(
    ctx: &LintCtx,
    mut visit: impl FnMut(&Statement, &mut Vec<Finding>, &LintCtx),
) -> Vec<Finding> {
    let mut out = Vec::new();
    for stmt in all_statements(ctx) {
        visit_stmt_tree(stmt, &mut |s| visit(s, &mut out, ctx));
    }
    out
}

fn visit_stmt_tree<'a>(stmt: &'a Statement, f: &mut dyn FnMut(&'a Statement)) {
    f(stmt);
    match stmt {
        Statement::Block(stmts, _) => stmts.iter().for_each(|s| visit_stmt_tree(s, f)),
        Statement::If { then_branch, else_branch, .. } => {
            visit_stmt_tree(then_branch, f);
            if let Some(e) = else_branch {
                visit_stmt_tree(e, f);
            }
        }
        Statement::Case { arms, .. } => arms.iter().for_each(|a| visit_stmt_tree(&a.body, f)),
        Statement::For { body, .. }
        | Statement::While { body, .. }
        | Statement::Repeat { body, .. }
        | Statement::Forever { body, .. } => visit_stmt_tree(body, f),
        Statement::Timing { body, .. } => visit_stmt_tree(body, f),
        _ => {}
    }
}

fn visit_exprs_in_stmt<'a>(stmt: &'a Statement, f: &mut dyn FnMut(&'a Expr)) {
    match stmt {
        Statement::Assign { lhs, rhs, .. } => {
            visit_expr_tree(lhs, f);
            visit_expr_tree(rhs, f);
        }
        Statement::If { cond, .. } => visit_expr_tree(cond, f),
        Statement::Case { scrutinee, arms, .. } => {
            visit_expr_tree(scrutinee, f);
            for arm in arms {
                for l in &arm.labels {
                    visit_expr_tree(l, f);
                }
            }
        }
        _ => {}
    }
}

fn visit_expr_tree<'a>(expr: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(expr);
    match &expr.kind {
        ExprKind::SysCall { args, .. } | ExprKind::Call { args, .. } => {
            args.iter().for_each(|a| visit_expr_tree(a, f))
        }
        ExprKind::Concat(items) => items.iter().for_each(|a| visit_expr_tree(a, f)),
        ExprKind::Replicate { count, value } => {
            visit_expr_tree(count, f);
            visit_expr_tree(value, f);
        }
        ExprKind::Index { base, index } => {
            visit_expr_tree(base, f);
            visit_expr_tree(index, f);
        }
        ExprKind::PartSelect { base, msb, lsb } => {
            visit_expr_tree(base, f);
            visit_expr_tree(msb, f);
            visit_expr_tree(lsb, f);
        }
        ExprKind::IndexedPartSelect { base, start, width, .. } => {
            visit_expr_tree(base, f);
            visit_expr_tree(start, f);
            visit_expr_tree(width, f);
        }
        ExprKind::Field { base, .. } => visit_expr_tree(base, f),
        ExprKind::Unary { expr, .. } => visit_expr_tree(expr, f),
        ExprKind::Binary { lhs, rhs, .. } => {
            visit_expr_tree(lhs, f);
            visit_expr_tree(rhs, f);
        }
        ExprKind::Ternary { cond, then_branch, else_branch } => {
            visit_expr_tree(cond, f);
            visit_expr_tree(then_branch, f);
            visit_expr_tree(else_branch, f);
        }
        ExprKind::Number(_) | ExprKind::Ident(_) => {}
    }
}
