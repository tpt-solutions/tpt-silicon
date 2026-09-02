//! Symbol types — re-exported from the library module under stable names.
//!
//! `SymbolId` lives in [`crate`] itself (alongside `Schematic`) because it's
//! referenced from both the library and the sheet module. The shape types are
//! defined in [`crate::library`].

pub use crate::library::{PathCommand, Symbol, SymbolPin};
