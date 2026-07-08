//! Waveform viewer — **not yet implemented**.
//!
//! Per `spec.txt` §4.4, `tpt-wave` is a Tauri + React + WebGPU desktop app
//! (real-time streaming from `tpt-sim`, protocol decoders, GPU-accelerated
//! rendering of multi-GB waveforms). That's a separate frontend toolchain
//! (Node/Tauri/WebGPU) from the Rust CLI crates in this workspace, so it's
//! deliberately scoped out of the Phase 3 CLI/engine work and left as a
//! placeholder crate for a dedicated follow-up session.
//!
//! What Phase 3 *does* provide for it to eventually consume:
//! - [`tpt_sim`]'s VCD writer, which `tpt-wave` can load directly.
//! - `tpt-ir` as the shared netlist/signal-naming format.
//!
//! Planned shape once scaffolded: a `src-tauri/` Rust backend (thin wrapper
//! streaming `tpt-sim` output over IPC) plus a `ui/` React+WebGPU frontend,
//! with this crate becoming the backend's library crate.
