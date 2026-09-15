//! DC and transient IR-drop solver.
//!
//! Power-grid networks are modelled as a graph of nodes (rails) and edges
//! (power straps). Each node has a load current; the edges are linear
//! resistors. MNA gives us a sparse linear system `G v = i` where `v` is
//! the rail voltage, and the UI heatmap shows the worst drop.
//!
//! We use a simple dense LU-style Gauss-Seidel solver — fast enough for
//! the ~1000-node grids a typical SoC power network has once you account
//! for the symmetry reductions. A production solver would use Sparse
//! from `faer` (deferred per the phase-8.4 RFC scoping note); the public
//! API here is what callers depend on, not the kernel.

use crate::{Field, SolverError};

#[derive(Debug, Clone)]
pub struct PowerNet {
    pub rails: Vec<Rail>,
    pub straps: Vec<Strap>,
}

#[derive(Debug, Clone)]
pub struct Rail {
    pub name: String,
    /// Grid cell (x, y) — where this rail lives in the layout heatmap.
    pub x: u32,
    pub y: u32,
    /// Steady-state current draw in amps.
    pub current_a: f32,
    /// Nominal supply voltage in volts (e.g. 0.85 for 0.85V core).
    pub v_nominal: f32,
}

#[derive(Debug, Clone)]
pub struct Strap {
    /// Endpoints are `Rail` indices.
    pub a: usize,
    pub b: usize,
    /// Strap resistance in ohms.
    pub resistance_ohms: f32,
}

#[derive(Debug, Clone)]
pub struct IrDropResult {
    /// Per-rail voltage after solving.
    pub voltages: Vec<f32>,
    /// Worst-case rail drop in volts.
    pub max_drop_v: f32,
    /// Heatmap of voltage drops across the grid (sized `width*height`).
    pub heatmap: Field,
}

/// Solve the DC IR-drop on a power network. `grid_width` / `grid_height`
/// are the dimensions of the layout heatmap; rail positions inside those
/// are recorded in [`Rail::x`] / [`Rail::y`].
pub fn solve_dc(
    net: &PowerNet,
    grid_width: u32,
    grid_height: u32,
) -> Result<IrDropResult, SolverError> {
    if grid_width < 2 || grid_height < 2 {
        return Err(SolverError::TooSmall(grid_width, grid_height));
    }
    if net.rails.is_empty() {
        return Err(SolverError::Invalid("no rails".into()));
    }
    let n = net.rails.len();

    // Pick the first rail as the "supply" reference (its voltage is clamped
    // to v_nominal). The other rails are unknowns solved against it. This
    // is the standard approach for relative IR-drop analysis.
    let v_ref = net.rails[0].v_nominal;

    // KCL: sum_i (v_i - v_j) / R_ij = -I_i (load current is positive)
    // For the reference rail we override with v = v_ref.
    let mut v = vec![v_ref; n];
    v[0] = v_ref;

    let max_iter = 5000;
    let tol = 1e-5;
    for iter in 0..max_iter {
        let mut max_delta = 0.0f32;
        for i in 1..n {
            let mut g_sum = 0.0f32;
            let mut i_sum = -net.rails[i].current_a;
            for s in &net.straps {
                if s.a == i {
                    g_sum += 1.0 / s.resistance_ohms;
                    i_sum += v[s.b] / s.resistance_ohms;
                } else if s.b == i {
                    g_sum += 1.0 / s.resistance_ohms;
                    i_sum += v[s.a] / s.resistance_ohms;
                }
            }
            let v_new = i_sum / g_sum;
            let d = (v_new - v[i]).abs();
            if d > max_delta {
                max_delta = d;
            }
            v[i] = v_new;
        }
        if max_delta < tol {
            let mut heatmap = Field::new(grid_width, grid_height);
            let mut max_drop = 0.0f32;
            for (i, rail) in net.rails.iter().enumerate() {
                let drop = (v_ref - v[i]).max(0.0);
                if drop > max_drop {
                    max_drop = drop;
                }
                if rail.x < grid_width && rail.y < grid_height {
                    heatmap.set(rail.x, rail.y, drop);
                }
            }
            return Ok(IrDropResult { voltages: v, max_drop_v: max_drop, heatmap });
        }
        if iter == max_iter - 1 {
            return Err(SolverError::MnaDiverged(iter));
        }
    }
    Err(SolverError::MnaDiverged(max_iter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_rail_single_strap_solves() {
        let net = PowerNet {
            rails: vec![
                Rail { name: "Vdd".into(), x: 0, y: 0, current_a: 0.0, v_nominal: 1.0 },
                Rail { name: "load".into(), x: 5, y: 5, current_a: 0.1, v_nominal: 1.0 },
            ],
            straps: vec![Strap { a: 0, b: 1, resistance_ohms: 0.1 }],
        };
        let r = solve_dc(&net, 10, 10).unwrap();
        // V = Vdd - I*R = 1.0 - 0.1*0.1 = 0.99
        assert!((r.voltages[1] - 0.99).abs() < 1e-3, "got {}", r.voltages[1]);
        assert!((r.max_drop_v - 0.01).abs() < 1e-3);
    }

    #[test]
    fn empty_net_errors() {
        let net = PowerNet { rails: vec![], straps: vec![] };
        let err = solve_dc(&net, 10, 10).unwrap_err();
        assert!(matches!(err, SolverError::Invalid(_)));
    }
}
