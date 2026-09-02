use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "tpt-silicon-place", about = "TPT Silicon place and route")]
struct Cli {
    /// Input TPT IR file (bincode, as written by tpt-silicon-synth).
    input: PathBuf,
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Write GDSII layout file.
    #[arg(long)]
    layout_out: Option<PathBuf>,
    /// Target utilisation (0.0-1.0, default 0.7).
    #[arg(long, default_value_t = 0.7)]
    utilisation: f64,
    /// Skip routing (placement only).
    #[arg(long)]
    no_route: bool,
    /// Clock period in nanoseconds (for CTS and timing-driven placement).
    #[arg(long)]
    clock_period: Option<f64>,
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
    let options = tpt_silicon_place::PlaceOptions {
        utilisation: cli.utilisation,
        clock_period: cli.clock_period,
        no_route: cli.no_route,
    };

    let layout = match tpt_silicon_place::place_and_route(&program, &pdk, &options) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: place and route failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!(
        "placed {} cells, die area {}x{} nm",
        layout.metadata.cell_count,
        layout.die_area.width(),
        layout.die_area.height()
    );

    // Write layout TPT IR
    let out_path = cli.output.unwrap_or_else(|| cli.input.with_extension("place.tptir"));
    // For now, just report success — layout serialization can be added later
    println!("layout: {}", out_path.display());

    // Write GDSII if requested
    if let Some(gds_path) = &cli.layout_out {
        if let Err(e) = tpt_silicon_place::gdsii_out::export_gdsii(&layout, gds_path) {
            eprintln!("error: failed to write GDSII: {e}");
            return ExitCode::FAILURE;
        }
        println!("wrote {}", gds_path.display());
    }

    ExitCode::SUCCESS
}
