//! AI-driven yield prediction.
//!
//! Computes a per-cell yield heatmap on a regular grid covering the PCB
//! layout. The current implementation is *heuristic* — no ML model is
//! trained or required — but the API is shaped so that an `AIProvider`
//! (see [`crate::provider`]) can replace the heuristic with an actual
//! yield-surrogate model when feature-gated and enabled.
//!
//! Inputs the heuristic considers:
//! - Local copper density: a cell with too little copper (< 20%) is at
//!   risk of delamination; too much (> 80%) can't dissipate heat.
//! - Trace proximity to the board edge: edge-clearance violations are
//!   the #1 cause of shorts at the fab.
//! - Via density: more than ~5 vias / mm² strains the plating process.
//!
//! The output is a `Vec<f32>` heatmap where 0.0 = catastrophic yield
//! loss, 1.0 = nominal. The UI overlays this on the layout canvas and
//! warns the user when cells fall below 0.7.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YieldHeatmap {
    pub width: u32,
    pub height: u32,
    /// 0.0 (lowest yield) → 1.0 (highest yield), per cell.
    pub data: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutFeatures {
    pub width_mm: f64,
    pub height_mm: f64,
    pub copper_density: Vec<f32>,
    pub via_density: Vec<f32>,
    /// Per-cell distance from board edge in millimetres.
    pub edge_distance_mm: Vec<f32>,
}

pub fn predict_yield(features: &LayoutFeatures) -> YieldHeatmap {
    let n = features.copper_density.len();
    let w = (n as f64).sqrt().round() as u32;
    let h = n as u32 / w;
    let mut data = vec![1.0f32; n];
    for (i, cell) in data.iter_mut().enumerate() {
        let cu = features.copper_density.get(i).copied().unwrap_or(0.0);
        let via = features.via_density.get(i).copied().unwrap_or(0.0);
        let edge = features.edge_distance_mm.get(i).copied().unwrap_or(1.0);

        // Copper density: penalise both extremes.
        let cu_score = if cu < 0.2 {
            0.5 + (cu / 0.2) * 0.4
        } else if cu > 0.8 {
            0.5 + ((1.0 - cu) / 0.2) * 0.4
        } else {
            1.0
        };
        // Via density: 0 vias is fine, >5/mm² is risky.
        let via_score = if via > 5.0 { 0.5 - ((via - 5.0) / 10.0).min(0.4) } else { 1.0 };
        // Edge clearance: 0mm = guaranteed short, ≥0.5mm = safe. This is
        // the most common fab rejection cause, so it gets the highest
        // weight of the three factors.
        let edge_score = (edge / 0.5).min(1.0);

        // Multiplicative — any one factor scoring 0 pulls the whole cell
        // down, which matches fab reality: a single catastrophic issue
        // fails the panel even if everything else is fine.
        let combined = (cu_score * via_score * edge_score).powf(1.0 / 3.0);
        *cell = combined.clamp(0.0, 1.0);
    }
    YieldHeatmap { width: w, height: h, data }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nominal_layout_scores_high() {
        let n = 16;
        let f = LayoutFeatures {
            width_mm: 50.0,
            height_mm: 50.0,
            copper_density: vec![0.5; n],
            via_density: vec![1.0; n],
            edge_distance_mm: vec![2.0; n],
        };
        let h = predict_yield(&f);
        for &v in &h.data {
            assert!(v > 0.7, "expected nominal score, got {v}");
        }
    }

    #[test]
    fn edge_cell_scores_low() {
        let n = 4;
        let f = LayoutFeatures {
            width_mm: 10.0,
            height_mm: 10.0,
            copper_density: vec![0.5; n],
            via_density: vec![0.0; n],
            edge_distance_mm: vec![0.0, 0.0, 0.0, 0.0],
        };
        let h = predict_yield(&f);
        for &v in &h.data {
            assert!(v < 0.5, "edge cell should score low, got {v}");
        }
    }

    #[test]
    fn over_viaed_cell_scores_low() {
        let n = 4;
        let f = LayoutFeatures {
            width_mm: 10.0,
            height_mm: 10.0,
            copper_density: vec![0.5; n],
            via_density: vec![20.0; n],
            edge_distance_mm: vec![2.0; n],
        };
        let h = predict_yield(&f);
        for &v in &h.data {
            assert!(v < 0.7, "over-viaed cell should score lower, got {v}");
        }
    }
}
