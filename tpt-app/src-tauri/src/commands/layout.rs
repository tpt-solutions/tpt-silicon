use serde::{Deserialize, Serialize};
use tauri::command;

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

#[command]
pub fn load_layout(layout_file: String) -> Result<LayoutInfo, String> {
    let content = std::fs::read_to_string(&layout_file).map_err(|e| e.to_string())?;

    let mut cells = Vec::new();
    let mut nets = Vec::new();
    let mut violations = Vec::new();
    let mut max_x: f64 = 0.0;
    let mut max_y: f64 = 0.0;

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("cell") {
            if let Some(cell) = parse_cell_line(line) {
                max_x = max_x.max(cell.x + cell.width);
                max_y = max_y.max(cell.y + cell.height);
                cells.push(cell);
            }
        } else if line.starts_with("net") {
            if let Some(net) = parse_net_line(line) {
                nets.push(net);
            }
        } else if line.starts_with("violation") {
            if let Some(v) = parse_violation_line(line) {
                violations.push(v);
            }
        }
    }

    Ok(LayoutInfo {
        cells,
        nets,
        violations,
        width: max_x,
        height: max_y,
    })
}

fn parse_cell_line(line: &str) -> Option<LayoutCell> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 6 {
        Some(LayoutCell {
            name: parts[1].to_string(),
            cell_type: parts[2].to_string(),
            x: parts[3].parse().ok()?,
            y: parts[4].parse().ok()?,
            width: parts[5].parse().ok()?,
            height: parts.get(6).and_then(|s| s.parse().ok()).unwrap_or(0.0),
            rotation: parts.get(7).and_then(|s| s.parse().ok()).unwrap_or(0),
        })
    } else {
        None
    }
}

fn parse_net_line(line: &str) -> Option<LayoutNet> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 4 {
        Some(LayoutNet {
            name: parts[1].to_string(),
            points: Vec::new(),
            layer: parts[2].to_string(),
            width: parts[3].parse().ok()?,
        })
    } else {
        None
    }
}

fn parse_violation_line(line: &str) -> Option<DrcViolation> {
    let parts: Vec<&str> = line.splitn(2, ':').collect();
    if parts.len() == 2 {
        let rule = parts[0].trim().to_string();
        let msg = parts[1].trim().to_string();
        Some(DrcViolation {
            rule,
            severity: "error".to_string(),
            message: msg,
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
            layer: None,
        })
    } else {
        None
    }
}

#[command]
pub fn run_drc_check(layout_file: String) -> Result<Vec<DrcViolation>, String> {
    let content = std::fs::read_to_string(&layout_file).map_err(|e| e.to_string())?;
    let mut violations = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("violation") {
            if let Some(v) = parse_violation_line(line) {
                violations.push(v);
            }
        }
    }

    Ok(violations)
}

#[command]
pub fn get_cell_library() -> Result<Vec<String>, String> {
    Ok(vec![
        "sky130_fd_sc_hd__and2_0".to_string(),
        "sky130_fd_sc_hd__and2_1".to_string(),
        "sky130_fd_sc_hd__and2_2".to_string(),
        "sky130_fd_sc_hd__and3_0".to_string(),
        "sky130_fd_sc_hd__and3_1".to_string(),
        "sky130_fd_sc_hd__and4_0".to_string(),
        "sky130_fd_sc_hd__and4_1".to_string(),
        "sky130_fd_sc_hd__buf_0".to_string(),
        "sky130_fd_sc_hd__buf_1".to_string(),
        "sky130_fd_sc_hd__buf_2".to_string(),
        "sky130_fd_sc_hd__dfrtp_1".to_string(),
        "sky130_fd_sc_hd__dfstp_1".to_string(),
        "sky130_fd_sc_hd__inv_0".to_string(),
        "sky130_fd_sc_hd__inv_1".to_string(),
        "sky130_fd_sc_hd__inv_2".to_string(),
        "sky130_fd_sc_hd__mux2_0".to_string(),
        "sky130_fd_sc_hd__mux2_1".to_string(),
        "sky130_fd_sc_hd__nand2_0".to_string(),
        "sky130_fd_sc_hd__nand2_1".to_string(),
        "sky130_fd_sc_hd__nor2_0".to_string(),
        "sky130_fd_sc_hd__nor2_1".to_string(),
        "sky130_fd_sc_hd__or2_0".to_string(),
        "sky130_fd_sc_hd__or2_1".to_string(),
        "sky130_fd_sc_hd__xnor2_0".to_string(),
        "sky130_fd_sc_hd__xor2_0".to_string(),
    ])
}
