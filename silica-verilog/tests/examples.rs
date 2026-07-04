//! End-to-end pipeline test: parse -> typecheck -> lower -> emit Verilog,
//! for each example program under `examples/` (Counter, UartTx, Fifo).

use std::path::Path;

fn compile_file(path: &Path) -> String {
    let source = std::fs::read_to_string(path).unwrap_or_else(|e| {
        panic!("failed to read {}: {e}", path.display());
    });
    let (ast, parse_diags) = silica_parse::parse(&source);
    assert!(
        parse_diags.is_empty(),
        "{}: parse errors: {parse_diags:?}",
        path.display()
    );
    let (checked, check_diags) = silica_typecheck::check(&ast);
    assert!(
        check_diags.is_empty(),
        "{}: type errors: {check_diags:?}",
        path.display()
    );
    let ir = silica_ir::lower(&checked);
    silica_verilog::emit_program(&ir)
}

fn examples_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples")
}

#[test]
fn counter_example_compiles_to_verilog() {
    let verilog = compile_file(&examples_dir().join("counter.silica"));
    assert!(verilog.contains("module Counter ("));
    assert!(verilog.contains("endmodule"));
}

#[test]
fn uart_tx_example_compiles_to_verilog() {
    let verilog = compile_file(&examples_dir().join("uart_tx.silica"));
    assert!(verilog.contains("module UartTx ("));
    assert!(verilog.contains("case ("));
    assert!(verilog.contains("endmodule"));
}

#[test]
fn fifo_example_compiles_to_verilog() {
    let verilog = compile_file(&examples_dir().join("fifo.silica"));
    assert!(verilog.contains("module Fifo ("));
    assert!(verilog.contains("endmodule"));
}
