use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "tpt-silicon-test", about = "TPT Silicon testbench generation and coverage")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Generate a self-contained Verilog testbench with constrained-random stimulus.
    Generate {
        input: PathBuf,
        #[arg(long)]
        module: Option<String>,
        #[arg(short, long, default_value_t = 20)]
        cycles: u32,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Run randomized simulation and report toggle coverage.
    Coverage {
        input: PathBuf,
        #[arg(long)]
        module: Option<String>,
        #[arg(short, long, default_value_t = 50)]
        cycles: u32,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[arg(long, default_value = "clk")]
        clock: String,
    },
}

fn load_module(input: &PathBuf, name: &Option<String>) -> Result<tpt_silicon_ir::Module, ExitCode> {
    let bytes = std::fs::read(input).map_err(|e| {
        eprintln!("error: failed to read {}: {e}", input.display());
        ExitCode::FAILURE
    })?;
    let program = tpt_silicon_ir::from_bytes(&bytes).map_err(|e| {
        eprintln!("error: failed to parse TPT IR: {e}");
        ExitCode::FAILURE
    })?;
    let module = match name {
        Some(n) => program.modules.into_iter().find(|m| &m.name == n),
        None => program.modules.into_iter().next(),
    };
    module.ok_or_else(|| {
        eprintln!("error: no matching module found");
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Generate { input, module, cycles, seed, output } => {
            let m = match load_module(&input, &module) {
                Ok(m) => m,
                Err(code) => return code,
            };
            let tb = tpt_silicon_test::generate_verilog_testbench(
                &m,
                &tpt_silicon_test::TestbenchOptions { cycles, seed, clock_period: 10 },
            );
            let out_path =
                output.unwrap_or_else(|| input.with_file_name(format!("{}_tb.v", m.name)));
            if let Err(e) = std::fs::write(&out_path, tb) {
                eprintln!("error: failed to write {}: {e}", out_path.display());
                return ExitCode::FAILURE;
            }
            println!("wrote {}", out_path.display());
            ExitCode::SUCCESS
        }
        Command::Coverage { input, module, cycles, seed, clock } => {
            let m = match load_module(&input, &module) {
                Ok(m) => m,
                Err(code) => return code,
            };
            let needs_elaboration = m.body.iter().any(|n| {
                matches!(n, tpt_silicon_ir::IrNode::Assign(_) | tpt_silicon_ir::IrNode::Always(_))
            });
            let m = if needs_elaboration {
                let program = tpt_silicon_ir::Program { modules: vec![m], top: None };
                tpt_silicon_synth::elaborate(&program).modules.into_iter().next().unwrap()
            } else {
                m
            };

            let mut rng = tpt_silicon_test::Rng::new(seed);
            let stimulus_ports: Vec<_> = m
                .ports
                .iter()
                .filter(|p| p.direction == tpt_silicon_ir::PortDirection::Input && p.name != clock)
                .map(|p| (p.name.clone(), p.ty.width))
                .collect();

            let mut sim = tpt_silicon_sim::Simulator::new(m);
            let mut cov = tpt_silicon_test::ToggleCoverage::new(&sim.module);
            cov.sample(&sim.state);
            for _ in 0..cycles {
                for (name, width) in &stimulus_ports {
                    sim.set_bits(name, rng.next_bits(*width));
                }
                sim.tick(&clock);
                cov.sample(&sim.state);
            }
            let report = cov.report();
            println!(
                "toggle coverage: {:.1}% ({}/{} bits)",
                report.percent(),
                report.covered_bits,
                report.total_bits
            );
            for sig in &report.per_signal {
                if sig.covered_bits < sig.total_bits {
                    println!(
                        "  {}: {}/{} bits toggled",
                        sig.name, sig.covered_bits, sig.total_bits
                    );
                }
            }
            ExitCode::SUCCESS
        }
    }
}
