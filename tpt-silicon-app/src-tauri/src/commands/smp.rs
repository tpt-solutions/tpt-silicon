use serde::{Deserialize, Serialize};
use tauri::command;
use tpt_silicon_smp as smp;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FabCapabilityResponse {
    pub fab: String,
    pub min_trace_width_mm: f64,
    pub min_drill_mm: f64,
    pub min_annular_ring_mm: f64,
    pub impedance_options: Vec<f64>,
    pub max_layers: u32,
}

impl From<smp::FabCapability> for FabCapabilityResponse {
    fn from(c: smp::FabCapability) -> Self {
        Self {
            fab: c.fab,
            min_trace_width_mm: c.min_trace_width_mm,
            min_drill_mm: c.min_drill_mm,
            min_annular_ring_mm: c.min_annular_ring_mm,
            impedance_options: c.impedance_options,
            max_layers: c.max_layers,
        }
    }
}

#[command]
pub fn get_fab_capabilities(fab: String) -> Result<FabCapabilityResponse, String> {
    let client: Box<dyn smp::FabApiClient> = match fab.as_str() {
        "pcbway" => Box::new(smp::PcbWayClient::new("")),
        "jlcpcb" => Box::new(smp::JlcPcbClient::new("")),
        other => return Err(format!("unknown fab {other}")),
    };
    client.capabilities().map(Into::into).map_err(|e| e.to_string())
}

#[command]
pub fn export_smp(ir_json: String) -> Result<String, String> {
    let program: tpt_silicon_ir::Program =
        serde_json::from_str(&ir_json).map_err(|e| e.to_string())?;
    let s = smp::SmpExporter::from_program(&program);
    serde_json::to_string_pretty(&s).map_err(|e| e.to_string())
}

#[command]
pub fn predict_yield_heatmap(
    width_mm: f64,
    height_mm: f64,
    copper_density: Vec<f32>,
    via_density: Vec<f32>,
    edge_distance_mm: Vec<f32>,
) -> Result<YieldResponse, String> {
    let features = tpt_silicon_ai::LayoutFeatures {
        width_mm,
        height_mm,
        copper_density,
        via_density,
        edge_distance_mm,
    };
    let h = tpt_silicon_ai::predict_yield(&features);
    let min = h.data.iter().cloned().fold(f32::INFINITY, f32::min);
    let max = h.data.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let low_yield_cells = h.data.iter().filter(|&&v| v < 0.7).count();
    Ok(YieldResponse { width: h.width, height: h.height, data: h.data, min, max, low_yield_cells })
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct YieldResponse {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
    pub min: f32,
    pub max: f32,
    pub low_yield_cells: usize,
}
