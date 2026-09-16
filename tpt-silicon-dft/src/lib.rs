//! `tpt-silicon-dft` — design-for-test insertion and scan pattern generation over
//! `tpt-silicon-ir` (RFC-003 Phase 2's cross-repo blocker: the design-time half of
//! test insertion, counterpart to `tpt-ate-test`'s operational execution).
//!
//! Two steps, both deterministic from their inputs:
//!
//! 1. [`insert_scan`]: converts every `Register` in the top module's
//!    elaborated netlist into a mux-D scan cell — a 2:1 mux (`scan_enable`)
//!    in front of each flop, chained `scan_in → … → scan_out`. Vector
//!    registers are bit-blasted into single-bit scan flops with a buffer
//!    re-combining them, so the original wide net and all downstream
//!    references keep working. After `tpt-silicon-synth`'s `tech_map`, the scan
//!    muxes become sky130 `mux2` cells in front of each `dfxtp` — a
//!    standard mux-D scan topology.
//!
//! 2. [`generate_patterns`]: good-machine scan patterns — shift-in a
//!    stimulus through the chain, capture one functional cycle, and record
//!    the captured response computed with `tpt-silicon-sim` on the scan netlist.
//!    Deterministic (zeros/ones/walking) plus seeded pseudo-random fills.
//!    The export shape (`export` module) mirrors what `tpt-ate-test`
//!    consumes as its test-program input, so the JSON handoff file moves
//!    between the repos unmodified.
//!
//! Limitations, matching `tpt-silicon-sim`'s documented scope: pattern generation
//! requires a single rising-edge clock domain and a flat netlist (no
//! `Instance` black boxes).

pub mod atpg;
pub mod export;
pub mod scan;

pub use atpg::{
    generate_patterns, FlushPattern, GenerateOptions, PatternSet, PortValue, ScanVector,
};
pub use export::{
    generate_handoff, to_json_pretty, AtePatternGroup, AteTestProgram, AteTestSpec, ChainSummary,
    ScanHandoff,
};
pub use scan::{insert_scan, ScanCell, ScanChain, ScanInsertion};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DftError {
    #[error("program has no top module")]
    NoTopModule,

    #[error("top module `{0}` not found in program")]
    TopModuleMissing(String),

    #[error("top module has no registers to scan")]
    NoScanCells,

    #[error("design uses {domains} clock domains; pattern generation requires exactly one")]
    MultipleClockDomains { domains: usize },

    #[error("falling-edge clock domains are not supported for pattern generation")]
    FallingEdgeDomain,

    #[error("pattern generation requires a flat netlist; found instance `{0}`")]
    UnsupportedInstance(String),

    #[error("netlist file error: {0}")]
    Ir(#[from] tpt_silicon_ir::IrError),
}

#[cfg(test)]
mod milestone_tests {
    //! End-to-end gate for RFC-003 Phase 2's design-side deliverable: a
    //! sky130-targeted example design yields a DFT-inserted netlist and a
    //! pattern set `tpt-ate-test` can consume — with the consumer side of
    //! the handoff contract pinned by a local mirror of its input type.

    use crate::{generate_handoff, generate_patterns, insert_scan, GenerateOptions};
    use std::path::Path;
    use tpt_silicon_ir::{IrNode, NetRef, Program};

    /// Elaborate an example design to a structural netlist (the pipeline
    /// every other tool in the workspace uses; see `tpt-silicon-sim`'s tests).
    fn elaborate_example(name: &str) -> Program {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("examples").join(name);
        let src = std::fs::read_to_string(path).unwrap();
        let (ast, parse_diags) = tpt_silica_parse::parse(&src);
        assert_eq!(parse_diags, Vec::new());
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new());
        let ir = tpt_silica_ir::lower(&checked);
        let tpt = tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR");
        tpt_silicon_synth::elaborate(&tpt)
    }

    #[test]
    fn counter_gets_an_eight_bit_scan_chain() {
        let insertion = insert_scan(&elaborate_example("counter.silica")).expect("insert scan");
        assert_eq!(insertion.chains.len(), 1);
        let chain = &insertion.chains[0];
        assert_eq!(chain.clock, "clk");
        assert_eq!(chain.cells.len(), 8, "the u8 counter is eight scan flops");
        assert!(chain.cells.iter().all(|c| c.name.starts_with("counter[")));

        // The DFT netlist still maps cleanly: the scan muxes become sky130
        // mux2 cells and each scan flop (enable/reset-free) becomes a
        // sky130 DFF — the standard mux-D scan topology.
        let mut mapped = insertion.program.clone();
        tpt_silicon_synth::tech_map(&mut mapped.modules[0]);
        let m = &mapped.modules[0];
        let mux2 = m
            .body
            .iter()
            .filter(|n| matches!(n, IrNode::Instance(i) if i.module.starts_with("sky130_fd_sc_hd__mux2")))
            .count();
        let dff = m
            .body
            .iter()
            .filter(|n| matches!(n, IrNode::Instance(i) if i.module == "sky130_fd_sc_hd__dfxtp_1"))
            .count();
        assert!(mux2 >= 8, "at least the eight scan muxes map to mux2 cells (got {mux2})");
        assert_eq!(dff, 8, "each scan flop maps to a sky130 DFF");
    }

    #[test]
    fn counter_patterns_have_known_golden_responses() {
        let insertion = insert_scan(&elaborate_example("counter.silica")).expect("insert scan");
        let patterns =
            generate_patterns(&insertion, GenerateOptions { seed: 7, random_vectors: 16 })
                .expect("generate patterns");

        // Deterministic structure: zeros + ones + walking ones + walking
        // zeros + random fills, plus a flush longer than the chain.
        assert_eq!(patterns.chain_length, 8);
        assert_eq!(patterns.vectors.len(), 2 + 8 + 8 + 16);
        assert!(patterns.flush.cycles >= 2 * patterns.chain_length);

        // Vector 0: chain zeros, PI all zero (rst=0, enable=0) — the
        // counter holds, so every flop captures 0.
        let v0 = &patterns.vectors[0];
        assert!(v0.response.iter().all(|b| !b));
        assert!(!v0.response_unknown.iter().any(|u| *u), "shifted-in state must be known");

        // Vector 1: chain all ones (count=255), PI all ones — rst=1 wins
        // the `when` chain, so every flop captures 0.
        let v1 = &patterns.vectors[1];
        assert!(v1.stimulus.iter().all(|b| *b));
        assert!(v1.response.iter().all(|b| !b));

        // Every generated vector resolves to a fully-known good machine.
        for vector in &patterns.vectors {
            assert_eq!(vector.response.len(), 8);
            assert_eq!(vector.response_unknown, vec![false; 8]);
        }
    }

    #[test]
    fn scan_netlist_still_functions_and_shifts() {
        let insertion = insert_scan(&elaborate_example("counter.silica")).expect("insert scan");
        let module = insertion.program.modules[0].clone();
        let chain = &insertion.chains[0];
        let mut sim = tpt_silicon_sim::Simulator::new(module);

        // Functional mode: enable counting, scan disabled — the scan mux
        // must be transparent.
        sim.set(&chain.scan_enable, tpt_silicon_sim::Value::from_u128(0, 1));
        sim.set("rst", tpt_silicon_sim::Value::from_u128(1, 1));
        sim.tick("clk");
        sim.set("rst", tpt_silicon_sim::Value::from_u128(0, 1));
        sim.set("enable", tpt_silicon_sim::Value::from_u128(1, 1));
        sim.tick("clk");
        sim.tick("clk");
        assert_eq!(sim.get("count").bits, 2, "scan mux must not disturb function");

        // Shift mode: a known pattern walks through the chain; cell i ends
        // up holding stimulus[i].
        let stimulus: [u128; 8] = [1, 0, 1, 1, 0, 0, 0, 1];
        sim.set(&chain.scan_enable, tpt_silicon_sim::Value::from_u128(1, 1));
        for i in 0..8 {
            sim.set(&chain.scan_in, tpt_silicon_sim::Value::from_u128(stimulus[7 - i], 1));
            sim.tick("clk");
        }
        for (i, cell) in chain.cells.iter().enumerate() {
            assert_eq!(sim.state[&cell.flop_net].bits, stimulus[i], "cell {i}");
        }
        // Four more zero-shifts drain the first four cells toward scan_out.
        for _ in 0..4 {
            sim.set(&chain.scan_in, tpt_silicon_sim::Value::from_u128(0, 1));
            sim.tick("clk");
        }
        assert_eq!(sim.state[&chain.cells[0].flop_net].bits, stimulus[4]);
    }

    #[test]
    fn fifo_vector_registers_bit_blast() {
        let insertion = insert_scan(&elaborate_example("fifo.silica")).expect("insert scan");
        let chain = &insertion.chains.first().expect("one clock domain");
        assert!(chain.cells.len() >= 16, "fifo state registers bit-blast");
        assert!(chain.cells.iter().any(|c| c.name.contains("[")), "wide registers split per bit");

        // The original wide net is re-driven by a Buf over the per-bit
        // outputs, so downstream full-width references keep working.
        let module = insertion.program.modules[0].clone();
        let has_recombination = module.body.iter().any(|n| match n {
            IrNode::Gate(g) if g.op == tpt_silicon_ir::GateOp::Buf => {
                matches!(&g.inputs[0], NetRef::Concat(_))
            }
            _ => false,
        });
        assert!(has_recombination, "bit-blasted registers must recombine through a Buf");
    }

    /// The consumer side of the handoff: a verbatim copy of
    /// `tpt-ate-test`'s `patterns::TestProgram` input type. If this stops
    /// deserializing, the cross-repo contract broke.
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct AteTestProgramMirror {
        design_name: String,
        lot_id: String,
        part_type: String,
        sblot_id: String,
        tests: Vec<serde_json::Value>,
        pattern_groups: Vec<serde_json::Value>,
    }

    #[test]
    fn handoff_json_deserializes_into_the_ate_input_shape() {
        let insertion = insert_scan(&elaborate_example("counter.silica")).expect("insert scan");
        let patterns =
            generate_patterns(&insertion, GenerateOptions::default()).expect("generate patterns");
        let handoff = generate_handoff(&insertion, &patterns, "LOT-2026-091", "CHIPLET-A1", "W01");

        let json = crate::export::to_json_pretty(&handoff).expect("serialize handoff");
        let back: crate::export::ScanHandoff = serde_json::from_str(&json).expect("round trip");
        assert_eq!(back, handoff);

        // The embedded ATE program parses through the consumer's own type.
        let ate_json = serde_json::to_string(&handoff.ate_program).unwrap();
        let mirror: AteTestProgramMirror =
            serde_json::from_str(&ate_json).expect("ATE input shape");
        assert_eq!(mirror.design_name, "Counter");
        assert_eq!(mirror.lot_id, "LOT-2026-091");
        assert!(mirror.tests.is_empty());
        assert_eq!(mirror.pattern_groups.len(), 2);
        assert_eq!(mirror.pattern_groups[0]["name"], "ATPG_SCAN");
        assert_eq!(
            mirror.pattern_groups[0]["vector_count"],
            serde_json::json!(patterns.vectors.len() as u64)
        );
    }

    #[test]
    fn multi_clock_designs_reject_pattern_generation_but_insert_chains() {
        // Two registers on different clocks: two chains insert fine; the
        // pattern generator refuses (documented single-domain scope).
        let mut m = tpt_silicon_ir::Module::new("TwoDomains");
        let mut net = |name: &str, kind: tpt_silicon_ir::SignalKind| {
            let id = m.signals.len() as tpt_silicon_ir::NetId;
            m.signals.push(tpt_silicon_ir::Signal {
                name: name.into(),
                kind,
                ty: tpt_silicon_ir::Ty::bit(),
                init: None,
            });
            id
        };
        let clk_a = net("clk_a", tpt_silicon_ir::SignalKind::Wire);
        let clk_b = net("clk_b", tpt_silicon_ir::SignalKind::Wire);
        let d = net("d", tpt_silicon_ir::SignalKind::Wire);
        let qa = net("qa", tpt_silicon_ir::SignalKind::Reg);
        let qb = net("qb", tpt_silicon_ir::SignalKind::Reg);
        for (name, net_id) in [("clk_a", clk_a), ("clk_b", clk_b), ("d", d)] {
            m.ports.push(tpt_silicon_ir::Port {
                name: name.into(),
                direction: tpt_silicon_ir::PortDirection::Input,
                ty: tpt_silicon_ir::Ty::bit(),
                net: net_id,
            });
        }
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: qa,
            data: NetRef::Net(d),
            clock: clk_a,
            edge: tpt_silicon_ir::Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        m.body.push(IrNode::Register(tpt_silicon_ir::Register {
            output: qb,
            data: NetRef::Net(qa),
            clock: clk_b,
            edge: tpt_silicon_ir::Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        let program = Program { modules: vec![m], top: Some("TwoDomains".into()) };

        let insertion = insert_scan(&program).expect("two chains insert fine");
        assert_eq!(insertion.chains.len(), 2);
        let err = generate_patterns(&insertion, GenerateOptions::default()).unwrap_err();
        assert!(matches!(err, crate::DftError::MultipleClockDomains { domains: 2 }));
    }
}
