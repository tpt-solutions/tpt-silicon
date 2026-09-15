use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;
use tpt_silicon_lint::{all_rules, lint, LintCtx, Severity};

#[derive(Parser)]
#[command(
    name = "tpt-silicon-lint",
    about = "Lint Verilog/SystemVerilog files against TPT Silicon's rule set"
)]
struct Cli {
    /// Verilog/SystemVerilog files to lint.
    files: Vec<PathBuf>,
    /// Emit findings as JSON instead of human-readable text (for CI).
    #[arg(long)]
    json: bool,
    /// Exit non-zero only if a finding at or above this severity is present.
    #[arg(long, default_value = "warning")]
    fail_on: String,
    /// List all available rules and exit.
    #[arg(long)]
    list_rules: bool,
}

fn parse_severity(s: &str) -> Severity {
    match s.to_lowercase().as_str() {
        "error" => Severity::Error,
        "info" => Severity::Info,
        _ => Severity::Warning,
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let rules = all_rules();

    if cli.list_rules {
        for r in &rules {
            println!("{:<32} [{:?}] {}", r.id, r.default_severity, r.description);
        }
        return ExitCode::SUCCESS;
    }

    if cli.files.is_empty() {
        eprintln!("usage: tpt-silicon-lint [--json] [--fail-on error|warning|info] <files...>");
        return ExitCode::FAILURE;
    }

    let fail_on = parse_severity(&cli.fail_on);
    let mut all_findings = Vec::new();
    let mut had_failure = false;

    for path in &cli.files {
        let source = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: failed to read {}: {e}", path.display());
                had_failure = true;
                continue;
            }
        };
        let file_name = path.display().to_string();
        let (file, parse_diags) = tpt_silicon_parse::parse(&source);
        if !parse_diags.is_empty() {
            eprint!(
                "{}",
                tpt_silicon_parse::diagnostics::render_all(&parse_diags, &source, &file_name)
            );
            had_failure = true;
            continue;
        }
        let ctx = LintCtx::new(&file, &source, &file_name);
        let findings = lint(&ctx, &rules);
        if findings.iter().any(|f| f.severity >= fail_on) {
            had_failure = true;
        }
        if cli.json {
            all_findings.push((file_name, findings));
        } else {
            for f in &findings {
                println!(
                    "{}:{}:{}: [{:?}] {} ({})",
                    file_name, f.line, f.column, f.severity, f.message, f.rule
                );
            }
        }
    }

    if cli.json {
        #[derive(serde::Serialize)]
        struct FileReport<'a> {
            file: &'a str,
            findings: &'a [tpt_silicon_lint::Finding],
        }
        let report: Vec<FileReport> =
            all_findings.iter().map(|(file, findings)| FileReport { file, findings }).collect();
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    }

    if had_failure {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
