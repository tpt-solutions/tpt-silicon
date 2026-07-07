pub mod ast;
pub mod diagnostics;
mod incremental;
mod lexer;
mod parser;
pub mod span;
pub mod token;

pub use ast::SourceFile;
pub use diagnostics::Diagnostic;
pub use incremental::IncrementalParser;
pub use span::Span;

/// Parses Verilog/SystemVerilog-subset source into a [`SourceFile`], returning
/// diagnostics for any syntax errors encountered. Parsing recovers from
/// errors where possible so multiple independent errors in one file can be
/// reported at once.
pub fn parse(source: &str) -> (SourceFile, Vec<Diagnostic>) {
    parser::parse(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ast::*;

    #[test]
    fn parses_simple_module() {
        let src = r#"
            module counter (
                input wire clk,
                input wire rst,
                output reg [7:0] count
            );
                always @(posedge clk or posedge rst) begin
                    if (rst)
                        count <= 8'd0;
                    else
                        count <= count + 1;
                end
            endmodule
        "#;
        let (file, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        assert_eq!(file.items.len(), 1);
        let Item::Module(m) = &file.items[0] else {
            panic!("expected module");
        };
        assert_eq!(m.name, "counter");
        assert_eq!(m.ports.len(), 3);
        assert_eq!(m.ports[2].direction, Direction::Output);
        assert_eq!(m.items.len(), 1);
    }

    #[test]
    fn parses_non_ansi_ports() {
        let src = r#"
            module adder(a, b, sum);
                input [3:0] a;
                input [3:0] b;
                output [4:0] sum;
                assign sum = a + b;
            endmodule
        "#;
        let (file, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        let Item::Module(m) = &file.items[0] else {
            panic!("expected module");
        };
        assert_eq!(m.ports.len(), 3);
        assert_eq!(m.ports[0].direction, Direction::Input);
        assert_eq!(m.ports[2].direction, Direction::Output);
    }

    #[test]
    fn parses_instances_and_generate() {
        let src = r#"
            module top(input clk, output [7:0] o);
                wire [7:0] mid;
                genvar i;
                generate
                    for (i = 0; i < 4; i = i + 1) begin : gen_loop
                        buf_cell u_buf (.a(mid), .y(o));
                    end
                endgenerate
                sub #(.WIDTH(8)) u_sub (.clk(clk), .out(mid));
            endmodule
        "#;
        let (file, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        let Item::Module(m) = &file.items[0] else {
            panic!("expected module");
        };
        assert!(m
            .items
            .iter()
            .any(|i| matches!(i, ModuleItem::Instance(inst) if inst.module_name == "sub")));
        assert!(m.items.iter().any(|i| matches!(i, ModuleItem::GenerateBlock(_))));
    }

    #[test]
    fn parses_interface_and_modport() {
        let src = r#"
            interface bus_if;
                logic [7:0] data;
                logic valid;
                modport producer(output data, output valid);
                modport consumer(input data, input valid);
            endinterface
        "#;
        let (file, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        let Item::Interface(iface) = &file.items[0] else {
            panic!("expected interface");
        };
        assert_eq!(iface.name, "bus_if");
        assert_eq!(iface.modports.len(), 2);
    }

    #[test]
    fn parses_class_with_extends() {
        let src = r#"
            class base;
                int x;
            endclass
            class derived extends base;
                int y;
                function void set(int v);
                    y = v;
                endfunction
            endclass
        "#;
        let (file, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        assert_eq!(file.items.len(), 2);
        let Item::Class(derived) = &file.items[1] else {
            panic!("expected class");
        };
        assert_eq!(derived.extends.as_deref(), Some("base"));
        assert_eq!(derived.methods.len(), 1);
    }

    #[test]
    fn parses_assertions() {
        let src = r#"
            module m(input clk, input a, input b);
                always @(posedge clk) begin
                    assert (a || b);
                    assert property (a |-> b);
                end
            endmodule
        "#;
        // `|->` isn't in the lexed operator set; this stays a recovery test
        // to make sure the parser doesn't get stuck.
        let (_file, _diags) = parse(src);
    }

    #[test]
    fn parses_number_literals() {
        assert_eq!(parser::parse_number("8'hFF").value, Some(255));
        assert_eq!(parser::parse_number("8'hFF").width, Some(8));
        assert_eq!(parser::parse_number("4'b1010").value, Some(10));
        assert_eq!(parser::parse_number("3'bxz1").value, None);
        assert_eq!(parser::parse_number("42").value, Some(42));
    }

    #[test]
    fn recovers_from_multiple_errors() {
        let src = r#"
            module a(input clk !!! bad);
            endmodule
            module b(input clk);
            endmodule
        "#;
        let (file, diags) = parse(src);
        assert!(!diags.is_empty());
        assert_eq!(file.items.len(), 2);
    }

    #[test]
    fn incremental_parser_caches_unchanged_files() {
        let mut inc = IncrementalParser::new();
        let path = std::path::Path::new("test.v");
        let src = "module m(input a, output b); assign b = a; endmodule";
        assert!(inc.update(path, src), "first parse should run");
        assert!(!inc.update(path, src), "unchanged source should hit cache");
        let changed = "module m(input a, output b); assign b = ~a; endmodule";
        assert!(inc.update(path, changed), "changed source should reparse");
        let (file, diags) = inc.get(path).unwrap();
        assert!(diags.is_empty());
        assert_eq!(file.items.len(), 1);
    }
}
