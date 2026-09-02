use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;
use tpt_silicon_doc::{generate_markdown, DocInput};

#[derive(Parser)]
#[command(
    name = "tpt-silicon-doc",
    about = "Generates Markdown documentation (signal tables, module hierarchy) from Verilog sources"
)]
struct Cli {
    /// Verilog/SystemVerilog files to document.
    files: Vec<PathBuf>,
    /// Write the generated Markdown to this path instead of stdout.
    #[arg(short, long)]
    output: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.files.is_empty() {
        eprintln!("usage: tpt-silicon-doc [-o out.md] <files...>");
        return ExitCode::FAILURE;
    }

    let mut sources = Vec::new();
    for path in &cli.files {
        match std::fs::read_to_string(path) {
            Ok(s) => sources.push((path.display().to_string(), s)),
            Err(e) => {
                eprintln!("error: failed to read {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
    }

    let mut parsed = Vec::new();
    for (name, source) in &sources {
        let (file, diagnostics) = tpt_silicon_parse::parse(source);
        if !diagnostics.is_empty() {
            eprint!("{}", tpt_silicon_parse::diagnostics::render_all(&diagnostics, source, name));
            return ExitCode::FAILURE;
        }
        parsed.push((name.clone(), file));
    }

    let inputs: Vec<DocInput> =
        parsed.iter().map(|(name, file)| DocInput { name: name.clone(), file }).collect();
    let markdown = generate_markdown(&inputs);

    match cli.output {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, markdown) {
                eprintln!("error: failed to write {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
            println!("wrote {}", path.display());
        }
        None => print!("{markdown}"),
    }
    ExitCode::SUCCESS
}
