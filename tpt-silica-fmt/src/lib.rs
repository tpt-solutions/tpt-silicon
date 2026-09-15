pub mod config;
mod printer;

pub use config::Config;
use tpt_silica_parse::Diagnostic;

/// Parses `source` and re-prints it in canonical style. Returns parse
/// diagnostics instead of formatted output if the source doesn't parse
/// (formatting invalid Silica isn't well-defined).
pub fn format_source(source: &str, config: &Config) -> Result<String, Vec<Diagnostic>> {
    let (ast, diagnostics) = tpt_silica_parse::parse(source);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    Ok(printer::format_ast(&ast, config))
}

/// True if `source` is already in canonical form under `config`, i.e.
/// formatting it is a no-op. Used for `--check` mode.
pub fn is_formatted(source: &str, config: &Config) -> Result<bool, Vec<Diagnostic>> {
    Ok(format_source(source, config)? == source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_simple_module() {
        let src = "module M(clk: Clock) { let x = Reg<u8>(0); }";
        let out = format_source(src, &Config::default()).unwrap();
        assert!(out.contains("module M("));
        assert!(out.contains("let x = Reg<u8>(0);"));
    }

    #[test]
    fn formatting_is_idempotent() {
        let src = "module M(clk: Clock) {\n    let x = Reg<u8>(0);\n}\n";
        let once = format_source(src, &Config::default()).unwrap();
        let twice = format_source(&once, &Config::default()).unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn is_formatted_detects_unformatted_input() {
        let src = "module M(clk: Clock){let x=Reg<u8>(0);}";
        assert!(!is_formatted(src, &Config::default()).unwrap());
        let formatted = format_source(src, &Config::default()).unwrap();
        assert!(is_formatted(&formatted, &Config::default()).unwrap());
    }

    #[test]
    fn rejects_unparseable_source() {
        let src = "module M(clk: !!! bad) { }";
        assert!(format_source(src, &Config::default()).is_err());
    }

    #[test]
    fn config_parse() {
        let cfg = Config::parse("indent_width = 2\nuse_tabs = true\nmax_line_width = 120\n");
        assert_eq!(cfg.indent_width, 2);
        assert!(cfg.use_tabs);
        assert_eq!(cfg.max_line_width, 120);
    }
}
