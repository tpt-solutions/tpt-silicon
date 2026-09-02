#[derive(Debug, Clone)]
pub struct Config {
    pub indent_width: usize,
    pub use_tabs: bool,
    /// Convert `always @*` to `always_comb` and clocked `always @(posedge ...)`
    /// to `always_ff` (SystemVerilog modernization).
    pub modernize_always: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { indent_width: 4, use_tabs: false, modernize_always: false }
    }
}

impl Config {
    /// Loads a config from a `tpt-silicon-fmt.toml`-style key/value file
    /// (`indent_width = 4`, `use_tabs = false`, `modernize_always = true`).
    /// Unknown keys are ignored so the file format stays forward-compatible.
    pub fn parse(text: &str) -> Config {
        let mut cfg = Config::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim().trim_matches('"');
            match key {
                "indent_width" => {
                    if let Ok(n) = value.parse() {
                        cfg.indent_width = n;
                    }
                }
                "use_tabs" => cfg.use_tabs = value == "true",
                "modernize_always" => cfg.modernize_always = value == "true",
                _ => {}
            }
        }
        cfg
    }
}
