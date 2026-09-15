//! Signal- and power-integrity solvers for TPT Silicon.
//!
//! Three solvers, all pure Rust (no C++ deps) and parallelised with rayon
//! where the workload is large enough to benefit:
//!
//! - [`ir_drop`]: DC and transient IR-drop on a power-grid network using
//!   Modified Nodal Analysis (MNA). Output is a `Vec<f32>` of node voltages
//!   sized `n_nodes` so the UI can render it as a heatmap directly.
//! - [`impedance`]: 2.5D finite-difference impedance solver for striplines
//!   / microstrips. Cheap enough to run interactively while the user routes.
//! - [`thermal`]: 2D transient heat-diffusion (forward Euler), parallel
//!   per-cell with rayon. Output is the steady-state temperature grid.
//!
//! All three are designed to feed the same `Float32Array`-shaped buffer so
//! the Tauri frontend can share one WebGPU compute pipeline for the
//! heatmap overlay (see `tpt-silicon-app/ui/src/components/heatmap.ts`).

pub mod impedance;
pub mod ir_drop;
pub mod thermal;

use serde::{Deserialize, Serialize};

/// A 2D scalar field on a regular grid — what every solver emits, so the
/// frontend can render it as a heatmap without per-solver shims.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub width: u32,
    pub height: u32,
    /// Row-major, `width * height` floats.
    pub data: Vec<f32>,
}

impl Field {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, data: vec![0.0; (width * height) as usize] }
    }

    pub fn get(&self, x: u32, y: u32) -> f32 {
        self.data[(y * self.width + x) as usize]
    }

    pub fn set(&mut self, x: u32, y: u32, v: f32) {
        self.data[(y * self.width + x) as usize] = v;
    }

    /// Min/max for UI scaling.
    pub fn range(&self) -> (f32, f32) {
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for &v in &self.data {
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
        }
        if lo.is_nan() || hi.is_nan() {
            (0.0, 0.0)
        } else {
            (lo, hi)
        }
    }

    /// Render as a PGM (8-bit grayscale) — handy for quick visual checks
    /// without a graphics dependency.
    pub fn to_pgm(&self) -> String {
        let (lo, hi) = self.range();
        let span = (hi - lo).max(1e-9);
        let mut out = String::new();
        out.push_str(&format!("P2\n{} {}\n255\n", self.width, self.height));
        for y in 0..self.height {
            for x in 0..self.width {
                let v = ((self.get(x, y) - lo) / span * 255.0) as i32;
                out.push_str(&format!("{} ", v.clamp(0, 255)));
            }
            out.push('\n');
        }
        out
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SolverError {
    #[error("grid must be at least 2x2, got {0}x{1}")]
    TooSmall(u32, u32),
    #[error("MNA solver diverged at iteration {0}")]
    MnaDiverged(usize),
    #[error("invalid input: {0}")]
    Invalid(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_basic_get_set() {
        let mut f = Field::new(2, 2);
        f.set(1, 0, 3.5);
        assert_eq!(f.get(1, 0), 3.5);
        assert_eq!(f.range(), (0.0, 3.5));
    }

    #[test]
    fn field_to_pgm_has_header() {
        let f = Field::new(2, 2);
        let pgm = f.to_pgm();
        assert!(pgm.starts_with("P2\n2 2\n255\n"));
    }
}
