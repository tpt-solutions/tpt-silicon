use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "tpt-silicon-sim", about = "TPT Silicon cycle simulator")]
struct Cli {
    /// Input TPT IR file (bincode). If it still contains behavioral
    /// (Assign/Always) nodes, it's elaborated automatically before simulation.
    input: PathBuf,
    /// Name of the module to simulate (defaults to the program's first module).
    #[arg(long)]
    module: Option<String>,
    /// Name of the clock port to toggle each cycle.
    #[arg(long, default_value = "clk")]
    clock: String,
    /// Number of clock cycles to run.
    #[arg(short = 'n', long, default_value_t = 10)]
    cycles: u64,
    /// VCD output path.
    #[arg(short, long)]
    vcd: Option<PathBuf>,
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

    let needs_elaboration = program.modules.iter().any(|m| {
        m.body.iter().any(|n| {
            matches!(n, tpt_silicon_ir::IrNode::Assign(_) | tpt_silicon_ir::IrNode::Always(_))
        })
    });
    let program = if needs_elaboration { tpt_silicon_synth::elaborate(&program) } else { program };

    let module = match &cli.module {
        Some(name) => program.modules.into_iter().find(|m| &m.name == name),
        None => program.modules.into_iter().next(),
    };
    let Some(module) = module else {
        eprintln!("error: no matching module found");
        return ExitCode::FAILURE;
    };

    let net_ids: Vec<tpt_silicon_ir::NetId> =
        (0..module.signals.len() as tpt_silicon_ir::NetId).collect();
    let vcd_path = cli.vcd.unwrap_or_else(|| cli.input.with_extension("vcd"));
    let file = match std::fs::File::create(&vcd_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: failed to create {}: {e}", vcd_path.display());
            return ExitCode::FAILURE;
        }
    };
    let mut writer =
        match tpt_silicon_sim::VcdWriter::new(std::io::BufWriter::new(file), &module, &net_ids) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("error: failed to write VCD header: {e}");
                return ExitCode::FAILURE;
            }
        };

    let mut sim = tpt_silicon_sim::Simulator::new(module);
    if let Err(e) = writer.dump_initial(sim.time, &sim.state) {
        eprintln!("error: failed to write VCD: {e}");
        return ExitCode::FAILURE;
    }
    for _ in 0..cli.cycles {
        sim.tick(&cli.clock);
        if let Err(e) = writer.dump(sim.time, &sim.state) {
            eprintln!("error: failed to write VCD: {e}");
            return ExitCode::FAILURE;
        }
    }
    println!("simulated {} cycles, wrote {}", cli.cycles, vcd_path.display());
    ExitCode::SUCCESS
}
