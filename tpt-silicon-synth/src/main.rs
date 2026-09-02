use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "tpt-silicon-synth", about = "TPT Silicon logic synthesis")]
struct Cli {
    /// Input TPT IR file (bincode, as written by `silica build --backend tptir`).
    input: PathBuf,
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Skip technology mapping; only run tech-independent optimization.
    #[arg(long)]
    no_map: bool,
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

    let out_program = if cli.no_map {
        let mut elaborated = tpt_silicon_synth::elaborate(&program);
        for m in &mut elaborated.modules {
            tpt_silicon_synth::optimize(m);
        }
        elaborated
    } else {
        tpt_silicon_synth::synthesize(&program)
    };

    for m in &out_program.modules {
        let cells = m.metadata.area.as_ref().and_then(|a| a.cell_count).unwrap_or(0);
        println!("module {}: {} body nodes, {} mapped cells", m.name, m.body.len(), cells);
    }

    let out_path = cli.output.unwrap_or_else(|| cli.input.with_extension("synth.tptir"));
    let out_bytes = match tpt_silicon_ir::to_bytes(&out_program) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: failed to serialize output: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::write(&out_path, out_bytes) {
        eprintln!("error: failed to write {}: {e}", out_path.display());
        return ExitCode::FAILURE;
    }
    println!("wrote {}", out_path.display());
    ExitCode::SUCCESS
}
