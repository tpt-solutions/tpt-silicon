use serde::{Deserialize, Serialize};
use tauri::command;
use tpt_silicon_si_pi as sipi;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SolveThermalRequest {
    pub width: u32,
    pub height: u32,
    pub sources: Vec<ThermalSource>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ThermalSource {
    pub x: u32,
    pub y: u32,
    pub power_w: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FieldResponse {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
    pub min: f32,
    pub max: f32,
}

impl From<sipi::Field> for FieldResponse {
    fn from(f: sipi::Field) -> Self {
        let (lo, hi) = f.range();
        Self { width: f.width, height: f.height, data: f.data, min: lo, max: hi }
    }
}

#[command]
pub fn solve_thermal(req: SolveThermalRequest) -> Result<FieldResponse, String> {
    let cfg =
        sipi::thermal::ThermalConfig { width: req.width, height: req.height, ..Default::default() };
    let sources: Vec<sipi::thermal::HeatSource> = req
        .sources
        .into_iter()
        .map(|s| sipi::thermal::HeatSource { x: s.x, y: s.y, power_w: s.power_w })
        .collect();
    sipi::thermal::solve(&cfg, &sources).map(Into::into).map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SolveImpedanceRequest {
    pub height_um: f64,
    pub trace_thickness_um: f64,
    pub trace_width_um: f64,
    pub er: f64,
    pub grid_w: u32,
    pub grid_h: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ImpedanceResponse {
    pub impedance_ohms: f64,
    pub field: FieldResponse,
}

#[command]
pub fn solve_impedance(req: SolveImpedanceRequest) -> Result<ImpedanceResponse, String> {
    let geom = sipi::impedance::ImpedanceGeometry {
        height_um: req.height_um,
        trace_thickness_um: req.trace_thickness_um,
        trace_width_um: req.trace_width_um,
        er: req.er,
    };
    sipi::impedance::solve_microstrip(&geom, req.grid_w, req.grid_h)
        .map(|r| ImpedanceResponse { impedance_ohms: r.impedance_ohms, field: r.field.into() })
        .map_err(|e| e.to_string())
}
