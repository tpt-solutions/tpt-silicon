//! `tpt-silicon-interposer` CLI: validate an interposer layout file or write the
//! canonical inline-row example. Logic lives in the library; this binary
//! only parses args and prints.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "tpt-silicon-interposer", about = "Interposer/chiplet layout model (RFC-001 §7)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate a layout JSON file; exits non-zero on any issue.
    Validate { path: PathBuf },
    /// Write the canonical inline-row example layout to a JSON file.
    Example {
        path: PathBuf,
        /// Chiplets as `id:width_nm x height_nm`, placed left to right.
        #[arg(long = "chiplet", value_name = "ID:WxH", default_value = "core:2500x2500")]
        chiplet: Vec<String>,
        /// Gap between chiplets, nm.
        #[arg(long, default_value_t = 500)]
        gap_nm: i64,
    },
}

fn parse_chiplet(spec: &str) -> Option<(&str, i64, i64)> {
    let (id, dims) = spec.split_once(':')?;
    let (w, h) = dims.split_once('x')?;
    Some((id, w.parse().ok()?, h.parse().ok()?))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Validate { path } => {
            let layout = match tpt_silicon_interposer::from_json_file(&path) {
                Ok(layout) => layout,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let issues = tpt_silicon_interposer::validate(&layout);
            if issues.is_empty() {
                println!(
                    "{}: valid ({} chiplets, {} sites, extent {:?} nm)",
                    path.display(),
                    layout.dies.len(),
                    layout.sites.len(),
                    layout.extent_nm
                );
                ExitCode::SUCCESS
            } else {
                for issue in &issues {
                    println!("{issue:?}");
                }
                ExitCode::FAILURE
            }
        }
        Command::Example { path, chiplet, gap_nm } => {
            let mut chiplets = Vec::new();
            for spec in &chiplet {
                match parse_chiplet(spec) {
                    Some(parsed) => chiplets.push(parsed),
                    None => {
                        eprintln!("error: bad --chiplet spec `{spec}` (want ID:WxH)");
                        return ExitCode::FAILURE;
                    }
                }
            }
            let layout = tpt_silicon_interposer::InterposerLayout::inline_row(
                "example-pkg",
                &chiplets,
                gap_nm,
            );
            let issues = tpt_silicon_interposer::validate(&layout);
            if !issues.is_empty() {
                eprintln!("error: generated example failed validation: {issues:?}");
                return ExitCode::FAILURE;
            }
            match tpt_silicon_interposer::to_json_pretty(&layout) {
                Ok(json) => {
                    if let Err(e) = std::fs::write(&path, json + "\n") {
                        eprintln!("error: {e}");
                        return ExitCode::FAILURE;
                    }
                    println!("wrote {}", path.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
