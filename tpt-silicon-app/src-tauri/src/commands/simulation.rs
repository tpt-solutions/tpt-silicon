use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::command;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SignalInfo {
    pub name: String,
    pub signal_id: String,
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
    let mut scope_stack: Vec<String> = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("$scope") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                scope_stack.push(parts[2].to_string());
            }
        } else if line.starts_with("$upscope") {
            scope_stack.pop();
        } else if line.starts_with("$var") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 5 {
                let width: usize = parts[2].parse().unwrap_or(1);
                let id = parts[3].to_string();
                let name = parts[4].to_string();
                let full_name = if scope_stack.is_empty() {
                    name.clone()
                } else {
                    format!("{}.{}", scope_stack.join("."), name)
                };
                signals.push(SignalInfo {
                    name: full_name,
                    signal_id: id,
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
        if let Some(stripped) = line.strip_prefix('#') {
            if let Ok(t) = stripped.parse::<u64>() {
                current_time = t;
            }
        } else if !line.starts_with('$') && !line.is_empty() {
            if line.len() > 1 && line.starts_with('b') {
                let parts: Vec<&str> = line[1..].splitn(2, ' ').collect();
                if parts.len() == 2 && parts[1] == signal_id {
                    values.push((current_time, parts[0].to_string()));
                }
            } else if line.len() == 1 {
                // Single-char scalar without signal id — skip (ambiguous VCD line)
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
pub fn read_vcd_time_range(vcd_path: String) -> Result<u64, String> {
    let content = std::fs::read_to_string(&vcd_path).map_err(|e| e.to_string())?;
    let mut max_time: u64 = 0;

    for line in content.lines() {
        let line = line.trim();
        if let Some(stripped) = line.strip_prefix('#') {
            if let Ok(t) = stripped.parse::<u64>() {
                if t > max_time {
                    max_time = t;
                }
            }
        }
    }

    Ok(max_time)
}

/// Loads simulation config from a `.tptir` file by deserializing the TPT IR
/// and deriving clock signal / module info from the actual design.
#[command]
pub fn load_tptir_info(tptir_path: String) -> Result<SimulationConfig, String> {
    let path = PathBuf::from(&tptir_path);
    if !path.exists() {
        return Err(format!("File not found: {}", tptir_path));
    }

    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.is_empty() {
        return Err("TPT IR file is empty".to_string());
    }

    let program =
        tpt_silicon_ir::from_bytes(&bytes).map_err(|e| format!("Failed to parse TPT IR: {}", e))?;

    let module = program.modules.first().ok_or_else(|| "No modules found in TPT IR".to_string())?;

    // Derive clock signal: first port named clk/clock, else first 1-bit input port
    let clock_signal = module
        .ports
        .iter()
        .find(|p| {
            matches!(p.direction, tpt_silicon_ir::PortDirection::Input)
                && (p.name == "clk" || p.name == "clock")
        })
        .or_else(|| {
            module.ports.iter().find(|p| {
                matches!(p.direction, tpt_silicon_ir::PortDirection::Input) && p.ty.width == 1
            })
        })
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "clk".to_string());

    let vcd_path = path.with_extension("vcd");

    Ok(SimulationConfig {
        tptir_path,
        vcd_path: Some(vcd_path.to_string_lossy().to_string()),
        max_cycles: Some(1000),
        clock_signal: Some(clock_signal),
    })
}
