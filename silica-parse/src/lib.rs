pub mod ast;
pub mod diagnostics;
mod lexer;
mod parser;
pub mod span;
pub mod token;

pub use ast::Ast;
pub use diagnostics::Diagnostic;
pub use span::Span;

/// Parses Silica source into an AST, returning diagnostics for any syntax
/// errors encountered. Parsing recovers from errors where possible so that
/// multiple independent errors in one file can be reported at once.
pub fn parse(source: &str) -> (Ast, Vec<Diagnostic>) {
    parser::parse(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ast::*;

    #[test]
    fn parses_counter_module() {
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
        let (ast, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        assert_eq!(ast.items.len(), 1);
        let Item::Module(m) = &ast.items[0] else {
            panic!("expected module");
        };
        assert_eq!(m.name, "Counter");
        assert_eq!(m.ports.len(), 4);
        assert_eq!(m.ports[0].ty, TypeExpr::Clock);
        assert_eq!(m.ports[2].ty, TypeExpr::In(Box::new(TypeExpr::Bit)));
        assert_eq!(m.body.len(), 3);
    }

    #[test]
    fn parses_enum_and_match_exhaustiveness_shape() {
        let src = r#"
            enum State {
                Idle,
                Read(u8),
                Write { addr: u16, data: u32 },
            }

            module M(clk: Clock, rst: Reset, s: In<u8>, o: Out<u8>) {
                let state = Reg<State>(State::Idle);
                on clk.rising {
                    match state.read() {
                        State::Idle => { o.write(0); }
                        State::Read(addr) => { o.write(addr); }
                        State::Write { addr, data } => { o.write(addr); }
                    }
                }
            }
        "#;
        let (ast, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        assert_eq!(ast.items.len(), 2);
    }

    #[test]
    fn recovers_from_multiple_errors() {
        let src = r#"
            module A(clk: Clock !!! bad) { }
            module B(clk: Clock) { }
        "#;
        let (ast, diags) = parse(src);
        assert!(!diags.is_empty());
        // Recovery should still find both modules.
        assert_eq!(ast.items.len(), 2);
    }

    #[test]
    fn parses_generic_fifo_module() {
        let src = r#"
            module Fifo<T: Sized, depth: u32>(
                clk: Clock,
                rst: Reset,
                push: In<(T, Bit)>,
                pop: In<Bit>,
                out: Out<T>,
                empty: Out<Bit>,
                full: Out<Bit>,
            ) {
                let write_ptr = Reg<u32>(0);
            }
        "#;
        let (ast, diags) = parse(src);
        assert_eq!(diags, Vec::new(), "unexpected diagnostics: {diags:?}");
        let Item::Module(m) = &ast.items[0] else {
            panic!("expected module");
        };
        assert_eq!(m.generics.len(), 2);
        assert_eq!(m.generics[0].bound, GenericBound::Trait("Sized".into()));
        assert_eq!(m.generics[1].bound, GenericBound::Const(TypeExpr::UInt(32)));
    }
}
