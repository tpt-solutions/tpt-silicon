use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use tpt_silicon_fmt::Config;

#[derive(Parser)]
#[command(name = "tpt-silicon-fmt", about = "Formats Verilog/SystemVerilog source files")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Files to format (when no subcommand is given).
    files: Vec<PathBuf>,

    /// Check formatting without writing; exit non-zero if any file differs.
    #[arg(long)]
    check: bool,

    /// Write formatted output back to each file instead of printing to stdout.
    #[arg(long)]
    write: bool,

    /// Path to a `tpt-silicon-fmt.toml`-style config file.
    #[arg(long)]
    config: Option<PathBuf>,

    /// Convert `always @*`/`always @(posedge ...)` to `always_comb`/`always_ff`.
    #[arg(long)]
    modernize_always: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Installs a git pre-commit hook that runs `tpt-silicon-fmt --check` on staged
    /// Verilog files, giving format-on-save-like behavior without editor
    /// integration.
    InstallGitHook,
}

fn load_config(cli: &Cli) -> Config {
    let mut cfg = match &cli.config {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => Config::parse(&text),
            Err(e) => {
                eprintln!("warning: failed to read config {}: {e}", path.display());
                Config::default()
            }
        },
        None => Config::default(),
    };
    if cli.modernize_always {
        cfg.modernize_always = true;
    }
    cfg
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Some(Command::InstallGitHook) = &cli.command {
        return install_git_hook();
    }

    if cli.files.is_empty() {
        eprintln!("usage: tpt-silicon-fmt [--check] [--write] <files...>");
        return ExitCode::FAILURE;
    }

    let config = load_config(&cli);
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
        let formatted = match tpt_silicon_fmt::format_source(&source, &config) {
            Ok(f) => f,
            Err(diags) => {
                let file_name = path.display().to_string();
                eprint!(
                    "{}",
                    tpt_silicon_parse::diagnostics::render_all(&diags, &source, &file_name)
                );
                had_failure = true;
                continue;
            }
        };
        if cli.check {
            if formatted != source {
                println!("would reformat {}", path.display());
                had_failure = true;
            }
        } else if cli.write {
            if formatted != source {
                if let Err(e) = std::fs::write(path, &formatted) {
                    eprintln!("error: failed to write {}: {e}", path.display());
                    had_failure = true;
                } else {
                    println!("formatted {}", path.display());
                }
            }
        } else {
            print!("{formatted}");
        }
    }

    if had_failure {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn install_git_hook() -> ExitCode {
    let hook_dir = PathBuf::from(".git/hooks");
    if !hook_dir.exists() {
        eprintln!("error: {} not found; run this from a git repository root", hook_dir.display());
        return ExitCode::FAILURE;
    }
    let hook_path = hook_dir.join("pre-commit");
    let script = r#"#!/bin/sh
# Installed by `tpt-silicon-fmt install-git-hook`.
files=$(git diff --cached --name-only --diff-filter=ACM | grep -E '\.(v|sv)$')
if [ -z "$files" ]; then
    exit 0
fi
tpt-silicon-fmt --check $files
"#;
    if let Err(e) = std::fs::write(&hook_path, script) {
        eprintln!("error: failed to write {}: {e}", hook_path.display());
        return ExitCode::FAILURE;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(&hook_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = std::fs::set_permissions(&hook_path, perms);
        }
    }
    println!("installed pre-commit hook at {}", hook_path.display());
    ExitCode::SUCCESS
}
