use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use tpt_silicon_parse::ast::*;

/// A named source file's parsed contents, as fed to [`generate_markdown`].
pub struct DocInput<'a> {
    pub name: String,
    pub file: &'a SourceFile,
}

/// Generates a single Markdown document covering every module across all
/// `inputs`: a module-hierarchy tree followed by a per-module signal table.
pub fn generate_markdown(inputs: &[DocInput]) -> String {
    let modules: Vec<&Module> = inputs
        .iter()
        .flat_map(|i| i.file.items.iter())
        .filter_map(|item| match item {
            Item::Module(m) => Some(m),
            _ => None,
        })
        .collect();

    let mut out = String::new();
    out.push_str("# Module Hierarchy\n\n");
    write_hierarchy(&mut out, &modules);

    out.push_str("\n# Modules\n");
    for m in &modules {
        write_module(&mut out, m);
    }
    out
}

fn instance_targets(m: &Module) -> Vec<&str> {
    let mut out = Vec::new();
    collect_instance_targets(&m.items, &mut out);
    out
}

fn collect_instance_targets<'a>(items: &'a [ModuleItem], out: &mut Vec<&'a str>) {
    for item in items {
        match item {
            ModuleItem::Instance(inst) => out.push(inst.module_name.as_str()),
            ModuleItem::GenerateBlock(inner) => collect_instance_targets(inner, out),
            ModuleItem::GenerateIf(gi) => {
                collect_instance_targets(&gi.then_branch, out);
                if let Some(e) = &gi.else_branch {
                    collect_instance_targets(e, out);
                }
            }
            ModuleItem::GenerateFor(gf) => collect_instance_targets(&gf.body, out),
            _ => {}
        }
    }
}

fn write_hierarchy(out: &mut String, modules: &[&Module]) {
    let instantiated: HashSet<&str> = modules.iter().flat_map(|m| instance_targets(m)).collect();
    let roots: Vec<&&Module> =
        modules.iter().filter(|m| !instantiated.contains(m.name.as_str())).collect();

    if roots.is_empty() {
        out.push_str(
            "_No top-level module found (every module here is instantiated by another)._\n",
        );
        return;
    }
    let by_name: HashMap<&str, &Module> = modules.iter().map(|m| (m.name.as_str(), *m)).collect();
    for root in roots {
        out.push_str("```\n");
        write_tree(out, root, &by_name, 0, &mut Vec::new());
        out.push_str("```\n\n");
    }
}

fn write_tree(
    out: &mut String,
    m: &Module,
    by_name: &HashMap<&str, &Module>,
    depth: usize,
    stack: &mut Vec<String>,
) {
    let indent = "  ".repeat(depth);
    let _ = writeln!(out, "{indent}{}", m.name);
    if stack.contains(&m.name) {
        return; // avoid infinite recursion on (illegal) recursive instantiation
    }
    stack.push(m.name.clone());
    for target in instance_targets(m) {
        if let Some(child) = by_name.get(target) {
            write_tree(out, child, by_name, depth + 1, stack);
        } else {
            let child_indent = "  ".repeat(depth + 1);
            let _ = writeln!(out, "{child_indent}{target} (external)");
        }
    }
    stack.pop();
}

fn write_module(out: &mut String, m: &Module) {
    let _ = writeln!(out, "\n## `{}`\n", m.name);

    if !m.params.is_empty() {
        out.push_str("### Parameters\n\n");
        out.push_str("| Name | Default |\n|---|---|\n");
        for p in &m.params {
            let default = p.default.as_ref().map(render_expr).unwrap_or_default();
            let _ = writeln!(out, "| `{}` | `{}` |", p.name, default);
        }
        out.push('\n');
    }

    out.push_str("### Ports\n\n");
    if m.ports.is_empty() {
        out.push_str("_No ports._\n\n");
    } else {
        out.push_str("| Name | Direction | Width |\n|---|---|---|\n");
        for p in &m.ports {
            let dir = match p.direction {
                Direction::Input => "input",
                Direction::Output => "output",
                Direction::Inout => "inout",
            };
            let width =
                p.ty.range
                    .as_ref()
                    .map(|(msb, lsb)| format!("[{}:{}]", render_expr(msb), render_expr(lsb)))
                    .unwrap_or_else(|| "1".to_string());
            let _ = writeln!(out, "| `{}` | {dir} | {width} |", p.name);
        }
        out.push('\n');
    }

    let instances = flatten_instances(&m.items);
    if !instances.is_empty() {
        out.push_str("### Instances\n\n");
        out.push_str("| Instance | Module |\n|---|---|\n");
        for (inst_name, module_name) in instances {
            let _ = writeln!(out, "| `{inst_name}` | `{module_name}` |");
        }
        out.push('\n');
    }

    let signals: Vec<&NetDecl> = flatten_items(&m.items)
        .into_iter()
        .filter_map(|i| match i {
            ModuleItem::NetDecl(decl) => Some(decl),
            _ => None,
        })
        .collect();
    if !signals.is_empty() {
        out.push_str("### Internal Signals\n\n");
        out.push_str("| Name | Kind | Width |\n|---|---|---|\n");
        for decl in signals {
            let kind = match decl.kind {
                NetKind::Wire => "wire",
                NetKind::Reg => "reg",
                NetKind::Logic => "logic",
                NetKind::Integer => "integer",
                NetKind::Bit => "bit",
                NetKind::Implicit => "(implicit)",
            };
            let width = decl
                .ty
                .range
                .as_ref()
                .map(|(msb, lsb)| format!("[{}:{}]", render_expr(msb), render_expr(lsb)))
                .unwrap_or_else(|| "1".to_string());
            for (name, _, _) in &decl.names {
                let _ = writeln!(out, "| `{name}` | {kind} | {width} |");
            }
        }
        out.push('\n');
    }
}

fn flatten_instances(items: &[ModuleItem]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for item in flatten_items(items) {
        if let ModuleItem::Instance(inst) = item {
            for ii in &inst.instances {
                out.push((ii.instance_name.clone(), inst.module_name.clone()));
            }
        }
    }
    out
}

fn flatten_items(items: &[ModuleItem]) -> Vec<&ModuleItem> {
    let mut out = Vec::new();
    for item in items {
        match item {
            ModuleItem::GenerateBlock(inner) => out.extend(flatten_items(inner)),
            ModuleItem::GenerateIf(gi) => {
                out.extend(flatten_items(&gi.then_branch));
                if let Some(e) = &gi.else_branch {
                    out.extend(flatten_items(e));
                }
            }
            ModuleItem::GenerateFor(gf) => out.extend(flatten_items(&gf.body)),
            other => out.push(other),
        }
    }
    out
}

fn render_expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Number(n) => n.raw.clone(),
        ExprKind::Ident(name) => name.clone(),
        ExprKind::Binary { op, lhs, rhs } => {
            format!("{} {} {}", render_expr(lhs), binop_str(*op), render_expr(rhs))
        }
        ExprKind::Unary { op, expr } => format!("{}{}", unop_str(*op), render_expr(expr)),
        _ => String::from("<expr>"),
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

fn unop_str(op: UnOp) -> &'static str {
    match op {
        UnOp::Neg => "-",
        UnOp::Not => "!",
        UnOp::BitNot => "~",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_port_and_hierarchy_tables() {
        let top_src = r#"
            module top(input clk, output [7:0] o);
                wire [7:0] mid;
                sub u_sub (.clk(clk), .out(mid));
                assign o = mid;
            endmodule
        "#;
        let sub_src = r#"
            module sub(input clk, output reg [7:0] out);
                always @(posedge clk) out <= out + 1;
            endmodule
        "#;
        let (top_file, d1) = tpt_silicon_parse::parse(top_src);
        let (sub_file, d2) = tpt_silicon_parse::parse(sub_src);
        assert!(d1.is_empty() && d2.is_empty());
        let inputs = vec![
            DocInput { name: "top.v".into(), file: &top_file },
            DocInput { name: "sub.v".into(), file: &sub_file },
        ];
        let md = generate_markdown(&inputs);
        assert!(md.contains("# Module Hierarchy"));
        assert!(md.contains("top"));
        assert!(md.contains("sub"));
        assert!(md.contains("## `top`"));
        assert!(md.contains("| `clk` | input | 1 |"));
        assert!(md.contains("| `u_sub` | `sub` |"));
    }
}
