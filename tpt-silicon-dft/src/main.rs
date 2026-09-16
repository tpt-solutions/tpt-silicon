//! `tpt-silicon-dft` CLI: insert scan chains into an elaborated `.tptir` netlist
//! and (optionally) generate the scan-pattern handoff JSON for
//! `tpt-ate-test`. Logic lives in the library.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "tpt-silicon-dft",
    about = "DFT insertion (mux-D scan) and scan pattern generation over TPT IR"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Insert scan chains into an elaborated netlist.
    Insert {
        /// Input `.tptir` netlist (versioned bincode from `tpt-silicon-ir`).
        input: PathBuf,
        /// Output netlist path (defaults to `<input>.dft.tptir`).
        #[arg(long, short)]
        out: Option<PathBuf>,
    },
    /// Insert scan chains and generate scan patterns, writing both the
    /// netlist and the `tpt-ate-test` handoff JSON.
    Generate {
        /// Input `.tptir` netlist (must be elaborated).
        input: PathBuf,
        /// Handoff JSON output path (defaults to `<input>.scan.json`).
        #[arg(long, short)]
        out: Option<PathBuf>,
        /// Seed for the pseudo-random pattern fills.
        #[arg(long, default_value_t = 0x5EED)]
        seed: u64,
        /// Number of pseudo-random vectors after the deterministic ones.
        #[arg(long, default_value_t = 32)]
        random_vectors: usize,
        /// Lot id for the exported test program.
        #[arg(long, default_value = "UNKNOWN-LOT")]
        lot_id: String,
        /// Part type for the exported test program.
        #[arg(long, default_value = "UNKNOWN-PART")]
        part_type: String,
        /// Sublot (wafer) id for the exported test program.
        #[arg(long, default_value = "W01")]
        sblot_id: String,
    },
}

fn load_program(
    path: &std::path::Path,
) -> Result<tpt_silicon_ir::Program, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    Ok(tpt_silicon_ir::from_bytes(&bytes)?)
}

fn store_program(
    path: &PathBuf,
    program: &tpt_silicon_ir::Program,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, tpt_silicon_ir::to_bytes(program)?)?;
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match &cli.command {
        Command::Insert { input, out } => {
            let out = out.clone().unwrap_or_else(|| suffix_path(input, ".dft.tptir"));
            run(|| {
                let program = load_program(input)?;
                let insertion = tpt_silicon_dft::insert_scan(&program)?;
                for chain in &insertion.chains {
                    println!(
                        "chain {} -> {} (clock {}, {} cells)",
                        chain.scan_in,
                        chain.scan_out,
                        chain.clock,
                        chain.cells.len()
                    );
                }
                store_program(&out, &insertion.program)?;
                println!("wrote {}", out.display());
                Ok(())
            })
        }
        Command::Generate { input, out, seed, random_vectors, lot_id, part_type, sblot_id } => {
            let out = out.clone().unwrap_or_else(|| suffix_path(input, ".scan.json"));
            run(|| {
                let program = load_program(input)?;
                let insertion = tpt_silicon_dft::insert_scan(&program)?;
                let options = tpt_silicon_dft::GenerateOptions {
                    seed: *seed,
                    random_vectors: *random_vectors,
                };
                let patterns = tpt_silicon_dft::generate_patterns(&insertion, options)?;
                println!(
                    "generated {} capture vectors + flush ({} cycles) for {} cells",
                    patterns.vectors.len(),
                    patterns.flush.cycles,
                    patterns.chain_length
                );
                let handoff = tpt_silicon_dft::generate_handoff(
                    &insertion, &patterns, lot_id, part_type, sblot_id,
                );
                std::fs::write(&out, tpt_silicon_dft::to_json_pretty(&handoff)? + "\n")?;
                println!("wrote {}", out.display());
                Ok(())
            })
        }
    };
    result
}

fn suffix_path(path: &std::path::Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn run(f: impl FnOnce() -> Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    match f() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
