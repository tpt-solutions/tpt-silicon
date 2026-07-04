//! Phase 1 type checker for Silica.
//!
//! This intentionally does not implement full Hindley-Milner/chalk-style trait
//! resolution (the long-term target described in `verilog.txt`). Instead it's
//! a practical bidirectional checker: expected types flow down from explicit
//! annotations, `Reg<T>`/`Wire<T>` instantiations, and write-targets, while
//! literals and inferred expressions flow their type back up. That's enough
//! to check the language subset Phase 1 targets (ports, registers, wires,
//! enums/match, generics-as-substitution) and leaves room for a real
//! constraint solver later without changing the crate's public shape.

use silica_parse::ast::*;
use silica_parse::diagnostics::Diagnostic;
use silica_parse::Span;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum VarKind {
    Port(PortDirection),
    Reg,
    Wire,
    /// A module instantiation bound to a name, e.g. `let uart = UartTx(...)`.
    Instance(String),
    /// A generic type or const parameter of the enclosing module.
    GenericParam,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarInfo {
    pub kind: VarKind,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone)]
pub struct CheckedModule {
    pub def: ModuleDef,
    pub vars: HashMap<String, VarInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct CheckedProgram {
    pub modules: Vec<CheckedModule>,
    pub enums: HashMap<String, EnumDef>,
    pub structs: HashMap<String, StructDef>,
}

pub fn check(ast: &Ast) -> (CheckedProgram, Vec<Diagnostic>) {
    let mut program = CheckedProgram::default();
    let mut module_defs: HashMap<String, ModuleDef> = HashMap::new();
    for item in &ast.items {
        match item {
            Item::Enum(e) => {
                program.enums.insert(e.name.clone(), e.clone());
            }
            Item::Struct(s) => {
                program.structs.insert(s.name.clone(), s.clone());
            }
            Item::Module(m) => {
                module_defs.insert(m.name.clone(), m.clone());
            }
            Item::Trait(_) | Item::Impl(_) => {}
        }
    }

    let mut diagnostics = Vec::new();
    for item in &ast.items {
        let Item::Module(def) = item else { continue };
        let mut checker = ModuleChecker {
            program: &program,
            module_defs: &module_defs,
            vars: HashMap::new(),
            writes: HashMap::new(),
            diagnostics: Vec::new(),
        };
        checker.check_module(def);
        diagnostics.append(&mut checker.diagnostics);
        program.modules.push(CheckedModule {
            def: def.clone(),
            vars: checker.vars,
        });
    }

    (program, diagnostics)
}

struct ModuleChecker<'a> {
    program: &'a CheckedProgram,
    module_defs: &'a HashMap<String, ModuleDef>,
    vars: HashMap<String, VarInfo>,
    /// Tracks which top-level `on` block (by span) last wrote each signal,
    /// to catch the "written by multiple processes" error from the spec.
    writes: HashMap<String, Span>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> ModuleChecker<'a> {
    fn error(&mut self, message: impl Into<String>, span: Span) {
        self.diagnostics.push(Diagnostic::new(message, span));
    }

    fn check_module(&mut self, def: &ModuleDef) {
        for g in &def.generics {
            self.vars.insert(
                g.name.clone(),
                VarInfo {
                    kind: VarKind::GenericParam,
                    ty: match &g.bound {
                        GenericBound::Const(t) => t.clone(),
                        _ => TypeExpr::Named(g.name.clone(), Vec::new()),
                    },
                },
            );
        }
        for port in &def.ports {
            let direction = port.ty.direction().unwrap_or(PortDirection::In);
            self.vars.insert(
                port.name.clone(),
                VarInfo {
                    kind: VarKind::Port(direction),
                    ty: port.ty.inner().clone(),
                },
            );
        }
        for stmt in &def.body {
            self.check_stmt(stmt, None);
        }
    }

    /// `on_span` identifies the enclosing top-level `on` block, if any, for
    /// the single-writer check; `None` means we're in combinational
    /// (module-body) scope.
    fn check_stmt(&mut self, stmt: &Stmt, on_span: Option<Span>) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let inferred = self.check_let(name, ty.as_ref(), value);
                if let Some(info) = inferred {
                    self.vars.insert(name.clone(), info);
                }
            }
            Stmt::On {
                clock, edge: _, body, span,
            } => {
                self.check_clock_expr(clock);
                for s in body {
                    self.check_stmt(s, Some(*span));
                }
            }
            Stmt::When {
                arms, otherwise, ..
            } => {
                for (cond, body) in arms {
                    self.check_bool_expr(cond);
                    for s in body {
                        self.check_stmt(s, on_span);
                    }
                }
                if let Some(body) = otherwise {
                    for s in body {
                        self.check_stmt(s, on_span);
                    }
                }
            }
            Stmt::Match {
                scrutinee,
                arms,
                span,
            } => {
                let scrutinee_ty = self.infer_expr(scrutinee, None);
                self.check_match_exhaustiveness(&scrutinee_ty, arms, *span);
                for arm in arms {
                    let bound = self.bind_pattern(&arm.pattern, &scrutinee_ty);
                    for s in &arm.body {
                        self.check_stmt(s, on_span);
                    }
                    for name in bound {
                        self.vars.remove(&name);
                    }
                }
            }
            Stmt::Expr { expr, .. } => {
                self.check_write_or_expr(expr, on_span);
            }
        }
    }

    /// Binds any identifier sub-patterns of `pattern` into scope with their
    /// field types (resolved from the enum's variant definition), returning
    /// the bound names so the caller can remove them once the arm is checked.
    fn bind_pattern(&mut self, pattern: &Pattern, scrutinee_ty: &TypeExpr) -> Vec<String> {
        let Pattern::Variant { path, fields } = pattern else {
            if let Pattern::Ident(name) = pattern {
                self.vars.insert(
                    name.clone(),
                    VarInfo {
                        kind: VarKind::Wire,
                        ty: scrutinee_ty.clone(),
                    },
                );
                return vec![name.clone()];
            }
            return Vec::new();
        };
        let TypeExpr::Named(enum_name, _) = scrutinee_ty else {
            return Vec::new();
        };
        let variant_name = path.rsplit("::").next().unwrap_or(path.as_str());
        let Some(enum_def) = self.program.enums.get(enum_name) else {
            return Vec::new();
        };
        let Some(variant) = enum_def.variants.iter().find(|v| v.name == variant_name) else {
            return Vec::new();
        };
        let mut bound = Vec::new();
        match (&variant.kind, fields) {
            (VariantKind::Tuple(types), VariantPatternFields::Tuple(pats)) => {
                for (ty, pat) in types.iter().zip(pats.iter()) {
                    if let Pattern::Ident(name) = pat {
                        self.vars.insert(
                            name.clone(),
                            VarInfo {
                                kind: VarKind::Wire,
                                ty: ty.clone(),
                            },
                        );
                        bound.push(name.clone());
                    }
                }
            }
            (VariantKind::Struct(struct_fields), VariantPatternFields::Struct(pats)) => {
                for (fname, pat) in pats {
                    let Some((_, ty)) = struct_fields.iter().find(|(n, _)| n == fname) else {
                        continue;
                    };
                    let name = match pat {
                        Pattern::Ident(n) => n.clone(),
                        _ => fname.clone(),
                    };
                    self.vars.insert(
                        name.clone(),
                        VarInfo {
                            kind: VarKind::Wire,
                            ty: ty.clone(),
                        },
                    );
                    bound.push(name);
                }
            }
            _ => {}
        }
        bound
    }

    fn check_clock_expr(&mut self, clock: &Expr) {
        if let ExprKind::Ident(name) = &clock.kind {
            match self.vars.get(name) {
                Some(VarInfo {
                    kind: VarKind::Port(PortDirection::Clock),
                    ..
                }) => {}
                Some(_) => self.error(
                    format!("`{name}` is not a `Clock` port; `on` requires a clock"),
                    clock.span,
                ),
                None => self.error(format!("undefined signal `{name}`"), clock.span),
            }
        } else {
            self.error("`on` expects a bare clock signal", clock.span);
        }
    }

    fn check_bool_expr(&mut self, expr: &Expr) {
        let ty = self.infer_expr(expr, Some(&TypeExpr::Bit));
        if ty != TypeExpr::Bit {
            self.error(
                format!("expected `Bit` condition, found `{}`", describe_type(&ty)),
                expr.span,
            );
        }
    }

    /// Registers/wires/output-ports are written via `.write(expr)`. Detects
    /// that shape and validates it; anything else is just an expression.
    fn check_write_or_expr(&mut self, expr: &Expr, on_span: Option<Span>) {
        if let ExprKind::MethodCall {
            receiver,
            method,
            args,
        } = &expr.kind
        {
            if method == "write" {
                let ExprKind::Ident(name) = &receiver.kind else {
                    self.error("write target must be a signal name", receiver.span);
                    return;
                };
                let Some(info) = self.vars.get(name).cloned() else {
                    self.error(format!("undefined signal `{name}`"), receiver.span);
                    return;
                };
                match &info.kind {
                    VarKind::Reg if on_span.is_none() => {
                        self.error(
                            format!(
                                "register `{name}` can only be written inside a clocked `on` block"
                            ),
                            expr.span,
                        );
                    }
                    VarKind::Port(PortDirection::In) | VarKind::Port(PortDirection::Clock)
                    | VarKind::Port(PortDirection::Reset) => {
                        self.error(format!("`{name}` is not writable"), expr.span);
                    }
                    _ => {}
                }
                if let Some(on_span) = on_span {
                    if let Some(prev) = self.writes.insert(name.clone(), on_span) {
                        if prev != on_span {
                            self.error(
                                format!("`{name}` written by multiple `on` processes"),
                                expr.span,
                            );
                        }
                    }
                }
                if let Some(arg) = args.first() {
                    let arg_ty = self.infer_expr(arg, Some(&info.ty));
                    if !types_compatible(&info.ty, &arg_ty) {
                        self.error(
                            format!(
                                "expected `{}`, found `{}`",
                                describe_type(&info.ty),
                                describe_type(&arg_ty)
                            ),
                            arg.span,
                        );
                    }
                }
                return;
            }
        }
        self.infer_expr(expr, None);
    }

    fn check_let(&mut self, _name: &str, ty: Option<&TypeExpr>, value: &Expr) -> Option<VarInfo> {
        // `Reg<T>(init)` / `Wire<T>(expr)`
        if let ExprKind::Call { callee, args } = &value.kind {
            if let ExprKind::Generic { base, args: targs } = &callee.kind {
                if let ExprKind::Ident(base_name) = &base.kind {
                    if base_name == "Reg" || base_name == "Wire" {
                        let elem_ty = targs
                            .first()
                            .and_then(|a| match a {
                                TypeArg::Type(t) => Some(t.clone()),
                                TypeArg::Const(_) => None,
                            })
                            .unwrap_or(TypeExpr::Named("<error>".into(), Vec::new()));
                        if let Some(arg) = args.first() {
                            let arg_expr = match arg {
                                CallArg::Positional(e) => e,
                                CallArg::Named(_, e) => e,
                            };
                            self.infer_expr(arg_expr, Some(&elem_ty));
                        }
                        let kind = if base_name == "Reg" {
                            VarKind::Reg
                        } else {
                            VarKind::Wire
                        };
                        return Some(VarInfo { kind, ty: elem_ty });
                    }
                    if let Some(module_def) = self.module_defs.get(base_name).cloned() {
                        self.check_module_instantiation(&module_def, args, value.span);
                        return Some(VarInfo {
                            kind: VarKind::Instance(base_name.clone()),
                            ty: TypeExpr::Named(base_name.clone(), Vec::new()),
                        });
                    }
                }
            }
            if let ExprKind::Ident(callee_name) = &callee.kind {
                if let Some(module_def) = self.module_defs.get(callee_name).cloned() {
                    self.check_module_instantiation(&module_def, args, value.span);
                    return Some(VarInfo {
                        kind: VarKind::Instance(callee_name.clone()),
                        ty: TypeExpr::Named(callee_name.clone(), Vec::new()),
                    });
                }
            }
        }

        let inferred = self.infer_expr(value, ty);
        if let Some(expected) = ty {
            if !types_compatible(expected, &inferred) {
                self.error(
                    format!(
                        "expected `{}`, found `{}`",
                        describe_type(expected),
                        describe_type(&inferred)
                    ),
                    value.span,
                );
            }
            return Some(VarInfo {
                kind: VarKind::Wire,
                ty: expected.clone(),
            });
        }
        Some(VarInfo {
            kind: VarKind::Wire,
            ty: inferred,
        })
    }

    fn check_module_instantiation(&mut self, module_def: &ModuleDef, args: &[CallArg], span: Span) {
        for arg in args {
            let CallArg::Named(port_name, expr) = arg else {
                self.error("module instantiation requires named arguments", span);
                continue;
            };
            let Some(port) = module_def.ports.iter().find(|p| &p.name == port_name) else {
                self.error(
                    format!("module `{}` has no port `{port_name}`", module_def.name),
                    expr.span,
                );
                continue;
            };
            let expected = port.ty.inner();
            let actual = self.infer_expr(expr, Some(expected));
            if !types_compatible(expected, &actual) {
                self.error(
                    format!(
                        "port `{port_name}` expects `{}`, found `{}`",
                        describe_type(expected),
                        describe_type(&actual)
                    ),
                    expr.span,
                );
            }
        }
    }

    fn check_match_exhaustiveness(&mut self, scrutinee_ty: &TypeExpr, arms: &[MatchArm], span: Span) {
        let TypeExpr::Named(enum_name, _) = scrutinee_ty else {
            return;
        };
        let Some(enum_def) = self.program.enums.get(enum_name).cloned() else {
            return;
        };
        let has_wildcard = arms
            .iter()
            .any(|a| matches!(a.pattern, Pattern::Wildcard | Pattern::Ident(_)));
        if has_wildcard {
            return;
        }
        let covered: Vec<&str> = arms
            .iter()
            .filter_map(|a| match &a.pattern {
                Pattern::Variant { path, .. } => Some(path.rsplit("::").next().unwrap_or(path.as_str())),
                _ => None,
            })
            .collect();
        let missing: Vec<&str> = enum_def
            .variants
            .iter()
            .map(|v| v.name.as_str())
            .filter(|name| !covered.contains(name))
            .collect();
        if !missing.is_empty() {
            let list = missing
                .iter()
                .map(|m| format!("`{m}`"))
                .collect::<Vec<_>>()
                .join(", ");
            self.error(
                format!("non-exhaustive patterns: {list} not covered"),
                span,
            );
        }
    }

    /// Infers an expression's type, using `expected` to resolve otherwise-ambiguous
    /// integer literals (bidirectional propagation).
    fn infer_expr(&mut self, expr: &Expr, expected: Option<&TypeExpr>) -> TypeExpr {
        match &expr.kind {
            ExprKind::IntLit(_) => expected
                .cloned()
                .unwrap_or(TypeExpr::UInt(32)),
            ExprKind::FloatLit(_) => expected.cloned().unwrap_or(TypeExpr::Fixed(16, 8)),
            ExprKind::BoolLit(_) => TypeExpr::Bit,
            ExprKind::Ident(name) => match self.vars.get(name) {
                Some(info) => info.ty.clone(),
                None => {
                    self.error(format!("undefined signal `{name}`"), expr.span);
                    TypeExpr::Named("<error>".into(), Vec::new())
                }
            },
            ExprKind::Path(segments) => {
                if segments.len() == 2 {
                    if let Some(enum_def) = self.program.enums.get(&segments[0]) {
                        if !enum_def.variants.iter().any(|v| v.name == segments[1]) {
                            self.error(
                                format!("enum `{}` has no variant `{}`", segments[0], segments[1]),
                                expr.span,
                            );
                        }
                        return TypeExpr::Named(segments[0].clone(), Vec::new());
                    }
                }
                TypeExpr::Named("<error>".into(), Vec::new())
            }
            ExprKind::MethodCall {
                receiver, method, ..
            } => self.infer_method_call(receiver, method, expr.span),
            ExprKind::Field { receiver, field } => {
                let _ = self.infer_expr(receiver, None);
                let _ = field;
                TypeExpr::Bit
            }
            ExprKind::Binary { op, lhs, rhs } => self.infer_binary(*op, lhs, rhs, expected),
            ExprKind::Unary { op, expr: inner } => {
                let ty = self.infer_expr(inner, expected);
                match op {
                    UnOp::Not => TypeExpr::Bit,
                    UnOp::Neg => ty,
                }
            }
            ExprKind::Cast { expr: inner, ty } => {
                self.infer_expr(inner, None);
                ty.clone()
            }
            ExprKind::Index { base, index } => {
                self.infer_expr(index, None);
                match self.infer_expr(base, None) {
                    TypeExpr::Array(elem, _) => *elem,
                    // Bit-select on a scalar signal, e.g. `shift_reg.read()[i]`.
                    TypeExpr::UInt(_) | TypeExpr::IInt(_) | TypeExpr::Bit => TypeExpr::Bit,
                    _ => TypeExpr::Named("<error>".into(), Vec::new()),
                }
            }
            ExprKind::Array(items) => {
                let elem_expected = expected.and_then(|t| match t {
                    TypeExpr::Array(e, _) => Some((**e).clone()),
                    _ => None,
                });
                let mut elem_ty = TypeExpr::UInt(32);
                for item in items {
                    elem_ty = self.infer_expr(item, elem_expected.as_ref());
                }
                TypeExpr::Array(Box::new(elem_ty), Box::new(Expr {
                    kind: ExprKind::IntLit(items.len() as i128),
                    span: expr.span,
                }))
            }
            ExprKind::ArrayRepeat { value, count } => {
                let elem_expected = expected.and_then(|t| match t {
                    TypeExpr::Array(e, _) => Some((**e).clone()),
                    _ => None,
                });
                let elem_ty = self.infer_expr(value, elem_expected.as_ref());
                TypeExpr::Array(Box::new(elem_ty), count.clone())
            }
            ExprKind::WhenExpr { arms, otherwise } => {
                for (cond, _) in arms {
                    self.check_bool_expr(cond);
                }
                let mut ty = expected.cloned();
                for (_, value) in arms {
                    let t = self.infer_expr(value, expected);
                    if ty.is_none() {
                        ty = Some(t);
                    }
                }
                let t = self.infer_expr(otherwise, ty.as_ref().or(expected));
                ty.unwrap_or(t)
            }
            ExprKind::StructLit { path, fields } => {
                for (_, value) in fields {
                    self.infer_expr(value, None);
                }
                TypeExpr::Named(path.clone(), Vec::new())
            }
            ExprKind::Call { .. } | ExprKind::Generic { .. } => {
                TypeExpr::Named("<error>".into(), Vec::new())
            }
        }
    }

    fn infer_method_call(&mut self, receiver: &Expr, method: &str, span: Span) -> TypeExpr {
        let recv_ty = if let ExprKind::Ident(name) = &receiver.kind {
            match self.vars.get(name) {
                Some(info) => info.ty.clone(),
                None => {
                    self.error(format!("undefined signal `{name}`"), receiver.span);
                    return TypeExpr::Named("<error>".into(), Vec::new());
                }
            }
        } else {
            self.infer_expr(receiver, None)
        };
        match method {
            "read" => match recv_ty {
                TypeExpr::Clock | TypeExpr::Reset => TypeExpr::Bit,
                other => other,
            },
            "write" => {
                self.error("`.write()` is only valid as a statement", span);
                TypeExpr::Named("<error>".into(), Vec::new())
            }
            _ => {
                self.error(format!("unknown method `.{method}()`"), span);
                TypeExpr::Named("<error>".into(), Vec::new())
            }
        }
    }

    fn infer_binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr, expected: Option<&TypeExpr>) -> TypeExpr {
        match op {
            BinOp::And | BinOp::Or => {
                self.check_bool_expr(lhs);
                self.check_bool_expr(rhs);
                TypeExpr::Bit
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                let lty = self.infer_expr(lhs, None);
                self.infer_expr(rhs, Some(&lty));
                TypeExpr::Bit
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
            | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let lty = self.infer_expr(lhs, expected);
                let rty = self.infer_expr(rhs, Some(&lty));
                if !types_compatible(&lty, &rty) {
                    self.error(
                        format!(
                            "mismatched operand types: `{}` vs `{}`",
                            describe_type(&lty),
                            describe_type(&rty)
                        ),
                        lhs.span.to(rhs.span),
                    );
                }
                lty
            }
        }
    }
}

fn types_compatible(a: &TypeExpr, b: &TypeExpr) -> bool {
    a == b
}

pub fn describe_type(ty: &TypeExpr) -> String {
    match ty {
        TypeExpr::Bit => "Bit".to_string(),
        TypeExpr::Clock => "Clock".to_string(),
        TypeExpr::Reset => "Reset".to_string(),
        TypeExpr::UInt(w) => format!("u{w}"),
        TypeExpr::IInt(w) => format!("i{w}"),
        TypeExpr::Fixed(t, f) => format!("Fixed<{t}, {f}>"),
        TypeExpr::Array(t, _) => format!("[{}; _]", describe_type(t)),
        TypeExpr::In(t) => format!("In<{}>", describe_type(t)),
        TypeExpr::Out(t) => format!("Out<{}>", describe_type(t)),
        TypeExpr::InOut(t) => format!("InOut<{}>", describe_type(t)),
        TypeExpr::Reg(t) => format!("Reg<{}>", describe_type(t)),
        TypeExpr::Wire(t) => format!("Wire<{}>", describe_type(t)),
        TypeExpr::Tuple(ts) => format!(
            "({})",
            ts.iter().map(describe_type).collect::<Vec<_>>().join(", ")
        ),
        TypeExpr::Named(name, args) => {
            if args.is_empty() {
                name.clone()
            } else {
                format!("{name}<...>")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_src(src: &str) -> Vec<Diagnostic> {
        let (ast, parse_diags) = silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new(), "parse errors: {parse_diags:?}");
        let (_program, diags) = check(&ast);
        diags
    }

    #[test]
    fn counter_module_type_checks_cleanly() {
        let diags = check_src(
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
        assert_eq!(diags, Vec::new(), "{diags:?}");
    }

    #[test]
    fn catches_double_write_race() {
        let diags = check_src(
            r#"
            module M(clk: Clock, rst: Reset, a: In<Bit>, b: In<Bit>) {
                let reg_x = Reg<u8>(0);
                on clk.rising {
                    when a.read() { reg_x.write(1); }
                }
                on clk.rising {
                    when b.read() { reg_x.write(2); }
                }
            }
        "#,
        );
        assert!(diags.iter().any(|d| d.message.contains("multiple")));
    }

    #[test]
    fn catches_width_mismatch() {
        let diags = check_src(
            r#"
            module M(clk: Clock, a: In<u8>, b: Out<u16>) {
                b.write(a.read());
            }
        "#,
        );
        assert!(diags.iter().any(|d| d.message.contains("expected")));
    }

    #[test]
    fn catches_non_exhaustive_match() {
        let diags = check_src(
            r#"
            enum State { Idle, Running, Done }
            module M(clk: Clock, s: In<u8>, o: Out<u8>) {
                let state = Reg<State>(State::Idle);
                on clk.rising {
                    match state.read() {
                        State::Idle => { o.write(0); }
                        State::Running => { o.write(1); }
                    }
                }
            }
        "#,
        );
        assert!(diags
            .iter()
            .any(|d| d.message.contains("non-exhaustive") && d.message.contains("Done")));
    }

    #[test]
    fn catches_reg_write_outside_clocked_block() {
        let diags = check_src(
            r#"
            module M(clk: Clock, o: Out<u8>) {
                let r = Reg<u8>(0);
                r.write(1);
            }
        "#,
        );
        assert!(diags.iter().any(|d| d.message.contains("clocked")));
    }
}
