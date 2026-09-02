use serde::{Deserialize, Serialize};
use tauri::command;
use tpt_silicon_pdk::Pdk;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LayoutCell {
    pub name: String,
    pub cell_type: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LayoutNet {
    pub name: String,
    pub points: Vec<Vec<f64>>,
    pub layer: String,
    pub width: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DrcViolation {
    pub rule: String,
    pub severity: String,
    pub message: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub layer: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LayoutInfo {
    pub cells: Vec<LayoutCell>,
    pub nets: Vec<LayoutNet>,
    pub violations: Vec<DrcViolation>,
    pub width: f64,
    pub height: f64,
}

/// Save a `tpt_silicon_layout::Layout` to a bincode file.
pub fn save_layout(layout: &tpt_silicon_layout::Layout, path: &str) -> Result<(), String> {
    let bytes = bincode::serialize(layout).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    Ok(())
}

/// Load a `tpt_silicon_layout::Layout` from a bincode file.
pub fn load_layout_file(path: &str) -> Result<tpt_silicon_layout::Layout, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    bincode::deserialize(&bytes).map_err(|e| format!("Failed to deserialize layout: {}", e))
}

#[command]
pub fn load_layout(layout_file: String) -> Result<LayoutInfo, String> {
    let layout = load_layout_file(&layout_file)?;

    let mut cells = Vec::new();
    let mut nets = Vec::new();
    let mut max_x: f64 = 0.0;
    let mut max_y: f64 = 0.0;

    // Map placements to frontend LayoutCell
    for placement in &layout.placements {
        let x = placement.position.x as f64;
        let y = placement.position.y as f64;
        let w = placement.width as f64;
        let h = layout.row_height as f64;
        max_x = max_x.max(x + w);
        max_y = max_y.max(y + h);

        let rotation = match placement.orientation {
            tpt_silicon_layout::placement::Orientation::R0 => 0,
            tpt_silicon_layout::placement::Orientation::MX => 90,
            tpt_silicon_layout::placement::Orientation::MY => 270,
            tpt_silicon_layout::placement::Orientation::R180 => 180,
        };

        cells.push(LayoutCell {
            name: placement.instance_name.clone(),
            cell_type: placement.cell_name.clone(),
            x,
            y,
            width: w,
            height: h,
            rotation,
        });
    }

    // Map routing wires to frontend LayoutNet (grouped by net)
    let mut net_map: std::collections::HashMap<u32, Vec<Vec<f64>>> =
        std::collections::HashMap::new();
    for wire in &layout.routing.wires {
        let pts = net_map.entry(wire.net).or_default();
        // Each wire's bounding box as two corner points
        pts.push(vec![wire.rect.lo.x as f64, wire.rect.lo.y as f64]);
        pts.push(vec![wire.rect.hi.x as f64, wire.rect.hi.y as f64]);
    }

    // Resolve net names from connectivity pins
    let mut net_names: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for pin in &layout.connectivity.pins {
        net_names.entry(pin.net).or_insert_with(|| pin.instance_name.clone());
    }

    for (net_id, points) in &net_map {
        let name = net_names.get(net_id).cloned().unwrap_or_else(|| format!("net_{}", net_id));
        nets.push(LayoutNet {
            name,
            points: points.clone(),
            layer: "M1".to_string(),
            width: 100.0,
        });
    }

    Ok(LayoutInfo { cells, nets, violations: Vec::new(), width: max_x, height: max_y })
}

#[command]
pub fn run_drc_check(layout_file: String) -> Result<Vec<DrcViolation>, String> {
    let layout = load_layout_file(&layout_file)?;
    let pdk = tpt_silicon_pdk::Sky130Hd;
    let result = tpt_silicon_drc::check(&layout, &pdk);

    Ok(result
        .violations
        .into_iter()
        .map(|v| {
            let severity = match v.severity {
                tpt_silicon_drc::Severity::Error => "error".to_string(),
                tpt_silicon_drc::Severity::Warning => "warning".to_string(),
                tpt_silicon_drc::Severity::Info => "info".to_string(),
            };
            DrcViolation {
                rule: v.rule,
                severity,
                message: v.message,
                x1: v.location.lo.x as f64,
                y1: v.location.lo.y as f64,
                x2: v.location.hi.x as f64,
                y2: v.location.hi.y as f64,
                layer: None,
            }
        })
        .collect())
}

#[command]
pub fn get_cell_library() -> Result<Vec<String>, String> {
    let pdk = tpt_silicon_pdk::Sky130Hd;
    Ok(pdk.cells().iter().map(|c| c.name.clone()).collect())
}
