use serde::{Deserialize, Serialize};
use std::process::Command;
use tauri::command;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ToolStatus {
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ToolsCheckResult {
    pub tools: Vec<ToolStatus>,
    pub all_available: bool,
}

fn check_tool_on_path(name: &str) -> ToolStatus {
    let result = if cfg!(target_os = "windows") {
        Command::new("where").arg(name).output()
    } else {
        Command::new("command").args(["-v", name]).output()
    };

    match result {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let path = if stdout.is_empty() { None } else { Some(stdout) };
            ToolStatus { name: name.to_string(), available: true, path }
        }
        _ => ToolStatus { name: name.to_string(), available: false, path: None },
    }
}

#[command]
pub fn check_tools() -> ToolsCheckResult {
    let tool_names = vec!["silica", "tpt-lint", "tpt-sim", "tpt-drc", "tpt-synth", "tpt-place"];

    let tools: Vec<ToolStatus> =
        tool_names.into_iter().map(|name| check_tool_on_path(name)).collect();

    let all_available = tools.iter().all(|t| t.available);

    ToolsCheckResult { tools, all_available }
}
