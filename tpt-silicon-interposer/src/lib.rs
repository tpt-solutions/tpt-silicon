//! `tpt-silicon-interposer` — the RFC-001 ("spec2.txt") chiplet-first co-design
//! model: the silicon interposer / chiplet placement layout that
//! downstream assembly tooling consumes as its placement reference.
//!
//! spec2.txt §7: "Co-design the silicon interposer (tpt-silicon native
//! strength) and the carrier PCB (tpt-silicon-pcb) in the same unified data
//! model." This crate is the interposer half of that data model.
//!
//! Conventions mirror [`tpt_silicon_layout`]: nanometer `i64` coordinates,
//! positions are bottom-left corners, top/right edges exclusive, and
//! [`Orientation`] uses the same variants as cell placement. The serde
//! shapes are byte-compatible with `tpt-ate-assembly`'s `InterposerLayout`
//! (RFC-003), so an exported layout file carries through to assembly
//! tooling unmodified — extra fields here (die-to-die links) are
//! `#[serde(default)]` and ignored by readers that predate them.

pub mod layout;
pub mod validate;

pub use layout::{ChipletLink, DieSpec, FabricConstraints, InterposerLayout, SiteSpec};
pub use validate::{validate, LayoutIssue};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum InterposerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("layout file is not valid JSON: {0}")]
    MalformedJson(String),

    #[error("layout is invalid: {0}")]
    InvalidLayout(String),
}

/// Serialize a layout to pretty JSON (the file format assembly tooling
/// reads; same shape precedent as `tpt-drc`'s `fmt_json`).
pub fn to_json_pretty(layout: &InterposerLayout) -> Result<String, InterposerError> {
    serde_json::to_string_pretty(layout).map_err(|e| InterposerError::MalformedJson(e.to_string()))
}

/// Parse a layout from JSON text.
pub fn from_json_str(text: &str) -> Result<InterposerLayout, InterposerError> {
    serde_json::from_str(text).map_err(|e| InterposerError::MalformedJson(e.to_string()))
}

/// Load a layout from a JSON file.
pub fn from_json_file(path: &std::path::Path) -> Result<InterposerLayout, InterposerError> {
    let text = std::fs::read_to_string(path)?;
    from_json_str(&text)
}
