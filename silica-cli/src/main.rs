mod manifest;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "silica", about = "The TPT Silica compiler")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse a `.silica` file and report syntax errors.
    Parse { file: PathBuf },
    /// Parse and type-check a `.silica` file.
    Check { file: PathBuf },
    /// Compile a `.silica` file to an output backend.
    Build {
        file: PathBuf,
        #[arg(long, default_value = "verilog")]
        backend: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Parse { file } => run_parse(&file),
        Command::Check { file } => run_check(&file),
        Command::Build { file, backend, output } => run_build(&file, &backend, output),
    }
}

fn read_source(file: &PathBuf) -> Result<String, ExitCode> {
    std::fs::read_to_string(file).map_err(|e| {
        eprintln!("error: failed to read {}: {e}", file.display());
        ExitCode::FAILURE
    })
}

fn run_parse(file: &PathBuf) -> ExitCode {
    let source = match read_source(file) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let (ast, diagnostics) = silica_parse::parse(&source);
    if !diagnostics.is_empty() {
        for diag in &diagnostics {
            eprint!("{}", diag.render(&source, &file.display().to_string()));
        }
        return ExitCode::FAILURE;
    }
    println!("{ast:#?}");
    ExitCode::SUCCESS
}

fn run_check(file: &PathBuf) -> ExitCode {
    let source = match read_source(file) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let (ast, parse_diags) = silica_parse::parse(&source);
    let file_name = file.display().to_string();
    let mut had_errors = !parse_diags.is_empty();
    for diag in &parse_diags {
        eprint!("{}", diag.render(&source, &file_name));
    }
    let (_checked, check_diags) = silica_typecheck::check(&ast);
    had_errors |= !check_diags.is_empty();
    for diag in &check_diags {
        eprint!("{}", diag.render(&source, &file_name));
    }
    if had_errors {
        ExitCode::FAILURE
    } else {
        println!("ok: {file_name}");
        ExitCode::SUCCESS
    }
}

fn run_build(file: &PathBuf, backend: &str, output: Option<PathBuf>) -> ExitCode {
    if backend != "verilog" && backend != "tptir" {
        eprintln!(
            "error: unsupported backend `{backend}` (expected `verilog` or `tptir`)"
        );
        return ExitCode::FAILURE;
    }
    if let Some(dir) = file.parent() {
        let manifest_path = dir.join("Silica.toml");
        if manifest_path.exists() {
            match manifest::load(&manifest_path) {
                Ok(m) => println!(
                    "building `{}` v{} (target: {}, optimization: {})",
                    m.package.name, m.package.version, m.build.target, m.build.optimization
                ),
                Err(e) => eprintln!("warning: {e}"),
            }
        }
    }
    let source = match read_source(file) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let file_name = file.display().to_string();
    let (ast, parse_diags) = silica_parse::parse(&source);
    if !parse_diags.is_empty() {
        for diag in &parse_diags {
            eprint!("{}", diag.render(&source, &file_name));
        }
        return ExitCode::FAILURE;
    }
    let (checked, check_diags) = silica_typecheck::check(&ast);
    if !check_diags.is_empty() {
        for diag in &check_diags {
            eprint!("{}", diag.render(&source, &file_name));
        }
        return ExitCode::FAILURE;
    }
    let ir = silica_ir::lower(&checked);

    if backend == "tptir" {
        let tpt = silica_tptir::lower_program(&ir);
        let bytes = match tpt_ir::to_bytes(&tpt) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("error: failed to serialize TPT IR: {e}");
                return ExitCode::FAILURE;
            }
        };
        let out_path = output.unwrap_or_else(|| file.with_extension("tptir"));
        if let Err(e) = std::fs::write(&out_path, bytes) {
            eprintln!("error: failed to write {}: {e}", out_path.display());
            return ExitCode::FAILURE;
        }
        println!("wrote {}", out_path.display());
        return ExitCode::SUCCESS;
    }

    let verilog = silica_verilog::emit_program(&ir);

    let out_path = output.unwrap_or_else(|| file.with_extension("v"));
    if let Err(e) = std::fs::write(&out_path, verilog) {
        eprintln!("error: failed to write {}: {e}", out_path.display());
        return ExitCode::FAILURE;
    }
    println!("wrote {}", out_path.display());
    ExitCode::SUCCESS
}
