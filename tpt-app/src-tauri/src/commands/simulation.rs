use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::command;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SignalInfo {
    pub name: String,
    pub width: usize,
    pub signal_type: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SimulationConfig {
    pub tptir_path: String,
    pub vcd_path: Option<String>,
    pub max_cycles: Option<u64>,
    pub clock_signal: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SimulationResult {
    pub success: bool,
    pub vcd_path: Option<String>,
    pub signals: Vec<SignalInfo>,
    pub cycles: u64,
    pub log: String,
}

#[command]
pub fn parse_vcd_signals(vcd_path: String) -> Result<Vec<SignalInfo>, String> {
    let content = std::fs::read_to_string(&vcd_path).map_err(|e| e.to_string())?;
    let mut signals = Vec::new();
    let mut current_scope = String::new();

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("$scope") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                current_scope = parts[2].to_string();
            }
        } else if line.starts_with("$var") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 5 {
                let width: usize = parts[2].parse().unwrap_or(1);
                let id = parts[3].to_string();
                let name = parts[4].to_string();
                signals.push(SignalInfo {
                    name: if current_scope.is_empty() {
                        name.clone()
                    } else {
                        format!("{}.{}", current_scope, name)
                    },
                    width,
                    signal_type: match parts[1] {
                        "wire" => "wire".to_string(),
                        "reg" => "reg".to_string(),
                        "integer" => "integer".to_string(),
                        _ => "unknown".to_string(),
                    },
                });
            }
        } else if line.starts_with("$enddefinitions") {
            break;
        }
    }

    Ok(signals)
}

#[command]
pub fn read_vcd_values(
    vcd_path: String,
    signal_id: String,
    max_samples: Option<usize>,
) -> Result<Vec<(u64, String)>, String> {
    let content = std::fs::read_to_string(&vcd_path).map_err(|e| e.to_string())?;
    let mut values = Vec::new();
    let mut current_time: u64 = 0;
    let limit = max_samples.unwrap_or(10000);

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            if let Ok(t) = line[1..].parse::<u64>() {
                current_time = t;
            }
        } else if !line.starts_with('$') && !line.is_empty() {
            if line.len() > 1 && line.starts_with('b') {
                let parts: Vec<&str> = line[1..].splitn(2, ' ').collect();
                if parts.len() == 2 && parts[1] == &signal_id {
                    values.push((current_time, parts[0].to_string()));
                }
            } else if line.len() >= 2 {
                let last_char = line.chars().last().unwrap();
                let id = &line[1..];
                if id == signal_id {
                    values.push((current_time, last_char.to_string()));
                }
            }
        }

        if values.len() >= limit {
            break;
        }
    }

    Ok(values)
}

#[command]
pub fn load_tptir_info(tptir_path: String) -> Result<SimulationConfig, String> {
    let path = PathBuf::from(&tptir_path);
    if !path.exists() {
        return Err(format!("File not found: {}", tptir_path));
    }

    let vcd_path = path.with_extension("vcd");

    Ok(SimulationConfig {
        tptir_path,
        vcd_path: Some(vcd_path.to_string_lossy().to_string()),
        max_cycles: Some(1000),
        clock_signal: Some("clk".to_string()),
    })
}
