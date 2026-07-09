use serde::{Deserialize, Serialize};

/// Top-level AI configuration, loaded from `[ai]` section of `tpt-silicon.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AIConfig {
    /// Master switch — `false` disables all AI features.
    pub enabled: bool,

    /// Provider type: `"ollama"`, `"openai"`, `"openrouter"`, `"anthropic"`, `"mcp"`.
    #[serde(rename = "type")]
    pub provider_type: String,

    /// API endpoint URL.
    pub endpoint: String,

    /// Model name (e.g. `"llama3"`, `"gpt-4o"`, `"claude-sonnet-4-20250514"`).
    pub model: String,

    /// API key. `None` for local providers like Ollama.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,

    /// Per-feature enable flags.
    #[serde(default)]
    pub features: AIFeatures,
}

/// Individual feature toggles for AI enhancement.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AIFeatures {
    #[serde(default = "default_true")]
    pub code_completion: bool,

    #[serde(default = "default_true")]
    pub lint_suggestions: bool,

    #[serde(default)]
    pub test_generation: bool,

    #[serde(default)]
    pub documentation: bool,

    #[serde(default)]
    pub waveform_analysis: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AIConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider_type: "ollama".into(),
            endpoint: "http://localhost:11434".into(),
            model: "llama3".into(),
            api_key: None,
            features: AIFeatures::default(),
        }
    }
}

impl AIConfig {
    /// Create a config with AI disabled.
    pub fn disabled() -> Self {
        Self::default()
    }

    /// Parse from TOML string.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_default_config() {
        let toml = r#"
            enabled = false
            type = "ollama"
            endpoint = "http://localhost:11434"
            model = "llama3"
        "#;
        let config = AIConfig::parse(toml).unwrap();
        assert!(!config.enabled);
        assert_eq!(config.provider_type, "ollama");
    }

    #[test]
    fn parse_with_features() {
        let toml = r#"
            enabled = true
            type = "openai"
            endpoint = "https://api.openai.com/v1"
            model = "gpt-4o"
            api_key = "sk-test"

            [features]
            code_completion = true
            lint_suggestions = true
            test_generation = true
        "#;
        let config = AIConfig::parse(toml).unwrap();
        assert!(config.enabled);
        assert!(config.features.test_generation);
        assert_eq!(config.api_key.as_deref(), Some("sk-test"));
    }

    #[test]
    fn disabled_config() {
        let config = AIConfig::disabled();
        assert!(!config.enabled);
    }
}
