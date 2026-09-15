use crate::config::Config;
use std::fmt::Write as _;
use tpt_silica_parse::ast::*;

pub fn format_ast(ast: &Ast, config: &Config) -> String {
    let mut p = Printer::new(config);
    for (i, item) in ast.items.iter().enumerate() {
        if i > 0 {
            p.out.push('\n');
        }
        p.print_item(item);
    }
    p.out
}

struct Printer<'a> {
    out: String,
    depth: usize,
    config: &'a Config,
}

impl<'a> Printer<'a> {
    fn new(config: &'a Config) -> Self {
        Printer { out: String::new(), depth: 0, config }
    }

    fn indent(&self) -> String {
        if self.config.use_tabs {
            "\t".repeat(self.depth)
        } else {
            " ".repeat(self.depth * self.config.indent_width)
        }
    }

    fn line(&mut self, s: impl AsRef<str>) {
        let ind = self.indent();
        let _ = writeln!(self.out, "{ind}{}", s.as_ref());
    }

    fn print_item(&mut self, item: &Item) {
        match item {
            Item::Module(m) => self.print_module(m),
            Item::Enum(e) => self.print_enum(e),
            Item::Struct(s) => self.print_struct(s),
            Item::Trait(t) => self.print_trait(t),
            Item::Impl(i) => self.print_impl(i),
        }
    }

    fn print_module(&mut self, m: &ModuleDef) {
        if m.generics.is_empty() {
            self.line(format!("module {}(", m.name));
        } else {
            self.line(format!("module {}<{}>(", m.name, self.generic_params(&m.generics)));
        }
        self.depth += 1;
        self.print_ports(&m.ports);
        self.depth -= 1;
        self.line(") {");
        if !m.where_clause.is_empty() {
            self.depth += 1;
            let bounds: Vec<String> = m.where_clause.iter().map(|e| self.expr(e, true)).collect();
            self.line(format!("where {}", bounds.join(", ")));
            self.depth -= 1;
        }
        self.depth += 1;
        for stmt in &m.body {
            self.print_stmt(stmt);
        }
        self.depth -= 1;
        self.line("}");
    }

    fn print_ports(&mut self, ports: &[Port]) {
        for (i, p) in ports.iter().enumerate() {
            let comma = if i + 1 < ports.len() { "," } else { "" };
            let ty = self.type_expr(&p.ty);
            self.line(format!("{}: {}{comma}", p.name, ty));
        }
    }

    fn print_enum(&mut self, e: &EnumDef) {
        if e.generics.is_empty() {
            self.line(format!("enum {} {{", e.name));
        } else {
            self.line(format!("enum {}<{}> {{", e.name, self.generic_params(&e.generics)));
        }
        self.depth += 1;
        for (i, v) in e.variants.iter().enumerate() {
            let comma = if i + 1 < e.variants.len() { "," } else { "" };
            match &v.kind {
                VariantKind::Unit => self.line(format!("{}{comma}", v.name)),
                VariantKind::Tuple(tys) => {
                    let tys_str: Vec<String> = tys.iter().map(|t| self.type_expr(t)).collect();
                    self.line(format!("{}({}){comma}", v.name, tys_str.join(", ")));
                }
                VariantKind::Struct(fields) => {
                    self.line(format!("{} {{", v.name));
                    self.depth += 1;
                    for (j, (name, ty)) in fields.iter().enumerate() {
                        let comma = if j + 1 < fields.len() { "," } else { "" };
                        self.line(format!("{}: {}{comma}", name, self.type_expr(ty)));
                    }
                    self.depth -= 1;
                    self.line(format!("}}{comma}"));
                }
            }
        }
        self.depth -= 1;
        self.line("}");
    }

    fn print_struct(&mut self, s: &StructDef) {
        if s.generics.is_empty() {
            self.line(format!("struct {} {{", s.name));
        } else {
            self.line(format!("struct {}<{}> {{", s.name, self.generic_params(&s.generics)));
        }
        self.depth += 1;
        for (i, (name, ty)) in s.fields.iter().enumerate() {
            let comma = if i + 1 < s.fields.len() { "," } else { "" };
            self.line(format!("{}: {}{comma}", name, self.type_expr(ty)));
        }
        self.depth -= 1;
        self.line("}");
    }

    fn print_trait(&mut self, t: &TraitDef) {
        self.line(format!("trait {} {{}}", t.name));
    }

    fn print_impl(&mut self, i: &ImplBlock) {
        match &i.trait_name {
            Some(trait_name) => {
                self.line(format!("impl {} for {} {{}}", trait_name, i.type_name));
            }
            None => {
                self.line(format!("impl {} {{}}", i.type_name));
            }
        }
    }

    fn print_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let { name, ty, value, .. } => match ty {
                Some(t) => {
                    self.line(format!(
                        "let {}: {} = {};",
                        name,
                        self.type_expr(t),
                        self.expr(value, true)
                    ));
                }
                None => {
                    self.line(format!("let {} = {};", name, self.expr(value, true)));
                }
            },
            Stmt::On { clock, edge, body, .. } => {
                let edge_str = match edge {
                    Edge::Rising => "rising",
                    Edge::Falling => "falling",
                };
                self.line(format!("on {}.{} {{", self.expr(clock, true), edge_str));
                self.depth += 1;
                for s in body {
                    self.print_stmt(s);
                }
                self.depth -= 1;
                self.line("}");
            }
            Stmt::When { arms, otherwise, .. } => {
                self.print_when(arms, otherwise);
            }
            Stmt::Match { scrutinee, arms, .. } => {
                self.line(format!("match {} {{", self.expr(scrutinee, true)));
                self.depth += 1;
                for arm in arms {
                    let pat = self.pattern(&arm.pattern);
                    self.line(format!("{} => {{", pat));
                    self.depth += 1;
                    for s in &arm.body {
                        self.print_stmt(s);
                    }
                    self.depth -= 1;
                    self.line("}");
                }
                self.depth -= 1;
                self.line("}");
            }
            Stmt::Expr { expr, .. } => {
                self.line(format!("{};", self.expr(expr, true)));
            }
        }
    }

    fn print_when(&mut self, arms: &[(Expr, Vec<Stmt>)], otherwise: &Option<Vec<Stmt>>) {
        for (i, (cond, body)) in arms.iter().enumerate() {
            if i == 0 {
                self.line(format!("when {} {{", self.expr(cond, true)));
            } else {
                self.line(format!("otherwise when {} {{", self.expr(cond, true)));
            }
            self.depth += 1;
            for s in body {
                self.print_stmt(s);
            }
            self.depth -= 1;
            self.line("}");
        }
        if let Some(body) = otherwise {
            self.line("otherwise {");
            self.depth += 1;
            for s in body {
                self.print_stmt(s);
            }
            self.depth -= 1;
            self.line("}");
        }
    }

    fn pattern(&self, p: &Pattern) -> String {
        match p {
            Pattern::Wildcard => "_".to_string(),
            Pattern::Ident(name) => name.clone(),
            Pattern::IntLit(n) => format!("{n}"),
            Pattern::BoolLit(b) => format!("{b}"),
            Pattern::Variant { path, fields } => match fields {
                VariantPatternFields::Unit => path.clone(),
                VariantPatternFields::Tuple(pats) => {
                    let pats_str: Vec<String> = pats.iter().map(|p| self.pattern(p)).collect();
                    format!("{path}({})", pats_str.join(", "))
                }
                VariantPatternFields::Struct(fields) => {
                    let fields_str: Vec<String> = fields
                        .iter()
                        .map(|(name, pat)| format!("{}: {}", name, self.pattern(pat)))
                        .collect();
                    format!("{path} {{ {} }}", fields_str.join(", "))
                }
            },
        }
    }

    fn type_expr(&self, ty: &TypeExpr) -> String {
        match ty {
            TypeExpr::Bit => "Bit".to_string(),
            TypeExpr::Clock => "Clock".to_string(),
            TypeExpr::Reset => "Reset".to_string(),
            TypeExpr::UInt(w) => format!("u{w}"),
            TypeExpr::IInt(w) => format!("i{w}"),
            TypeExpr::Fixed(hi, lo) => format!("Fixed<{hi},{lo}>"),
            TypeExpr::Array(inner, len) => {
                format!("{}[{}]", self.type_expr(inner), self.expr(len, true))
            }
            TypeExpr::In(t) => format!("In<{}>", self.type_expr(t)),
            TypeExpr::Out(t) => format!("Out<{}>", self.type_expr(t)),
            TypeExpr::InOut(t) => format!("InOut<{}>", self.type_expr(t)),
            TypeExpr::Reg(t) => format!("Reg<{}>", self.type_expr(t)),
            TypeExpr::Wire(t) => format!("Wire<{}>", self.type_expr(t)),
            TypeExpr::Tuple(tys) => {
                let tys_str: Vec<String> = tys.iter().map(|t| self.type_expr(t)).collect();
                format!("({})", tys_str.join(", "))
            }
            TypeExpr::Named(name, args) => {
                if args.is_empty() {
                    name.clone()
                } else {
                    let args_str: Vec<String> = args.iter().map(|a| self.type_arg(a)).collect();
                    format!("{name}<{}>", args_str.join(", "))
                }
            }
        }
    }

    fn type_arg(&self, arg: &TypeArg) -> String {
        match arg {
            TypeArg::Type(ty) => self.type_expr(ty),
            TypeArg::Const(e) => self.expr(e, true),
        }
    }

    fn generic_params(&self, params: &[GenericParam]) -> String {
        let parts: Vec<String> = params
            .iter()
            .map(|p| match &p.bound {
                GenericBound::None => p.name.clone(),
                GenericBound::Trait(name) => format!("{}: {}", p.name, name),
                GenericBound::WidthRange(lo, hi) => {
                    format!("{}: {}..{}", p.name, self.type_expr(lo), self.type_expr(hi))
                }
                GenericBound::Const(ty) => format!("{}: {}", p.name, self.type_expr(ty)),
            })
            .collect();
        parts.join(", ")
    }

    fn expr(&self, e: &Expr, top: bool) -> String {
        let s = match &e.kind {
            ExprKind::IntLit(n) => format!("{n}"),
            ExprKind::FloatLit(f) => format!("{f}"),
            ExprKind::BoolLit(b) => format!("{b}"),
            ExprKind::Ident(name) => name.clone(),
            ExprKind::MethodCall { receiver, method, args } => {
                let args_str: Vec<String> = args.iter().map(|a| self.expr(a, true)).collect();
                format!("{}.{}({})", self.expr(receiver, false), method, args_str.join(", "))
            }
            ExprKind::Field { receiver, field } => {
                format!("{}.{}", self.expr(receiver, false), field)
            }
            ExprKind::Call { callee, args } => {
                let args_str: Vec<String> = args.iter().map(|a| self.call_arg(a)).collect();
                format!("{}({})", self.expr(callee, false), args_str.join(", "))
            }
            ExprKind::Generic { base, args } => {
                let args_str: Vec<String> = args.iter().map(|a| self.type_arg(a)).collect();
                format!("{}<{}>", self.expr(base, false), args_str.join(", "))
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let expr_str = format!(
                    "{} {} {}",
                    self.expr(lhs, false),
                    self.binop_str(*op),
                    self.expr(rhs, false)
                );
                if !top {
                    format!("({expr_str})")
                } else {
                    expr_str
                }
            }
            ExprKind::Unary { op, expr } => {
                format!("{}{}", self.unop_str(*op), self.expr(expr, false))
            }
            ExprKind::Cast { expr, ty } => {
                format!("{} as {}", self.expr(expr, false), self.type_expr(ty))
            }
            ExprKind::Index { base, index } => {
                format!("{}[{}]", self.expr(base, false), self.expr(index, false))
            }
            ExprKind::Array(elems) => {
                let elems_str: Vec<String> = elems.iter().map(|e| self.expr(e, true)).collect();
                format!("[{}]", elems_str.join(", "))
            }
            ExprKind::ArrayRepeat { value, count } => {
                format!("[{}; {}]", self.expr(value, true), self.expr(count, true))
            }
            ExprKind::WhenExpr { arms, otherwise } => {
                let mut out = String::from("when ");
                for (i, (cond, val)) in arms.iter().enumerate() {
                    if i > 0 {
                        out.push_str(" otherwise when ");
                    }
                    out.push_str(&format!(
                        "{} {{ {} }}",
                        self.expr(cond, true),
                        self.expr(val, true)
                    ));
                }
                out.push_str(&format!(" otherwise {{ {} }}", self.expr(otherwise, true)));
                out
            }
            ExprKind::StructLit { path, fields } => {
                let fields_str: Vec<String> = fields
                    .iter()
                    .map(|(name, val)| format!("{}: {}", name, self.expr(val, true)))
                    .collect();
                format!("{path} {{ {} }}", fields_str.join(", "))
            }
            ExprKind::Path(parts) => parts.join("::"),
        };
        s
    }

    fn call_arg(&self, arg: &CallArg) -> String {
        match arg {
            CallArg::Positional(e) => self.expr(e, true),
            CallArg::Named(name, e) => format!("{}: {}", name, self.expr(e, true)),
        }
    }

    fn binop_str(&self, op: BinOp) -> &'static str {
        match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Gt => ">",
            BinOp::Le => "<=",
            BinOp::Ge => ">=",
        }
    }

    fn unop_str(&self, op: UnOp) -> &'static str {
        match op {
            UnOp::Not => "!",
            UnOp::Neg => "-",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn fmt(src: &str) -> String {
        let (ast, diags) = tpt_silica_parse::parse(src);
        assert!(diags.is_empty(), "parse errors: {diags:?}");
        format_ast(&ast, &Config::default())
    }

    #[test]
    fn formats_counter_module() {
        let src = r#"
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
        "#;
        let out = fmt(src);
        assert!(out.contains("module Counter("));
        assert!(out.contains("clk: Clock,"));
        assert!(out.contains("let counter = Reg<u8>(0);"));
        assert!(out.contains("on clk.rising {"));
        assert!(out.contains("when rst.read() {"));
        assert!(out.contains("otherwise when enable.read() {"));
    }

    #[test]
    fn formats_enum() {
        let src = r#"
            enum State {
                Idle,
                Read(u8),
                Write { addr: u16, data: u32 },
            }
        "#;
        let out = fmt(src);
        assert!(out.contains("enum State {"));
        assert!(out.contains("Idle,"));
        assert!(out.contains("Read(u8),"));
        assert!(out.contains("Write {"));
        assert!(out.contains("addr: u16,"));
    }

    #[test]
    fn formats_generic_module() {
        let src = r#"
            module Fifo<T: Sized, depth: u32>(
                clk: Clock,
            ) {
            }
        "#;
        let out = fmt(src);
        assert!(out.contains("module Fifo<T: Sized, depth: u32>("));
    }

    #[test]
    fn formatting_is_idempotent() {
        let src = "module M(clk: Clock) {\n    let x = Reg<u8>(0);\n}\n";
        let once = fmt(src);
        let (ast2, _) = tpt_silica_parse::parse(&once);
        let twice = format_ast(&ast2, &Config::default());
        assert_eq!(once, twice);
    }
}
