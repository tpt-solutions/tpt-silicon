//! CLI: `tpt-cam` — manufacturing export for a `.pcb.json` design file.

use std::path::PathBuf;

use clap::Parser;
use tpt_silicon_cam::{ExportTarget, ManufacturingExporter, PcbDesign, StandardCamExporter};

#[derive(Parser, Debug)]
#[command(name = "tpt-cam", about = "PCB manufacturing exporter")]
struct Cli {
    /// Path to a JSON-encoded `PcbDesign`.
    #[arg(long)]
    design: PathBuf,

    /// Output zip file.
    #[arg(long, default_value = "fab.zip")]
    out: PathBuf,
}

fn main() {
    let cli = Cli::parse();

    let json = std::fs::read_to_string(&cli.design)
        .unwrap_or_else(|e| panic!("read {}: {e}", cli.design.display()));
    let design: PcbDesign =
        serde_json::from_str(&json).unwrap_or_else(|e| panic!("parse design json: {e}"));

    let exporter = StandardCamExporter { kind: tpt_silicon_cam::ExportKind::GerberZip };
    let bundle = exporter
        .export(&design, ExportTarget::Zip { output_path: cli.out.to_string_lossy().to_string() })
        .expect("export");
    eprintln!("wrote {} files to {}", bundle.files.len(), cli.out.display());
    for f in bundle.files.iter().take(8) {
        eprintln!("  {}", f.name);
    }
    if bundle.files.len() > 8 {
        eprintln!("  ... and {} more", bundle.files.len() - 8);
    }
}
