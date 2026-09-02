pub mod config;
mod printer;

pub use config::Config;
use tpt_silicon_parse::Diagnostic;

/// Parses `source` and re-prints it in canonical style. Returns parse
/// diagnostics instead of formatted output if the source doesn't parse
/// (formatting invalid Verilog isn't well-defined).
pub fn format_source(source: &str, config: &Config) -> Result<String, Vec<Diagnostic>> {
    let (file, diagnostics) = tpt_silicon_parse::parse(source);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    Ok(printer::format_source_file(&file, config))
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
        let src = "module m(input clk,output reg[7:0] o); always @(posedge clk) begin o<=o+1; end endmodule";
        let out = format_source(src, &Config::default()).unwrap();
        assert!(out.contains("module m ("));
        assert!(out.contains("endmodule"));
        assert!(out.contains("o <= (o + 1);") || out.contains("o <= o + 1;"));
    }

    #[test]
    fn formatting_is_idempotent() {
        let src = "module m(input a, output b); assign b = a; endmodule";
        let once = format_source(src, &Config::default()).unwrap();
        let twice = format_source(&once, &Config::default()).unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn is_formatted_detects_unformatted_input() {
        let src = "module m(input a,output b);assign b=a;endmodule";
        assert!(!is_formatted(src, &Config::default()).unwrap());
        let formatted = format_source(src, &Config::default()).unwrap();
        assert!(is_formatted(&formatted, &Config::default()).unwrap());
    }

    #[test]
    fn modernize_always_config_converts_keywords() {
        let src =
            "module m(input clk, output reg o); always @(posedge clk) begin o <= 1; end endmodule";
        let cfg = Config { modernize_always: true, ..Config::default() };
        let out = format_source(src, &cfg).unwrap();
        assert!(out.contains("always_ff"));
    }

    #[test]
    fn rejects_unparseable_source() {
        let src = "module m(input clk !!!bad); endmodule";
        assert!(format_source(src, &Config::default()).is_err());
    }
}
