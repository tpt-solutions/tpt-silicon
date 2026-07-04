//! Lowers Silica IR into clean, readable Verilog-2005.

use silica_ir::*;
use std::collections::HashMap;
use std::fmt::Write as _;

pub fn emit_program(program: &IrProgram) -> String {
    let mut out = String::new();
    for module in &program.modules {
        out.push_str(&emit_module(module, &program.enums));
        out.push('\n');
    }
    out
}

pub fn emit_module(m: &IrModule, enums: &HashMap<String, EnumLayout>) -> String {
    let mut out = String::new();

    let driven_by_assign: std::collections::HashSet<&str> =
        m.assigns.iter().map(|a| a.target.as_str()).collect();
    let driven_by_process: std::collections::HashSet<&str> = m
        .processes
        .iter()
        .flat_map(|p| collect_assign_targets(&p.body))
        .collect();

    writeln!(out, "module {} (", m.name).unwrap();
    let port_lines: Vec<String> = m
        .ports
        .iter()
        .map(|port| {
            let width = port.ty.width(enums);
            let bracket = width_bracket(width);
            let dir = match port.direction {
                PortDirection::In | PortDirection::Clock | PortDirection::Reset => "input wire",
                PortDirection::Out => {
                    if driven_by_process.contains(port.name.as_str())
                        && !driven_by_assign.contains(port.name.as_str())
                    {
                        "output reg"
                    } else {
                        "output wire"
                    }
                }
                PortDirection::InOut => "inout wire",
            };
            format!("    {dir} {bracket}{}", port.name)
        })
        .collect();
    out.push_str(&port_lines.join(",\n"));
    out.push_str("\n);\n\n");

    for signal in &m.signals {
        let width = signal.ty.width(enums);
        let bracket = width_bracket(width);
        let keyword = match signal.kind {
            SignalKind::Reg => "reg",
            SignalKind::Wire => "wire",
        };
        writeln!(
            out,
            "    {keyword} {bracket}{} = {};",
            signal.name,
            emit_expr(&signal.init, enums)
        )
        .unwrap();
    }
    if !m.signals.is_empty() {
        out.push('\n');
    }

    for inst in &m.instances {
        writeln!(out, "    {} {} (", inst.module, inst.name).unwrap();
        let conns: Vec<String> = inst
            .connections
            .iter()
            .map(|(port, expr)| format!("        .{port}({})", emit_expr(expr, enums)))
            .collect();
        out.push_str(&conns.join(",\n"));
        out.push_str("\n    );\n\n");
    }

    for process in &m.processes {
        let edge = match process.edge {
            Edge::Rising => "posedge",
            Edge::Falling => "negedge",
        };
        writeln!(out, "    always @({edge} {}) begin", process.clock).unwrap();
        for stmt in &process.body {
            emit_stmt(stmt, enums, 2, &mut out, true);
        }
        out.push_str("    end\n\n");
    }

    if !m.assigns.is_empty() {
        for assign in &m.assigns {
            writeln!(
                out,
                "    assign {} = {};",
                assign.target,
                emit_expr(&assign.value, enums)
            )
            .unwrap();
        }
        out.push('\n');
    }

    out.push_str("endmodule\n");
    out
}

fn collect_assign_targets(stmts: &[IrStmt]) -> Vec<&str> {
    let mut out = Vec::new();
    for stmt in stmts {
        match stmt {
            IrStmt::Assign(a) => out.push(a.target.as_str()),
            IrStmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                out.extend(collect_assign_targets(then_branch));
                if let Some(e) = else_branch {
                    out.extend(collect_assign_targets(e));
                }
            }
            IrStmt::Case { arms, .. } => {
                for arm in arms {
                    out.extend(collect_assign_targets(&arm.body));
                }
            }
        }
    }
    out
}

fn width_bracket(width: u32) -> String {
    if width <= 1 {
        String::new()
    } else {
        format!("[{}:0] ", width - 1)
    }
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("    ");
    }
}

fn emit_stmt(stmt: &IrStmt, enums: &HashMap<String, EnumLayout>, level: usize, out: &mut String, procedural: bool) {
    match stmt {
        IrStmt::Assign(a) => {
            indent(level, out);
            let op = if procedural { "<=" } else { "=" };
            writeln!(out, "{} {op} {};", a.target, emit_expr(&a.value, enums)).unwrap();
        }
        IrStmt::If {
            cond,
            then_branch,
            else_branch,
        } => {
            indent(level, out);
            writeln!(out, "if ({}) begin", emit_expr(cond, enums)).unwrap();
            for s in then_branch {
                emit_stmt(s, enums, level + 1, out, procedural);
            }
            match else_branch {
                None => {
                    indent(level, out);
                    out.push_str("end\n");
                }
                Some(else_stmts) if else_stmts.len() == 1 => {
                    if let IrStmt::If { .. } = &else_stmts[0] {
                        indent(level, out);
                        out.push_str("end else ");
                        // Re-emit the nested if at the same level, then drop
                        // its leading indent since `end else ` already
                        // reached this column; later lines keep their
                        // absolute indentation.
                        let mut nested = String::new();
                        emit_stmt(&else_stmts[0], enums, level, &mut nested, procedural);
                        out.push_str(nested.trim_start_matches(' '));
                    } else {
                        indent(level, out);
                        out.push_str("end else begin\n");
                        for s in else_stmts {
                            emit_stmt(s, enums, level + 1, out, procedural);
                        }
                        indent(level, out);
                        out.push_str("end\n");
                    }
                }
                Some(else_stmts) => {
                    indent(level, out);
                    out.push_str("end else begin\n");
                    for s in else_stmts {
                        emit_stmt(s, enums, level + 1, out, procedural);
                    }
                    indent(level, out);
                    out.push_str("end\n");
                }
            }
        }
        IrStmt::Case { scrutinee, arms } => {
            indent(level, out);
            writeln!(out, "case ({})", emit_expr(scrutinee, enums)).unwrap();
            for arm in arms {
                indent(level + 1, out);
                match arm.discriminant {
                    Some(d) => writeln!(out, "{d}: begin").unwrap(),
                    None => writeln!(out, "default: begin").unwrap(),
                }
                for s in &arm.body {
                    emit_stmt(s, enums, level + 2, out, procedural);
                }
                indent(level + 1, out);
                out.push_str("end\n");
            }
            indent(level, out);
            out.push_str("endcase\n");
        }
    }
}

fn emit_expr(expr: &IrExpr, enums: &HashMap<String, EnumLayout>) -> String {
    match expr {
        IrExpr::IntLit(v, ty) => {
            let width = ty.width(enums).max(1);
            if *v < 0 {
                format!("-{width}'d{}", v.unsigned_abs())
            } else {
                format!("{width}'d{v}")
            }
        }
        IrExpr::BoolLit(v) => (if *v { "1'b1" } else { "1'b0" }).to_string(),
        IrExpr::Ident(name) => name.clone(),
        IrExpr::Binary { op, lhs, rhs } => {
            format!(
                "({} {} {})",
                emit_expr(lhs, enums),
                binop_str(*op),
                emit_expr(rhs, enums)
            )
        }
        IrExpr::Unary { op, expr } => {
            let sym = match op {
                UnOp::Not => "!",
                UnOp::Neg => "-",
            };
            format!("({sym}{})", emit_expr(expr, enums))
        }
        IrExpr::Cast { expr, ty } => {
            if ty.is_signed() {
                format!("$signed({})", emit_expr(expr, enums))
            } else {
                emit_expr(expr, enums)
            }
        }
        IrExpr::Index { base, index } => {
            format!("{}[{}]", emit_expr(base, enums), emit_expr(index, enums))
        }
        IrExpr::Slice { base, hi, lo } => {
            if hi == lo {
                format!("{}[{hi}]", emit_expr(base, enums))
            } else {
                format!("{}[{hi}:{lo}]", emit_expr(base, enums))
            }
        }
        IrExpr::Concat(items) => {
            let parts: Vec<String> = items.iter().map(|e| emit_expr(e, enums)).collect();
            format!("{{{}}}", parts.join(", "))
        }
        IrExpr::When { arms, otherwise } => {
            let mut expr_str = emit_expr(otherwise, enums);
            for (cond, value) in arms.iter().rev() {
                expr_str = format!(
                    "({} ? {} : {expr_str})",
                    emit_expr(cond, enums),
                    emit_expr(value, enums)
                );
            }
            expr_str
        }
    }
}

fn binop_str(op: BinOp) -> &'static str {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn compile(src: &str) -> String {
        let (ast, parse_diags) = silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new(), "parse errors: {parse_diags:?}");
        let (checked, check_diags) = silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new(), "check errors: {check_diags:?}");
        let ir = silica_ir::lower(&checked);
        emit_program(&ir)
    }

    #[test]
    fn emits_counter_verilog() {
        let verilog = compile(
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
        assert!(verilog.contains("module Counter ("));
        assert!(verilog.contains("input wire clk"));
        assert!(verilog.contains("output wire [7:0] count"));
        assert!(verilog.contains("reg [7:0] counter = 8'd0;"));
        assert!(verilog.contains("always @(posedge clk) begin"));
        assert!(verilog.contains("if (rst) begin"));
        assert!(verilog.contains("counter <= 8'd0;"));
        assert!(verilog.contains("end else if (enable) begin"));
        assert!(verilog.contains("counter <= (counter + 8'd1);"));
        assert!(verilog.contains("assign count = counter;"));
        assert!(verilog.contains("endmodule"));
    }

    #[test]
    fn emits_module_instantiation() {
        let verilog = compile(
            r#"
            module Sub(clk: Clock, a: In<u8>, b: Out<u8>) {
                b.write(a.read());
            }
            module Top(clk: Clock, x: In<u8>, y: Out<u8>) {
                let inst = Sub(clk: clk, a: x, b: y);
            }
        "#,
        );
        assert!(verilog.contains("Sub inst ("));
        assert!(verilog.contains(".clk(clk)"));
        assert!(verilog.contains(".a(x)"));
        assert!(verilog.contains(".b(y)"));
    }

    #[test]
    fn emits_case_for_enum_match() {
        let verilog = compile(
            r#"
            enum State { Idle, Running, Done }
            module M(clk: Clock, go: In<Bit>, o: Out<u8>) {
                let state = Reg<State>(State::Idle);
                on clk.rising {
                    match state.read() {
                        State::Idle => { o.write(1); }
                        State::Running => { o.write(2); }
                        State::Done => { o.write(3); }
                    }
                }
            }
        "#,
        );
        assert!(verilog.contains("case ("));
        assert!(verilog.contains("0: begin"));
        assert!(verilog.contains("1: begin"));
        assert!(verilog.contains("2: begin"));
        assert!(verilog.contains("endcase"));
    }
}
