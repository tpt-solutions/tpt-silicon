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
    /// Create a new Silica project.
    New {
        /// Project name (used as directory name).
        name: String,
        /// Starting template: `counter`, `fifo`, `uart`, or `blank`.
        #[arg(long, default_value = "counter")]
        template: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Parse { file } => run_parse(&file),
        Command::Check { file } => run_check(&file),
        Command::Build { file, backend, output } => run_build(&file, &backend, output),
        Command::New { name, template } => run_new(&name, &template),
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
    let (ast, diagnostics) = tpt_silica_parse::parse(&source);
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
    let (ast, parse_diags) = tpt_silica_parse::parse(&source);
    let file_name = file.display().to_string();
    let mut had_errors = !parse_diags.is_empty();
    for diag in &parse_diags {
        eprint!("{}", diag.render(&source, &file_name));
    }
    let (_checked, check_diags) = tpt_silica_typecheck::check(&ast);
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
        eprintln!("error: unsupported backend `{backend}` (expected `verilog` or `tptir`)");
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
    let (ast, parse_diags) = tpt_silica_parse::parse(&source);
    if !parse_diags.is_empty() {
        for diag in &parse_diags {
            eprint!("{}", diag.render(&source, &file_name));
        }
        return ExitCode::FAILURE;
    }
    let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
    if !check_diags.is_empty() {
        for diag in &check_diags {
            eprint!("{}", diag.render(&source, &file_name));
        }
        return ExitCode::FAILURE;
    }
    let ir = tpt_silica_ir::lower(&checked);

    if backend == "tptir" {
        let tpt = match tpt_silica_tptir::lower_program(&ir) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: failed to lower Silica IR to TPT IR: {e}");
                return ExitCode::FAILURE;
            }
        };
        let bytes = match tpt_silicon_ir::to_bytes(&tpt) {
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

    let verilog = tpt_silica_verilog::emit_program(&ir);

    let out_path = output.unwrap_or_else(|| file.with_extension("v"));
    if let Err(e) = std::fs::write(&out_path, verilog) {
        eprintln!("error: failed to write {}: {e}", out_path.display());
        return ExitCode::FAILURE;
    }
    println!("wrote {}", out_path.display());
    ExitCode::SUCCESS
}

const TEMPLATE_COUNTER: &str = include_str!("../../examples/counter.silica");
const TEMPLATE_FIFO: &str = include_str!("../../examples/fifo.silica");
const TEMPLATE_UART: &str = include_str!("../../examples/uart_tx.silica");
const TEMPLATE_BLANK: &str = "module Main() {\n    // TODO: implement me.\n}\n";

const VALID_TEMPLATES: &[&str] = &["counter", "fifo", "uart", "blank"];

fn template_source(template: &str) -> Option<&'static str> {
    match template {
        "counter" => Some(TEMPLATE_COUNTER),
        "fifo" => Some(TEMPLATE_FIFO),
        "uart" => Some(TEMPLATE_UART),
        "blank" => Some(TEMPLATE_BLANK),
        _ => None,
    }
}

/// Writes the project scaffold under `dir`. Separated from `run_new` so
/// tests can exercise it against a tempdir without going through `ExitCode`.
fn scaffold_project(dir: &std::path::Path, name: &str, template: &str) -> std::io::Result<()> {
    let module_source =
        template_source(template).ok_or_else(|| std::io::Error::other("unknown template"))?;

    let src_dir = dir.join("src");
    let tests_dir = dir.join("tests");
    std::fs::create_dir_all(&src_dir)?;
    std::fs::create_dir_all(&tests_dir)?;

    let manifest = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
authors = []
description = ""

[build]
target = "skywater-130nm"
optimization = "area"
"#,
    );
    std::fs::write(dir.join("Silica.toml"), manifest)?;
    std::fs::write(src_dir.join("main.silica"), module_source)?;

    let gitignore = "*.v\n*.tptir\n/target/\n";
    std::fs::write(dir.join(".gitignore"), gitignore)?;

    let readme = format!(
        r#"# {name}

A Silica hardware project.

## Usage

```
silica check src/main.silica
silica build src/main.silica --backend verilog
```
"#,
    );
    std::fs::write(dir.join("README.md"), readme)?;

    let tests_stub = "// Add `.silica` test modules here.\n\
                       // (No test-runner convention exists yet in this workspace;\n\
                       // see `tpt test` in tpt-silicon-pkg for the planned test command.)\n";
    std::fs::write(tests_dir.join(".gitkeep"), tests_stub)?;

    Ok(())
}

fn run_new(name: &str, template: &str) -> ExitCode {
    if template_source(template).is_none() {
        eprintln!(
            "error: unknown template `{template}` (expected one of: {})",
            VALID_TEMPLATES.join(", ")
        );
        return ExitCode::FAILURE;
    }

    let dir = PathBuf::from(name);
    if dir.exists() {
        eprintln!("error: directory `{name}` already exists");
        return ExitCode::FAILURE;
    }

    if let Err(e) = scaffold_project(&dir, name, template) {
        eprintln!("error: failed to scaffold project: {e}");
        return ExitCode::FAILURE;
    }

    println!("Created project `{name}`");
    println!();
    println!("  {name}/Silica.toml");
    println!("  {name}/README.md");
    println!("  {name}/.gitignore");
    println!("  {name}/src/main.silica");
    println!("  {name}/tests/");
    println!();
    println!("Next steps:");
    println!("  cd {name}");
    println!("  silica check src/main.silica");
    println!("  silica build src/main.silica --backend verilog");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_produces_valid_silica() {
        for template in VALID_TEMPLATES {
            let dir = tempfile::tempdir().unwrap();
            let project = dir.path().join("p");
            scaffold_project(&project, "p", template).unwrap();
            let src = std::fs::read_to_string(project.join("src/main.silica")).unwrap();
            let (_, diags) = tpt_silica_parse::parse(&src);
            assert!(diags.is_empty(), "template `{template}` failed to parse: {diags:?}");
        }
    }

    #[test]
    fn unknown_template_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("p");
        let result = scaffold_project(&project, "p", "nonexistent");
        assert!(result.is_err());
    }
}
