use crate::config::Config;
use std::fmt::Write as _;
use tpt_silicon_parse::ast::*;

pub fn format_source_file(file: &SourceFile, config: &Config) -> String {
    let mut p = Printer::new(config);
    for (i, item) in file.items.iter().enumerate() {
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

    // ---- Items ----

    fn print_item(&mut self, item: &Item) {
        match item {
            Item::Module(m) => self.print_module(m),
            Item::Interface(i) => self.print_interface(i),
            Item::Class(c) => self.print_class(c),
        }
    }

    fn print_module(&mut self, m: &Module) {
        if m.params.is_empty() {
            self.line(format!("module {} (", m.name));
        } else {
            self.line(format!("module {} #(", m.name));
            self.depth += 1;
            self.print_param_list(&m.params);
            self.depth -= 1;
            self.line(") (");
        }
        self.depth += 1;
        self.print_port_list(&m.ports);
        self.depth -= 1;
        self.line(");");
        self.out.push('\n');
        self.depth += 1;
        for item in &m.items {
            self.print_module_item(item);
        }
        self.depth -= 1;
        self.line("endmodule");
    }

    fn print_param_list(&mut self, params: &[ParamDecl]) {
        for (i, p) in params.iter().enumerate() {
            let comma = if i + 1 < params.len() { "," } else { "" };
            match &p.default {
                Some(d) => {
                    self.line(format!("parameter {} = {}{comma}", p.name, self.expr(d, true)))
                }
                None => self.line(format!("parameter {}{comma}", p.name)),
            }
        }
    }

    fn print_port_list(&mut self, ports: &[PortDecl]) {
        for (i, p) in ports.iter().enumerate() {
            let comma = if i + 1 < ports.len() { "," } else { "" };
            let dir = match p.direction {
                Direction::Input => "input",
                Direction::Output => "output",
                Direction::Inout => "inout",
            };
            let ty = self.data_type(&p.ty);
            self.line(format!("{dir} {ty}{}{comma}", p.name));
        }
    }

    fn print_interface(&mut self, iface: &Interface) {
        self.line(format!("interface {};", iface.name));
        self.depth += 1;
        for item in &iface.items {
            self.print_module_item(item);
        }
        for mp in &iface.modports {
            let sigs: Vec<String> = mp
                .signals
                .iter()
                .map(|(d, n)| {
                    let dir = match d {
                        Direction::Input => "input",
                        Direction::Output => "output",
                        Direction::Inout => "inout",
                    };
                    format!("{dir} {n}")
                })
                .collect();
            self.line(format!("modport {}({});", mp.name, sigs.join(", ")));
        }
        self.depth -= 1;
        self.line("endinterface");
    }

    fn print_class(&mut self, c: &Class) {
        match &c.extends {
            Some(base) => self.line(format!("class {} extends {};", c.name, base)),
            None => self.line(format!("class {};", c.name)),
        }
        self.depth += 1;
        for f in &c.fields {
            let ty = self.data_type(&f.ty);
            self.line(format!("{ty}{};", f.name));
        }
        for f in &c.methods {
            self.print_function(f);
        }
        self.depth -= 1;
        self.line("endclass");
    }

    // ---- Module items ----

    fn print_module_item(&mut self, item: &ModuleItem) {
        match item {
            ModuleItem::NetDecl(decl) => self.print_net_decl(decl),
            ModuleItem::Param(p) => match &p.default {
                Some(d) => {
                    let kw = if p.is_local { "localparam" } else { "parameter" };
                    self.line(format!("{kw} {} = {};", p.name, self.expr(d, true)));
                }
                None => self.line(format!("parameter {};", p.name)),
            },
            ModuleItem::ContinuousAssign(a) => {
                self.line(format!(
                    "assign {} = {};",
                    self.expr(&a.lhs, true),
                    self.expr(&a.rhs, true)
                ));
            }
            ModuleItem::AlwaysBlock(ab) => self.print_always(ab),
            ModuleItem::InitialBlock(s) => {
                self.line("initial");
                self.print_statement(s);
            }
            ModuleItem::FinalBlock(s) => {
                self.line("final");
                self.print_statement(s);
            }
            ModuleItem::Instance(inst) => self.print_instance(inst),
            ModuleItem::GenerateBlock(items) => {
                self.line("generate");
                self.depth += 1;
                for i in items {
                    self.print_module_item(i);
                }
                self.depth -= 1;
                self.line("endgenerate");
            }
            ModuleItem::GenerateIf(gi) => self.print_generate_if(gi),
            ModuleItem::GenerateFor(gf) => self.print_generate_for(gf),
            ModuleItem::Function(f) => self.print_function(f),
            ModuleItem::Task(t) => self.print_task(t),
            ModuleItem::Assertion(a) => self.print_assertion(a),
            ModuleItem::Genvar(names) => self.line(format!("genvar {};", names.join(", "))),
            ModuleItem::Typedef(t) => {
                let ty = self.data_type(&t.ty);
                self.line(format!("typedef {ty}{};", t.name));
            }
        }
    }

    fn print_net_decl(&mut self, decl: &NetDecl) {
        let ty = self.data_type(&decl.ty);
        let names: Vec<String> = decl
            .names
            .iter()
            .map(|(name, dims, init)| {
                let dims_str: String = dims
                    .iter()
                    .map(|(a, b)| format!("[{}:{}]", self.expr(a, true), self.expr(b, true)))
                    .collect();
                match init {
                    Some(e) => format!("{name}{dims_str} = {}", self.expr(e, true)),
                    None => format!("{name}{dims_str}"),
                }
            })
            .collect();
        self.line(format!("{ty}{};", names.join(", ")));
    }

    fn print_always(&mut self, ab: &AlwaysBlock) {
        let kind = if self.config.modernize_always { modernized_kind(ab) } else { ab.kind };
        let kw = match kind {
            AlwaysKind::Always => "always",
            AlwaysKind::AlwaysComb => "always_comb",
            AlwaysKind::AlwaysFF => "always_ff",
            AlwaysKind::AlwaysLatch => "always_latch",
        };
        let sens = self.sensitivity(&ab.sensitivity);
        if sens.is_empty() {
            self.line(kw);
        } else {
            self.line(format!("{kw} {sens}"));
        }
        self.print_statement(&ab.body);
    }

    fn sensitivity(&self, sens: &Sensitivity) -> String {
        match sens {
            Sensitivity::None => String::new(),
            Sensitivity::Star => "@(*)".to_string(),
            Sensitivity::List(items) => {
                let parts: Vec<String> = items
                    .iter()
                    .map(|si| match si.edge {
                        Some(Edge::Posedge) => format!("posedge {}", self.expr(&si.expr, true)),
                        Some(Edge::Negedge) => format!("negedge {}", self.expr(&si.expr, true)),
                        None => self.expr(&si.expr, true),
                    })
                    .collect();
                format!("@({})", parts.join(" or "))
            }
        }
    }

    fn print_instance(&mut self, inst: &Instance) {
        let overrides = if inst.param_overrides.is_empty() {
            String::new()
        } else {
            let parts: Vec<String> = inst
                .param_overrides
                .iter()
                .map(|(name, val)| match name {
                    Some(n) => format!(".{n}({})", self.expr(val, true)),
                    None => self.expr(val, true),
                })
                .collect();
            format!(" #({})", parts.join(", "))
        };
        for ii in &inst.instances {
            self.line(format!("{}{overrides} {} (", inst.module_name, ii.instance_name));
            self.depth += 1;
            for (i, (name, expr)) in ii.connections.iter().enumerate() {
                let comma = if i + 1 < ii.connections.len() { "," } else { "" };
                let value = expr.as_ref().map(|e| self.expr(e, true)).unwrap_or_default();
                match name {
                    Some(n) => self.line(format!(".{n}({value}){comma}")),
                    None => self.line(format!("{value}{comma}")),
                }
            }
            self.depth -= 1;
            self.line(");");
        }
    }

    fn print_generate_if(&mut self, gi: &GenerateIf) {
        self.line(format!("if ({})", self.expr(&gi.cond, true)));
        self.line("begin");
        self.depth += 1;
        for i in &gi.then_branch {
            self.print_module_item(i);
        }
        self.depth -= 1;
        if let Some(else_branch) = &gi.else_branch {
            self.line("end else begin");
            self.depth += 1;
            for i in else_branch {
                self.print_module_item(i);
            }
            self.depth -= 1;
        }
        self.line("end");
    }

    fn print_generate_for(&mut self, gf: &GenerateFor) {
        let label = gf.block_name.as_deref().map(|n| format!(": {n}")).unwrap_or_default();
        self.line(format!(
            "for ({} = {}; {}; {}) begin{label}",
            gf.var,
            self.expr(&gf.init, true),
            self.expr(&gf.cond, true),
            self.stmt_inline(&gf.step),
        ));
        self.depth += 1;
        for i in &gf.body {
            self.print_module_item(i);
        }
        self.depth -= 1;
        self.line("end");
    }

    fn print_function(&mut self, f: &Function) {
        let ret = self.data_type(&f.return_ty);
        self.line(format!("function {ret}{} (", f.name));
        self.depth += 1;
        self.print_port_list(&f.ports);
        self.depth -= 1;
        self.line(");");
        self.depth += 1;
        self.print_statement_body(&f.body);
        self.depth -= 1;
        self.line("endfunction");
    }

    fn print_task(&mut self, t: &Task) {
        self.line(format!("task {} (", t.name));
        self.depth += 1;
        self.print_port_list(&t.ports);
        self.depth -= 1;
        self.line(");");
        self.depth += 1;
        self.print_statement_body(&t.body);
        self.depth -= 1;
        self.line("endtask");
    }

    fn print_assertion(&mut self, a: &Assertion) {
        let kw = match a.kind {
            AssertKind::Assert => "assert",
            AssertKind::Assume => "assume",
            AssertKind::Cover => "cover",
        };
        let prop = if a.is_concurrent { " property" } else { "" };
        self.line(format!("{kw}{prop} ({});", self.expr(&a.cond, true)));
    }

    // ---- Statements ----

    fn print_statement(&mut self, stmt: &Statement) {
        match stmt {
            Statement::Block(stmts, _) => {
                self.line("begin");
                self.depth += 1;
                self.print_statement_body(stmt);
                let _ = stmts;
                self.depth -= 1;
                self.line("end");
            }
            other => {
                self.depth += 1;
                self.print_single_statement(other);
                self.depth -= 1;
            }
        }
    }

    fn print_statement_body(&mut self, stmt: &Statement) {
        if let Statement::Block(stmts, _) = stmt {
            for s in stmts {
                self.print_single_statement(s);
            }
        } else {
            self.print_single_statement(stmt);
        }
    }

    fn print_single_statement(&mut self, stmt: &Statement) {
        match stmt {
            Statement::Block(_, _) => self.print_statement(stmt),
            Statement::Assign { op, lhs, rhs, .. } => {
                let opc = match op {
                    AssignOp::Blocking => "=",
                    AssignOp::NonBlocking => "<=",
                };
                self.line(format!("{} {opc} {};", self.expr(lhs, true), self.expr(rhs, true)));
            }
            Statement::If { .. } => self.print_if(stmt, "if"),
            Statement::Case { kind, scrutinee, arms, .. } => {
                let kw = match kind {
                    CaseKind::Case => "case",
                    CaseKind::CaseX => "casex",
                    CaseKind::CaseZ => "casez",
                };
                self.line(format!("{kw} ({})", self.expr(scrutinee, true)));
                self.depth += 1;
                for arm in arms {
                    let label = if arm.is_default {
                        "default".to_string()
                    } else {
                        arm.labels.iter().map(|l| self.expr(l, true)).collect::<Vec<_>>().join(", ")
                    };
                    self.line(format!("{label}: "));
                    self.depth += 1;
                    self.print_single_statement(&arm.body);
                    self.depth -= 1;
                }
                self.depth -= 1;
                self.line("endcase");
            }
            Statement::For { init, cond, step, body, .. } => {
                self.line(format!(
                    "for ({}; {}; {})",
                    self.stmt_inline(init),
                    self.expr(cond, true),
                    self.stmt_inline(step)
                ));
                self.print_branch(body);
            }
            Statement::While { cond, body, .. } => {
                self.line(format!("while ({})", self.expr(cond, true)));
                self.print_branch(body);
            }
            Statement::Repeat { count, body, .. } => {
                self.line(format!("repeat ({})", self.expr(count, true)));
                self.print_branch(body);
            }
            Statement::Forever { body, .. } => {
                self.line("forever");
                self.print_branch(body);
            }
            Statement::VarDecl { decl, .. } => self.print_net_decl(decl),
            Statement::Call { name, args, .. } => {
                let args_str =
                    args.iter().map(|a| self.expr(a, true)).collect::<Vec<_>>().join(", ");
                if args.is_empty() {
                    self.line(format!("{name};"));
                } else {
                    self.line(format!("{name}({args_str});"));
                }
            }
            Statement::Disable { target, .. } => self.line(format!("disable {target};")),
            Statement::Return { value, .. } => match value {
                Some(v) => self.line(format!("return {};", self.expr(v, true))),
                None => self.line("return;"),
            },
            Statement::Timing { delay, sensitivity, body, .. } => {
                if let Some(d) = delay {
                    self.line(format!("#{}", self.expr(d, true)));
                } else if let Some(s) = sensitivity {
                    self.line(self.sensitivity(s));
                }
                self.print_single_statement(body);
            }
            Statement::Assertion(a) => self.print_assertion(a),
            Statement::Empty(_) => self.line(";"),
        }
    }

    fn print_branch(&mut self, stmt: &Statement) {
        match stmt {
            Statement::Block(stmts, _) => {
                self.line("begin");
                self.depth += 1;
                for s in stmts {
                    self.print_single_statement(s);
                }
                self.depth -= 1;
                self.line("end");
            }
            other => {
                self.depth += 1;
                self.print_single_statement(other);
                self.depth -= 1;
            }
        }
    }

    fn print_if(&mut self, stmt: &Statement, keyword: &str) {
        let Statement::If { cond, then_branch, else_branch, .. } = stmt else { unreachable!() };
        self.line(format!("{keyword} ({})", self.expr(cond, true)));
        self.print_branch(then_branch);
        if let Some(e) = else_branch {
            match e.as_ref() {
                Statement::If { .. } => self.print_if(e, "else if"),
                _ => {
                    self.line("else");
                    self.print_branch(e);
                }
            }
        }
    }

    /// Renders a statement as a single inline fragment, used for `for(init; cond; step)` headers.
    fn stmt_inline(&self, stmt: &Statement) -> String {
        match stmt {
            Statement::Assign { op, lhs, rhs, .. } => {
                let opc = match op {
                    AssignOp::Blocking => "=",
                    AssignOp::NonBlocking => "<=",
                };
                format!("{} {opc} {}", self.expr(lhs, true), self.expr(rhs, true))
            }
            _ => String::new(),
        }
    }

    // ---- Types & expressions ----

    fn data_type(&self, ty: &DataType) -> String {
        let mut out = String::new();
        let kw = match ty.kind {
            NetKind::Wire => "wire ",
            NetKind::Reg => "reg ",
            NetKind::Logic => "logic ",
            NetKind::Integer => "integer ",
            NetKind::Bit => "bit ",
            NetKind::Implicit => "",
        };
        out.push_str(kw);
        if ty.signed {
            out.push_str("signed ");
        }
        if let Some((msb, lsb)) = &ty.range {
            let _ = write!(out, "[{}:{}] ", self.expr(msb, true), self.expr(lsb, true));
        }
        out
    }

    fn expr(&self, e: &Expr, top: bool) -> String {
        let s = match &e.kind {
            ExprKind::Number(n) => n.raw.clone(),
            ExprKind::Ident(name) => name.clone(),
            ExprKind::SysCall { name, args } => {
                if args.is_empty() {
                    name.clone()
                } else {
                    format!(
                        "{name}({})",
                        args.iter().map(|a| self.expr(a, true)).collect::<Vec<_>>().join(", ")
                    )
                }
            }
            ExprKind::Concat(items) => format!(
                "{{{}}}",
                items.iter().map(|a| self.expr(a, true)).collect::<Vec<_>>().join(", ")
            ),
            ExprKind::Replicate { count, value } => {
                format!("{{{}{{{}}}}}", self.expr(count, true), self.expr(value, true))
            }
            ExprKind::Index { base, index } => {
                format!("{}[{}]", self.expr(base, true), self.expr(index, true))
            }
            ExprKind::PartSelect { base, msb, lsb } => format!(
                "{}[{}:{}]",
                self.expr(base, true),
                self.expr(msb, true),
                self.expr(lsb, true)
            ),
            ExprKind::IndexedPartSelect { base, start, width, plus } => {
                let op = if *plus { "+:" } else { "-:" };
                format!(
                    "{}[{}{op}{}]",
                    self.expr(base, true),
                    self.expr(start, true),
                    self.expr(width, true)
                )
            }
            ExprKind::Field { base, field } => format!("{}.{field}", self.expr(base, true)),
            ExprKind::Call { name, args } => format!(
                "{name}({})",
                args.iter().map(|a| self.expr(a, true)).collect::<Vec<_>>().join(", ")
            ),
            ExprKind::Unary { op, expr } => format!("{}{}", unop_str(*op), self.expr(expr, false)),
            ExprKind::Binary { op, lhs, rhs } => {
                format!("{} {} {}", self.expr(lhs, false), binop_str(*op), self.expr(rhs, false))
            }
            ExprKind::Ternary { cond, then_branch, else_branch } => format!(
                "{} ? {} : {}",
                self.expr(cond, false),
                self.expr(then_branch, false),
                self.expr(else_branch, false)
            ),
        };
        if !top && matches!(e.kind, ExprKind::Binary { .. } | ExprKind::Ternary { .. }) {
            format!("({s})")
        } else {
            s
        }
    }
}

fn modernized_kind(ab: &AlwaysBlock) -> AlwaysKind {
    if ab.kind != AlwaysKind::Always {
        return ab.kind;
    }
    match &ab.sensitivity {
        Sensitivity::Star => AlwaysKind::AlwaysComb,
        Sensitivity::List(items) if items.iter().any(|i| i.edge.is_some()) => AlwaysKind::AlwaysFF,
        _ => ab.kind,
    }
}

fn unop_str(op: UnOp) -> &'static str {
    match op {
        UnOp::Not => "!",
        UnOp::BitNot => "~",
        UnOp::Neg => "-",
        UnOp::Plus => "+",
        UnOp::AndReduce => "&",
        UnOp::NandReduce => "~&",
        UnOp::OrReduce => "|",
        UnOp::NorReduce => "~|",
        UnOp::XorReduce => "^",
        UnOp::XnorReduce => "^~",
    }
}

fn binop_str(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::LogAnd => "&&",
        BinOp::LogOr => "||",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::BitXnor => "^~",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::CaseEq => "===",
        BinOp::CaseNe => "!==",
        BinOp::Lt => "<",
        BinOp::Gt => ">",
        BinOp::Le => "<=",
        BinOp::Ge => ">=",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::ShlArith => "<<<",
        BinOp::ShrArith => ">>>",
    }
}
