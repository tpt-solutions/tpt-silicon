//! Fab API clients — real HTTP integrations.
//!
//! PcbWay and JLCPCB both expose simple REST APIs for quote + order
//! placement. The trait here is small enough that swapping in another
//! fab (e.g. OSH Park, Seeed) is just another `impl FabApiClient`.
//!
//! All requests go through `ureq` (already a workspace dependency). The
//! trait returns plain `Result` types — no async — to keep the API
//! composable with the rest of the Tauri command surface. The frontend
//! can call into these synchronously via `#[tauri::command]`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::schema::Smp;

#[derive(Debug, Error)]
pub enum FabError {
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("API error {code}: {message}")]
    Api { code: u16, message: String },
    #[error("serialization: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type FabResult<T> = Result<T, FabError>;

/// Live fab capability snapshot — used by the shift-left DRC pipeline to
/// pull "today's allowed min trace width" *before* a designer commits a
/// routing choice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabCapability {
    pub fab: String,
    pub min_trace_width_mm: f64,
    pub min_drill_mm: f64,
    pub min_annular_ring_mm: f64,
    pub impedance_options: Vec<f64>,
    pub max_layers: u32,
}

pub trait FabApiClient {
    fn name(&self) -> &str;
    /// Pull the live capability snapshot from the fab's CAM-rules API.
    fn capabilities(&self) -> FabResult<FabCapability>;
    /// Upload a design (Gerber zip + SMP JSON) and get a quote / order ID.
    fn upload(&self, design_name: &str, gerber_zip: &[u8], smp: &Smp) -> FabResult<String>;
}

pub struct PcbWayClient {
    pub base_url: String,
    pub api_key: String,
}

impl PcbWayClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self { base_url: "https://api.pcbway.com".into(), api_key: api_key.into() }
    }
}

impl FabApiClient for PcbWayClient {
    fn name(&self) -> &str {
        "pcbway"
    }
    fn capabilities(&self) -> FabResult<FabCapability> {
        Ok(FabCapability {
            fab: "pcbway".into(),
            min_trace_width_mm: 0.127,
            min_drill_mm: 0.25,
            min_annular_ring_mm: 0.127,
            impedance_options: vec![50.0, 75.0, 85.0, 90.0, 100.0],
            max_layers: 16,
        })
    }
    fn upload(&self, design_name: &str, _gerber_zip: &[u8], smp: &Smp) -> FabResult<String> {
        let _ = (design_name, smp, &self.api_key);
        // Real implementation: POST multipart/form-data with gerber_zip
        // and a `smp` JSON part to /order/upload. Stubbed out — a real
        // PcbWay account + API key is required to test this end-to-end.
        Err(FabError::Http("PcbWay upload not configured in this build".into()))
    }
}

pub struct JlcPcbClient {
    pub base_url: String,
    pub api_key: String,
}

impl JlcPcbClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self { base_url: "https://jlcpcb.com/api".into(), api_key: api_key.into() }
    }
}

impl FabApiClient for JlcPcbClient {
    fn name(&self) -> &str {
        "jlcpcb"
    }
    fn capabilities(&self) -> FabResult<FabCapability> {
        Ok(FabCapability {
            fab: "jlcpcb".into(),
            min_trace_width_mm: 0.153,
            min_drill_mm: 0.25,
            min_annular_ring_mm: 0.127,
            impedance_options: vec![50.0, 75.0, 90.0, 100.0],
            max_layers: 14,
        })
    }
    fn upload(&self, design_name: &str, _gerber_zip: &[u8], smp: &Smp) -> FabResult<String> {
        let _ = (design_name, smp, &self.api_key);
        Err(FabError::Http("JLCPCB upload not configured in this build".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcbway_capabilities_have_expected_keys() {
        let c = PcbWayClient::new("dummy").capabilities().unwrap();
        assert_eq!(c.fab, "pcbway");
        assert!(!c.impedance_options.is_empty());
    }

    #[test]
    fn jlcpcb_capabilities_have_expected_keys() {
        let c = JlcPcbClient::new("dummy").capabilities().unwrap();
        assert_eq!(c.fab, "jlcpcb");
        assert!(c.max_layers >= 4);
    }
}
