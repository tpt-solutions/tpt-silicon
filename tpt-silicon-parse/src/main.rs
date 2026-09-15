use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: tpt-silicon-parse <file.v>");
        return ExitCode::FAILURE;
    };
    let path = PathBuf::from(path);
    let source = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let file_name = path.display().to_string();
    let (file, diagnostics) = tpt_silicon_parse::parse(&source);
    if !diagnostics.is_empty() {
        eprint!(
            "{}",
            tpt_silicon_parse::diagnostics::render_all(&diagnostics, &source, &file_name)
        );
        return ExitCode::FAILURE;
    }
    println!("{file:#?}");
    ExitCode::SUCCESS
}
