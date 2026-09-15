#[derive(Debug, Clone)]
pub struct Config {
    pub indent_width: usize,
    pub use_tabs: bool,
    pub max_line_width: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { indent_width: 4, use_tabs: false, max_line_width: 100 }
    }
}

impl Config {
    /// Loads a config from a `tpt-silica-fmt.toml`-style key/value file.
    /// Unknown keys are ignored for forward compatibility.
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
                "max_line_width" => {
                    if let Ok(n) = value.parse() {
                        cfg.max_line_width = n;
                    }
                }
                _ => {}
            }
        }
        cfg
    }
}
