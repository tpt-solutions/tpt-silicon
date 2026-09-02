//! `tpt-silicon-synth`: technology-independent optimization, technology mapping to
//! SkyWater 130nm, and basic sequential optimization over `tpt-silicon-ir`. See
//! `spec.txt` §4.2.

mod bool_simplify;
mod const_fold;
mod elaborate;
mod seq_opt;
mod tech_map;

pub use bool_simplify::bool_simplify;
pub use const_fold::const_fold;
pub use elaborate::elaborate;
pub use seq_opt::dedupe_registers;
pub use tech_map::tech_map;

use tpt_silicon_ir::Program;
use tpt_silicon_plugin::PluginRegistry;

/// Full pipeline: elaborate RTL to a flat netlist, run technology-independent
/// optimization to a fixpoint, merge equivalent registers, then map onto the
/// SkyWater 130nm standard cell library.
pub fn synthesize(program: &Program) -> Program {
    synthesize_with_plugins(program, &PluginRegistry::default())
}

/// Full pipeline with plugin passes injected between built-in optimization
/// and technology mapping.
pub fn synthesize_with_plugins(program: &Program, registry: &PluginRegistry) -> Program {
    let mut out = elaborate(program);
    for module in &mut out.modules {
        optimize_with_plugins(module, registry);
        tech_map(module);
    }
    out
}

/// Technology-independent optimization only (no tech mapping), useful for
/// simulating a synthesized-but-not-mapped netlist.
pub fn optimize(module: &mut tpt_silicon_ir::Module) {
    optimize_with_plugins(module, &PluginRegistry::default());
}

/// Optimization with plugin passes. Built-in passes run first in a fixpoint
/// loop, then plugin passes run in registration order.
pub fn optimize_with_plugins(module: &mut tpt_silicon_ir::Module, registry: &PluginRegistry) {
    // Phase 1: built-in fixpoint optimization.
    loop {
        let before = module.content_hash();
        const_fold(module);
        bool_simplify(module);
        dedupe_registers(module);
        if module.content_hash() == before {
            break;
        }
    }

    // Phase 2: plugin passes (each run once, not in a fixpoint).
    for pass in registry.synth_passes() {
        let _ = pass.run(module);
    }
}

/// AI-assisted synthesis: asks the AI provider for optimization strategy
/// suggestions based on the module's structure. Returns a natural-language
/// recommendation (or empty string if AI is unavailable).
#[cfg(feature = "ai")]
pub fn ai_suggest_strategy(
    module: &tpt_silicon_ir::Module,
    provider: &dyn tpt_silicon_ai::AIProvider,
) -> String {
    let description = format!(
        "Module `{}`: {} ports, {} signals, {} body nodes.",
        module.name,
        module.ports.len(),
        module.signals.len(),
        module.body.len(),
    );

    let prompt = format!(
        "Given this hardware module description, suggest the best optimization \
         strategy (constant folding, bool simplification, register dedup, \
         tech mapping considerations). Be concise.\n\n{description}"
    );

    let req = tpt_silicon_ai::CompletionRequest {
        context: "You are an RTL synthesis expert.".into(),
        prompt,
        max_tokens: Some(512),
        temperature: Some(0.2),
    };

    provider.complete(&req).map(|r| r.text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(src: &str) -> Program {
        let (ast, parse_diags) = tpt_silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new());
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new());
        let ir = tpt_silica_ir::lower(&checked);
        tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR failed")
    }

    #[test]
    fn synthesizes_counter_end_to_end_with_sky130_cells() {
        let program = build(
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
        let synthesized = synthesize(&program);
        let m = &synthesized.modules[0];
        // The register got mapped down to per-bit sky130 DFFs (8 bits).
        let dffs = m
            .body
            .iter()
            .filter(|n| matches!(n, tpt_silicon_ir::IrNode::Instance(i) if i.module == "sky130_fd_sc_hd__dfxtp_1"))
            .count();
        assert_eq!(dffs, 8);
        assert!(m.metadata.area.as_ref().unwrap().cell_count.unwrap() > 0);
    }
}

#[cfg(test)]
mod example_smoke_tests {
    use super::*;

    fn build_file(path: &str) -> Program {
        let src = std::fs::read_to_string(path).unwrap();
        let (ast, parse_diags) = tpt_silica_parse::parse(&src);
        assert_eq!(parse_diags, Vec::new(), "{parse_diags:?}");
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new(), "{check_diags:?}");
        let ir = tpt_silica_ir::lower(&checked);
        tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR failed")
    }

    #[test]
    fn synthesizes_fifo_example() {
        let program = build_file("../examples/fifo.silica");
        let synthesized = synthesize(&program);
        assert_eq!(synthesized.modules.len(), 1);
        assert!(!synthesized.modules[0].body.is_empty());
    }

    #[test]
    fn synthesizes_uart_tx_example_with_dynamic_bit_index() {
        let program = build_file("../examples/uart_tx.silica");
        let synthesized = synthesize(&program);
        assert_eq!(synthesized.modules.len(), 1);
        let has_mux =
            synthesized.modules[0].body.iter().any(|n| matches!(n, tpt_silicon_ir::IrNode::Mux(_)));
        assert!(has_mux, "dynamic bit-select should lower to at least one Mux");
    }
}
