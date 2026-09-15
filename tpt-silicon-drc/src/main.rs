use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;
use tpt_silicon_pdk::Pdk;

#[derive(Parser)]
#[command(name = "tpt-silicon-drc", about = "TPT Silicon design rule checker")]
struct Cli {
    /// Input TPT IR file (bincode, as written by tpt-silicon-synth).
    input: PathBuf,
    /// Output as JSON.
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let bytes = match std::fs::read(&cli.input) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: failed to read {}: {e}", cli.input.display());
            return ExitCode::FAILURE;
        }
    };

    let program = match tpt_silicon_ir::from_bytes(&bytes) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: failed to parse TPT IR: {e}");
            return ExitCode::FAILURE;
        }
    };

    let pdk = tpt_silicon_pdk::Sky130Hd;
    let module = match program.modules.first() {
        Some(m) => m,
        None => {
            eprintln!("error: no modules in input");
            return ExitCode::FAILURE;
        }
    };

    // Build a minimal layout from the synthesized netlist for DRC checking
    let die = tpt_silicon_layout::geometry::Rect::new(0, 0, 50000, 50000);
    let mut layout =
        tpt_silicon_layout::Layout::new(&module.name, die, pdk.tech().site_height_nm as i64);

    // Place cells in a simple row
    let mut x: i64 = 0;
    for node in &module.body {
        if let tpt_silicon_ir::IrNode::Instance(inst) = node {
            if let Some(cell_def) = pdk.cell_by_name(&inst.module) {
                layout.placements.push(tpt_silicon_layout::placement::CellPlacement {
                    instance_name: inst.name.clone(),
                    cell_name: inst.module.clone(),
                    position: tpt_silicon_layout::geometry::Point::new(x, 3000),
                    width: cell_def.width_nm as i64,
                    orientation: tpt_silicon_layout::placement::Orientation::R0,
                });
                x += cell_def.width_nm as i64;
            }
        }
    }

    // Run DRC
    let result = tpt_silicon_drc::check(&layout, &pdk);

    if cli.json {
        println!("{}", result.fmt_json());
    } else {
        print!("{}", result.fmt_text());
    }

    if result.summary.errors > 0 {
        eprintln!("\nDRC FAILED: {} errors found", result.summary.errors);
        ExitCode::FAILURE
    } else {
        println!("\nDRC PASSED");
        ExitCode::SUCCESS
    }
}
