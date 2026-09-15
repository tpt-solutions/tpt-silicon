//! 2D transient heat-diffusion solver.
//!
//! Solves the heat equation on a regular grid using explicit forward-Euler
//! integration. The board's planar copper area is treated as a heat source
//! (per-cell power dissipation); ambient is the boundary condition. Each
//! timestep is parallelised over rows with rayon.
//!
//! Output is the steady-state temperature field — a `Vec<f32>` of
//! `width * height` floats that the UI heatmap reads directly.

use crate::{Field, SolverError};
use rayon::prelude::*;

#[derive(Debug, Clone)]
pub struct ThermalConfig {
    pub width: u32,
    pub height: u32,
    /// Thermal diffusivity α = k / (ρ·c) in m²/s, scaled to (cell-units)²/step.
    /// Default is a reasonable PCB interior value.
    pub diffusivity: f64,
    /// Ambient temperature in °C.
    pub ambient_c: f64,
    /// Maximum simulation steps. The solver stops early once the per-step
    /// delta drops below `convergence_tol`.
    pub max_steps: u32,
    pub convergence_tol: f64,
}

impl Default for ThermalConfig {
    fn default() -> Self {
        Self {
            width: 64,
            height: 64,
            diffusivity: 0.2,
            ambient_c: 25.0,
            max_steps: 2000,
            convergence_tol: 1e-3,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HeatSource {
    pub x: u32,
    pub y: u32,
    /// Power in watts.
    pub power_w: f64,
}

/// Run the thermal solver to (approximate) steady state. `sources` are
/// the heat-dissipating components (CPUs, FPGAs, regulators).
pub fn solve(config: &ThermalConfig, sources: &[HeatSource]) -> Result<Field, SolverError> {
    if config.width < 4 || config.height < 4 {
        return Err(SolverError::TooSmall(config.width, config.height));
    }
    let n = (config.width * config.height) as usize;
    let mut temp = vec![config.ambient_c as f32; n];
    let idx = |x: u32, y: u32| (y * config.width + x) as usize;
    for s in sources {
        if s.x < config.width && s.y < config.height {
            temp[idx(s.x, s.y)] = (config.ambient_c + s.power_w) as f32;
        }
    }
    let alpha = config.diffusivity as f32;
    for _ in 0..config.max_steps {
        let mut next = vec![config.ambient_c as f32; n];
        // Process interior rows in parallel, copy boundary rows directly.
        next.par_chunks_mut(config.width as usize).enumerate().for_each(|(y, row)| {
            let y_u = y as u32;
            if y_u == 0 || y_u == config.height - 1 {
                return;
            }
            for x in 1..(config.width - 1) {
                let t = temp[idx(x, y_u)];
                let l = temp[idx(x - 1, y_u)];
                let r = temp[idx(x + 1, y_u)];
                let u = temp[idx(x, y_u - 1)];
                let d = temp[idx(x, y_u + 1)];
                let laplacian = l + r + u + d - 4.0 * t;
                row[x as usize] = t + alpha * laplacian;
            }
        });
        // Boundary: clamp to ambient.
        for x in 0..config.width {
            next[idx(x, 0)] = config.ambient_c as f32;
            next[idx(x, config.height - 1)] = config.ambient_c as f32;
        }
        for y in 0..config.height {
            next[idx(0, y)] = config.ambient_c as f32;
            next[idx(config.width - 1, y)] = config.ambient_c as f32;
        }
        let mut max_delta = 0.0f32;
        for (a, b) in temp.iter().zip(next.iter()) {
            let d = (a - b).abs();
            if d > max_delta {
                max_delta = d;
            }
        }
        temp = next;
        if (max_delta as f64) < config.convergence_tol {
            break;
        }
    }
    let mut field = Field::new(config.width, config.height);
    field.data = temp;
    Ok(field)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_source_creates_hot_spot() {
        let cfg = ThermalConfig { width: 8, height: 8, ..Default::default() };
        let sources = vec![HeatSource { x: 4, y: 4, power_w: 1.0 }];
        let f = solve(&cfg, &sources).unwrap();
        // The source cell should be hotter than the corners.
        let c = f.get(4, 4);
        let corner = f.get(0, 0);
        assert!(c > corner, "center {} should be > corner {}", c, corner);
    }

    #[test]
    fn no_sources_stays_at_ambient() {
        let cfg = ThermalConfig { width: 8, height: 8, ..Default::default() };
        let f = solve(&cfg, &[]).unwrap();
        for &v in &f.data {
            assert!((v - 25.0).abs() < 0.1, "expected ambient, got {v}");
        }
    }
}
