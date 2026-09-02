//! `tpt-silicon-test`: testbench generation and coverage tracking. See `spec.txt`
//! §4.8. Constrained-random stimulus and toggle coverage are implemented;
//! assertion generation and FSM/line/branch coverage are future work (see
//! module-level doc comments for why each is scoped out here).

mod coverage;
mod rng;
mod testbench;

pub use coverage::{CoverageReport, SignalCoverage, ToggleCoverage};
pub use rng::Rng;
pub use testbench::{generate_verilog_testbench, TestbenchOptions};
