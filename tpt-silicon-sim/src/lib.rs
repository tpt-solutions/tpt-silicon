//! `tpt-silicon-sim`: event-driven, two-phase, four-state simulation over
//! elaborated `tpt-silicon-ir` netlists, with VCD trace output. See `spec.txt`
//! §4.3. Cranelift JIT compilation is deferred — this is a correctness-first
//! interpreter (see the crate's design notes in the repo TODO).

mod eval;
#[cfg(feature = "jit")]
mod jit;
mod sim;
mod value;
mod vcd;

#[cfg(feature = "jit")]
pub use jit::JitComb;
pub use sim::Simulator;
pub use value::Value;
pub use vcd::VcdWriter;
