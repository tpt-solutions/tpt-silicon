use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;
use tpt_silica_fmt::Config;

#[derive(Parser)]
#[command(name = "tpt-silica-fmt", about = "Formats Silica source files")]
struct Cli {
    /// Files to format.
    files: Vec<PathBuf>,

    /// Check formatting without writing; exit non-zero if any file differs.
    #[arg(long)]
    check: bool,

    /// Write formatted output back to each file instead of printing to stdout.
    #[arg(long)]
    write: bool,

    /// Path to a `tpt-silica-fmt.toml`-style config file.
    #[arg(long)]
    config: Option<PathBuf>,
}

fn load_config(cli: &Cli) -> Config {
    match &cli.config {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => Config::parse(&text),
            Err(e) => {
                eprintln!("warning: failed to read config {}: {e}", path.display());
                Config::default()
            }
        },
        None => Config::default(),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if cli.files.is_empty() {
        eprintln!("usage: tpt-silica-fmt [--check] [--write] <files...>");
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
        let formatted = match tpt_silica_fmt::format_source(&source, &config) {
            Ok(f) => f,
            Err(diags) => {
                let file_name = path.display().to_string();
                for d in &diags {
                    eprint!("{}", d.render(&source, &file_name));
                }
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
