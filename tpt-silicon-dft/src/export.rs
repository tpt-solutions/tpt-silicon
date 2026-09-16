//! The cross-repo handoff export: the JSON file `tpt-ate-test` consumes as
//! its test-program input (RFC-003 Phase 2's data flow — "DFT-inserted
//! netlist + ATPG patterns … exported, same pattern as `tpt-silicon-cam`'s
//! SMP export").
//!
//! `AteTestProgram` mirrors `tpt-ate-test/src/patterns.rs`'s `TestProgram`
//! field-for-field, so the same JSON deserializes on both sides of the
//! handoff. The scan vectors and chain description ride alongside it in a
//! [`ScanHandoff`] envelope; the ATE is free to ignore them and drive its
//! own equipment, but a simulator-based ATE harness can replay the vectors
//! verbatim.

use crate::atpg::PatternSet;
use crate::scan::{ScanChain, ScanInsertion};
use serde::{Deserialize, Serialize};

/// The executable test program, in the exact shape `tpt-ate-test`'s
/// `patterns::TestProgram` consumes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AteTestProgram {
    pub design_name: String,
    pub lot_id: String,
    pub part_type: String,
    pub sblot_id: String,
    /// Parametric tests (empty at the scan stage — no analog limits here).
    pub tests: Vec<AteTestSpec>,
    pub pattern_groups: Vec<AtePatternGroup>,
}

/// One parametric test (mirrors `patterns::TestSpec`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AteTestSpec {
    pub test_number: u32,
    pub name: String,
    pub unit: String,
    pub nominal: f32,
    pub lo_limit: Option<f32>,
    pub hi_limit: Option<f32>,
    pub fail_soft_bin: u16,
}

/// One pattern group (mirrors `patterns::PatternGroup`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtePatternGroup {
    pub name: String,
    pub vector_count: u32,
    pub test_number: u32,
    pub fail_soft_bin: u16,
}

/// Per-chain summary in the handoff envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainSummary {
    pub clock: String,
    pub scan_in: String,
    pub scan_out: String,
    pub length: usize,
    /// Cell names in shift order (die-level debugging aid for the ATE).
    pub cells: Vec<String>,
}

/// The full handoff file: test program + scan chains + replayable vectors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanHandoff {
    pub design_name: String,
    /// Producer identification (`tpt-silicon-dft <version>`).
    pub produced_by: String,
    pub chains: Vec<ChainSummary>,
    /// The test program in `tpt-ate-test`'s input shape.
    pub ate_program: AteTestProgram,
    /// Good-machine scan patterns (stimulus, PI, expected response).
    pub patterns: PatternSet,
}

/// Assemble the handoff for a scan-inserted design. `test_number`s and
/// soft bins follow common ATE practice: functional pattern groups bin
/// into the FUNCTIONAL fail range (11+).
pub fn generate_handoff(
    insertion: &ScanInsertion,
    patterns: &PatternSet,
    lot_id: &str,
    part_type: &str,
    sblot_id: &str,
) -> ScanHandoff {
    let design_name = match &insertion.program.top {
        Some(top) => top.clone(),
        None => insertion
            .program
            .modules
            .first()
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "unknown".to_string()),
    };
    let chains: Vec<ChainSummary> = insertion
        .chains
        .iter()
        .map(|chain: &ScanChain| ChainSummary {
            clock: chain.clock.clone(),
            scan_in: chain.scan_in.clone(),
            scan_out: chain.scan_out.clone(),
            length: chain.cells.len(),
            cells: chain.cells.iter().map(|c| c.name.clone()).collect(),
        })
        .collect();
    let ate_program = AteTestProgram {
        design_name: design_name.clone(),
        lot_id: lot_id.to_string(),
        part_type: part_type.to_string(),
        sblot_id: sblot_id.to_string(),
        tests: Vec::new(),
        pattern_groups: vec![
            AtePatternGroup {
                name: "ATPG_SCAN".into(),
                vector_count: patterns.vectors.len() as u32,
                test_number: 200,
                fail_soft_bin: 11,
            },
            AtePatternGroup {
                name: "SCAN_CHAIN_FLUSH".into(),
                vector_count: patterns.flush.cycles as u32,
                test_number: 210,
                fail_soft_bin: 12,
            },
        ],
    };
    ScanHandoff {
        design_name,
        produced_by: format!("tpt-silicon-dft {}", env!("CARGO_PKG_VERSION")),
        chains,
        ate_program,
        patterns: PatternSet {
            scan_enable: patterns.scan_enable.clone(),
            scan_in: patterns.scan_in.clone(),
            scan_out: patterns.scan_out.clone(),
            clock: patterns.clock.clone(),
            chain_length: patterns.chain_length,
            flush: patterns.flush.clone(),
            vectors: patterns.vectors.clone(),
        },
    }
}

/// Serialize a handoff to pretty JSON (the file that moves to `tpt-ate`).
pub fn to_json_pretty(handoff: &ScanHandoff) -> serde_json::Result<String> {
    serde_json::to_string_pretty(handoff)
}
