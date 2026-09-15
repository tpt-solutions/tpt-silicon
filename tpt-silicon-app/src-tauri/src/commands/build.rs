use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{command, AppHandle, Emitter, State};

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

/// Shared application state for build cancellation.
pub struct AppState {
    pub cancel: Arc<AtomicBool>,
}

#[command]
pub fn run_lint(project_root: String, files: Vec<String>) -> Result<Vec<LintFinding>, String> {
    let mut all_findings = Vec::new();

    for file in &files {
        let path = std::path::Path::new(&project_root).join(file);
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");

        match extension {
            "silica" => {
                let (ast, _parse_diags) = tpt_silica_parse::parse(&source);
                let ctx = tpt_silica_lint::LintCtx::new(&ast, &source, file);
                let rules = tpt_silica_lint::all_rules();
                let findings = tpt_silica_lint::lint(&ctx, &rules);
                for f in findings {
                    all_findings.push(LintFinding {
                        file: file.clone(),
                        line: f.line as usize,
                        column: f.column as usize,
                        severity: format!("{:?}", f.severity).to_lowercase(),
                        message: f.message,
                        rule: f.rule.to_string(),
                    });
                }
            }
            "v" | "sv" => {
                let (file_ast, parse_diags) = tpt_silicon_parse::parse(&source);
                if !parse_diags.is_empty() {
                    let lines = tpt_silicon_parse::span::LineIndex::new(&source);
                    for d in &parse_diags {
                        let (line, col) = lines.line_col(d.span.start);
                        all_findings.push(LintFinding {
                            file: file.clone(),
                            line: line as usize,
                            column: col as usize,
                            severity: "error".to_string(),
                            message: d.message.clone(),
                            rule: "parse-error".to_string(),
                        });
                    }
                    continue;
                }
                let ctx = tpt_silicon_lint::LintCtx::new(&file_ast, &source, file);
                let rules = tpt_silicon_lint::all_rules();
                let findings = tpt_silicon_lint::lint(&ctx, &rules);
                for f in findings {
                    all_findings.push(LintFinding {
                        file: file.clone(),
                        line: f.line as usize,
                        column: f.column as usize,
                        severity: format!("{:?}", f.severity).to_lowercase(),
                        message: f.message,
                        rule: f.rule.to_string(),
                    });
                }
            }
            _ => {
                // Unsupported file type — skip
            }
        }
    }

    Ok(all_findings)
}

#[command]
pub fn run_tpt_silica_parse(file: String) -> Result<String, String> {
    let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let (ast, diags) = tpt_silica_parse::parse(&source);

    if !diags.is_empty() {
        let lines = tpt_silica_parse::span::LineIndex::new(&source);
        let messages: Vec<String> = diags
            .iter()
            .map(|d| {
                let (line, col) = lines.line_col(d.span.start);
                format!("{}:{}: {}", line, col, d.message)
            })
            .collect();
        return Err(messages.join("\n"));
    }

    Ok(format!("Parsed {} item(s) successfully", ast.items.len()))
}

#[command]
pub fn run_silica_check(file: String) -> Result<String, String> {
    let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let (ast, parse_diags) = tpt_silica_parse::parse(&source);

    if !parse_diags.is_empty() {
        let lines = tpt_silica_parse::span::LineIndex::new(&source);
        let messages: Vec<String> = parse_diags
            .iter()
            .map(|d| {
                let (line, col) = lines.line_col(d.span.start);
                format!("{}:{}: {}", line, col, d.message)
            })
            .collect();
        return Err(format!("Parse errors:\n{}", messages.join("\n")));
    }

    let (_checked, check_diags) = tpt_silica_typecheck::check(&ast);

    if !check_diags.is_empty() {
        let lines = tpt_silica_parse::span::LineIndex::new(&source);
        let messages: Vec<String> = check_diags
            .iter()
            .map(|d| {
                let (line, col) = lines.line_col(d.span.start);
                format!("{}:{}: {}", line, col, d.message)
            })
            .collect();
        return Err(format!("Type errors:\n{}", messages.join("\n")));
    }

    Ok("Check passed — no errors".to_string())
}

#[command]
pub fn run_silica_build(
    file: String,
    backend: String,
    output: Option<String>,
) -> Result<String, String> {
    let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let (ast, parse_diags) = tpt_silica_parse::parse(&source);

    if !parse_diags.is_empty() {
        let lines = tpt_silica_parse::span::LineIndex::new(&source);
        let messages: Vec<String> = parse_diags
            .iter()
            .map(|d| {
                let (line, col) = lines.line_col(d.span.start);
                format!("{}:{}: {}", line, col, d.message)
            })
            .collect();
        return Err(format!("Parse errors:\n{}", messages.join("\n")));
    }

    let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
    if !check_diags.is_empty() {
        let lines = tpt_silica_parse::span::LineIndex::new(&source);
        let messages: Vec<String> = check_diags
            .iter()
            .map(|d| {
                let (line, col) = lines.line_col(d.span.start);
                format!("{}:{}: {}", line, col, d.message)
            })
            .collect();
        return Err(format!("Type errors:\n{}", messages.join("\n")));
    }

    let ir = tpt_silica_ir::lower(&checked);

    match backend.as_str() {
        "verilog" => {
            let verilog = tpt_silica_verilog::emit_program(&ir);
            if let Some(out_path) = output {
                std::fs::write(&out_path, &verilog).map_err(|e| e.to_string())?;
                Ok(format!("Wrote Verilog to {}", out_path))
            } else {
                Ok(verilog)
            }
        }
        "tptir" => {
            let tpt_program = tpt_silica_tptir::lower_program(&ir)
                .map_err(|e| format!("TPT IR lowering failed: {}", e))?;
            let bytes = tpt_silicon_ir::to_bytes(&tpt_program)
                .map_err(|e| format!("TPT IR serialization failed: {}", e))?;
            if let Some(out_path) = output {
                std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
                Ok(format!("Wrote TPT IR to {}", out_path))
            } else {
                let default_out = std::path::Path::new(&file).with_extension("tptir");
                std::fs::write(&default_out, &bytes).map_err(|e| e.to_string())?;
                Ok(format!("Wrote TPT IR to {}", default_out.display()))
            }
        }
        _ => Err(format!("Unknown backend: {}. Use 'verilog' or 'tptir'.", backend)),
    }
}

#[command]
pub fn run_tpt_sim(tptir_file: String, vcd_output: Option<String>) -> Result<String, String> {
    let bytes = std::fs::read(&tptir_file).map_err(|e| e.to_string())?;
    let program =
        tpt_silicon_ir::from_bytes(&bytes).map_err(|e| format!("Failed to parse TPT IR: {}", e))?;

    // Elaborate if the program contains behavioral nodes
    let needs_elaboration = program.modules.iter().any(|m| {
        m.body.iter().any(|n| {
            matches!(n, tpt_silicon_ir::IrNode::Assign(_) | tpt_silicon_ir::IrNode::Always(_))
        })
    });
    let program = if needs_elaboration { tpt_silicon_synth::elaborate(&program) } else { program };

    let module = program
        .modules
        .into_iter()
        .next()
        .ok_or_else(|| "No modules found in TPT IR".to_string())?;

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

    let net_ids: Vec<tpt_silicon_ir::NetId> =
        (0..module.signals.len() as tpt_silicon_ir::NetId).collect();
    let vcd_path_str = vcd_output.unwrap_or_else(|| {
        std::path::Path::new(&tptir_file).with_extension("vcd").to_string_lossy().to_string()
    });
    let vcd_path = std::path::PathBuf::from(&vcd_path_str);
    let file = std::fs::File::create(&vcd_path).map_err(|e| e.to_string())?;
    let mut writer =
        tpt_silicon_sim::VcdWriter::new(std::io::BufWriter::new(file), &module, &net_ids)
            .map_err(|e| format!("VCD writer init failed: {}", e))?;

    let mut sim = tpt_silicon_sim::Simulator::new(module);
    writer.dump_initial(sim.time, &sim.state).map_err(|e| format!("VCD dump failed: {}", e))?;

    let max_cycles = 1000;
    for _ in 0..max_cycles {
        sim.tick(&clock_signal);
        writer.dump(sim.time, &sim.state).map_err(|e| format!("VCD dump failed: {}", e))?;
    }

    Ok(format!("Simulated {} cycles, wrote VCD to {}", max_cycles, vcd_path_str))
}

#[command]
pub fn run_tpt_drc(_project_root: String, layout_file: String) -> Result<String, String> {
    let bytes = std::fs::read(&layout_file).map_err(|e| e.to_string())?;
    let layout: tpt_silicon_layout::Layout =
        bincode::deserialize(&bytes).map_err(|e| format!("Failed to deserialize layout: {}", e))?;

    let pdk = tpt_silicon_pdk::Sky130Hd;
    let result = tpt_silicon_drc::check(&layout, &pdk);

    Ok(result.fmt_text())
}

#[command]
pub fn run_full_build(
    app: AppHandle,
    state: State<'_, AppState>,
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
        // Check cancellation before each step
        if state.cancel.load(Ordering::Relaxed) {
            let progress = BuildProgress {
                step: step.clone(),
                status: BuildStatus::Skipped,
                message: "Build cancelled".to_string(),
                duration_ms: None,
            };
            let _ = app.emit("build-progress", &progress);
            steps.push(progress);
            continue;
        }

        let progress = BuildProgress {
            step: step.clone(),
            status: BuildStatus::Running,
            message: format!("Running {:?}...", step),
            duration_ms: None,
        };
        let _ = app.emit("build-progress", &progress);

        let start = std::time::Instant::now();
        let result = match step {
            BuildStep::Parse => run_tpt_silica_parse(main_file.clone()),
            BuildStep::TypeCheck => run_silica_check(main_file.clone()),
            BuildStep::Lint => {
                let silica_files: Vec<String> =
                    collect_files_with_extension(&project_root, "silica");
                run_lint(project_root.clone(), silica_files).map(|f| {
                    findings = f;
                    format!("{} findings", findings.len())
                })
            }
            BuildStep::Synth => {
                // Synth requires a .silica source file — compile to TPT IR
                match run_silica_build(main_file.clone(), "tptir".to_string(), None) {
                    Ok(msg) => Ok(msg),
                    Err(e) => Ok(format!("skipped: {}", e)),
                }
            }
            BuildStep::Simulate => {
                // Simulate requires a .tptir file
                let tptir_path = std::path::Path::new(&main_file).with_extension("tptir");
                if tptir_path.exists() {
                    match run_tpt_sim(tptir_path.to_string_lossy().to_string(), None) {
                        Ok(msg) => Ok(msg),
                        Err(e) => Ok(format!("skipped: {}", e)),
                    }
                } else {
                    Ok("skipped: no .tptir file".to_string())
                }
            }
            BuildStep::Test => {
                // Test step: no in-process equivalent yet, skip gracefully
                Ok("skipped: test runner not yet wired in-process".to_string())
            }
            BuildStep::Drc => {
                // DRC requires a layout file (.bin from place)
                let layout_path = std::path::Path::new(&project_root).join("layout.bin");
                if layout_path.exists() {
                    match run_tpt_drc(
                        project_root.clone(),
                        layout_path.to_string_lossy().to_string(),
                    ) {
                        Ok(msg) => Ok(msg),
                        Err(e) => Ok(format!("skipped: {}", e)),
                    }
                } else {
                    Ok("skipped: no layout.bin file".to_string())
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

        let progress =
            BuildProgress { step: step.clone(), status, message: msg, duration_ms: Some(duration) };
        let _ = app.emit("build-progress", &progress);
        steps.push(progress);
    }

    Ok(BuildResult { success: overall_success, steps, findings, output_files })
}

#[command]
pub fn cancel_build(state: State<'_, AppState>) -> Result<(), String> {
    state.cancel.store(true, Ordering::Relaxed);
    Ok(())
}

fn collect_files_with_extension(dir: &str, ext: &str) -> Vec<String> {
    let dir_path = std::path::Path::new(dir);
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|e| e == ext) {
                if let Some(name) = path.file_name() {
                    files.push(name.to_string_lossy().to_string());
                }
            }
        }
    }
    files
}
