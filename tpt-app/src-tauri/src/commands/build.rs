use serde::{Deserialize, Serialize};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{command, AppHandle, Emitter};
use std::thread;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum BuildStep {
    Parse,
    TypeCheck,
    Lint,
    Synth,
    Simulate,
    Test,
    Drc,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum BuildStatus {
    Pending,
    Running,
    Success,
    Failed,
    Skipped,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BuildProgress {
    pub step: BuildStep,
    pub status: BuildStatus,
    pub message: String,
    pub duration_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LintFinding {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub severity: String,
    pub message: String,
    pub rule: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BuildResult {
    pub success: bool,
    pub steps: Vec<BuildProgress>,
    pub findings: Vec<LintFinding>,
    pub output_files: Vec<String>,
}

fn run_tool(
    tool: &str,
    args: &[&str],
    cwd: &str,
) -> Result<(bool, String, String), String> {
    let output = Command::new(tool)
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("failed to run {}: {}", tool, e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok((output.status.success(), stdout, stderr))
}

#[command]
pub fn run_lint(project_root: String, files: Vec<String>) -> Result<Vec<LintFinding>, String> {
    let mut all_findings = Vec::new();

    for file in &files {
        let path = std::path::Path::new(&project_root).join(file);

        let (_, stdout, _stderr) = run_tool(
            "tpt-lint",
            &["--json", &path.to_string_lossy()],
            &project_root,
        )?;

        if !stdout.is_empty() {
            if let Ok(reports) = serde_json::from_str::<Vec<serde_json::Value>>(&stdout) {
                for report in &reports {
                    if let Some(findings) = report.get("findings").and_then(|f| f.as_array()) {
                        for finding in findings {
                            all_findings.push(LintFinding {
                                file: file.clone(),
                                line: finding.get("line").and_then(|l| l.as_u64()).unwrap_or(0) as usize,
                                column: finding.get("column").and_then(|c| c.as_u64()).unwrap_or(0) as usize,
                                severity: finding.get("severity").and_then(|s| s.as_str()).unwrap_or("warning").to_string(),
                                message: finding.get("message").and_then(|m| m.as_str()).unwrap_or("").to_string(),
                                rule: finding.get("rule").and_then(|r| r.as_str()).unwrap_or("").to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    Ok(all_findings)
}

#[command]
pub fn run_silica_parse(file: String) -> Result<String, String> {
    let path = std::path::Path::new(&file);
    let dir = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();

    let (success, stdout, stderr) = run_tool("silica", &["parse", &file], &dir)?;

    if success {
        Ok(stdout)
    } else {
        Err(stderr)
    }
}

#[command]
pub fn run_silica_check(file: String) -> Result<String, String> {
    let path = std::path::Path::new(&file);
    let dir = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();

    let (success, stdout, stderr) = run_tool("silica", &["check", &file], &dir)?;

    if success {
        Ok(stdout)
    } else {
        Err(stderr)
    }
}

#[command]
pub fn run_silica_build(
    file: String,
    backend: String,
    output: Option<String>,
) -> Result<String, String> {
    let path = std::path::Path::new(&file);
    let dir = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();

    let mut args = vec!["build", &file, "--backend", &backend];
    let out_str;
    if let Some(ref out) = output {
        out_str = out.clone();
        args.push("--output");
        args.push(&out_str);
    }

    let (success, stdout, stderr) = run_tool("silica", &args, &dir)?;

    if success {
        Ok(stdout)
    } else {
        Err(stderr)
    }
}

#[command]
pub fn run_tpt_sim(tptir_file: String, vcd_output: Option<String>) -> Result<String, String> {
    let path = std::path::Path::new(&tptir_file);
    let dir = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();

    let mut args: Vec<&str> = vec![&tptir_file];
    let out_str;
    if let Some(ref out) = vcd_output {
        out_str = out.clone();
        args.push("--vcd");
        args.push(&out_str);
    }

    let (success, stdout, stderr) = run_tool("tpt-sim", &args, &dir)?;

    if success {
        Ok(stdout)
    } else {
        Err(stderr)
    }
}

#[command]
pub fn run_tpt_drc(project_root: String, layout_file: String) -> Result<String, String> {
    let (success, stdout, stderr) = run_tool(
        "tpt-drc",
        &[&layout_file],
        &project_root,
    )?;

    if success {
        Ok(stdout)
    } else {
        Err(stderr)
    }
}

#[command]
pub fn run_full_build(
    app: AppHandle,
    project_root: String,
    main_file: String,
) -> Result<BuildResult, String> {
    let mut steps = Vec::new();
    let mut findings = Vec::new();
    let output_files = Vec::new();
    let mut overall_success = true;

    let all_steps = vec![
        (BuildStep::Parse, "parse"),
        (BuildStep::TypeCheck, "check"),
        (BuildStep::Lint, "lint"),
        (BuildStep::Synth, "synth"),
        (BuildStep::Simulate, "sim"),
        (BuildStep::Test, "test"),
        (BuildStep::Drc, "drc"),
    ];

    for (step, _label) in &all_steps {
        let progress = BuildProgress {
            step: step.clone(),
            status: BuildStatus::Running,
            message: format!("Running {:?}...", step),
            duration_ms: None,
        };
        let _ = app.emit("build-progress", &progress);

        let start = std::time::Instant::now();
        let result = match step {
            BuildStep::Parse => run_silica_parse(main_file.clone()),
            BuildStep::TypeCheck => run_silica_check(main_file.clone()),
            BuildStep::Lint => {
                let silica_files: Vec<String> = std::fs::read_dir(&project_root)
                    .map_err(|e| e.to_string())?
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().map_or(false, |ext| ext == "silica"))
                    .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
                    .collect();
                run_lint(project_root.clone(), silica_files).map(|f| {
                    findings = f;
                    format!("{} findings", findings.len())
                })
            }
            BuildStep::Synth => {
                match run_tool("tpt-synth", &[&main_file], &project_root) {
                    Ok((success, stdout, stderr)) => {
                        if success {
                            Ok(stdout)
                        } else {
                            Err(stderr)
                        }
                    }
                    Err(e) => Ok(format!("skipped: {}", e)),
                }
            }
            BuildStep::Simulate => {
                match run_tool("tpt-sim", &[&main_file], &project_root) {
                    Ok((success, stdout, stderr)) => {
                        if success {
                            Ok(stdout)
                        } else {
                            Err(stderr)
                        }
                    }
                    Err(e) => Ok(format!("skipped: {}", e)),
                }
            }
            BuildStep::Test => {
                match run_tool("tpt-test", &[&main_file], &project_root) {
                    Ok((success, stdout, stderr)) => {
                        if success {
                            Ok(stdout)
                        } else {
                            Err(stderr)
                        }
                    }
                    Err(e) => Ok(format!("skipped: {}", e)),
                }
            }
            BuildStep::Drc => {
                match run_tool("tpt-drc", &[&main_file], &project_root) {
                    Ok((success, stdout, stderr)) => {
                        if success {
                            Ok(stdout)
                        } else {
                            Err(stderr)
                        }
                    }
                    Err(e) => Ok(format!("skipped: {}", e)),
                }
            }
        };
        let duration = start.elapsed().as_millis() as u64;

        let status = if result.is_ok() {
            BuildStatus::Success
        } else {
            overall_success = false;
            BuildStatus::Failed
        };

        let msg = match &result {
            Ok(m) => m.clone(),
            Err(e) => e.clone(),
        };

        let progress = BuildProgress {
            step: step.clone(),
            status,
            message: msg,
            duration_ms: Some(duration),
        };
        let _ = app.emit("build-progress", &progress);
        steps.push(progress);
    }

    Ok(BuildResult {
        success: overall_success,
        steps,
        findings,
        output_files,
    })
}

#[command]
pub fn cancel_build() -> Result<(), String> {
    Ok(())
}
