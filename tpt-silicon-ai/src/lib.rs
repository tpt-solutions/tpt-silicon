//! TPT Silicon AI integration: provider-agnostic traits and client implementations.
//!
//! This crate is **entirely optional** — every TPT tool works without it.
//! Enable specific providers via cargo features:
//!
//! ```toml
//! [dependencies]
//! tpt-silicon-ai = { path = "../tpt-silicon-ai", features = ["ollama"] }
//! ```

pub mod config;
pub mod provider;
pub mod yield_heatmap;

pub use config::AIConfig;
pub use provider::{
    AIProvider, AnalysisResult, CompletionRequest, CompletionResponse, ProviderError,
};
pub use yield_heatmap::{predict_yield, LayoutFeatures, YieldHeatmap};

#[cfg(feature = "ollama")]
pub mod ollama;

#[cfg(feature = "openai")]
pub mod openai;

#[cfg(feature = "openrouter")]
pub mod openrouter;

#[cfg(feature = "anthropic")]
pub mod anthropic;

#[cfg(feature = "mcp")]
pub mod mcp;

/// Create a provider from config. Returns `None` if the provider type
/// is not enabled via cargo features.
pub fn create_provider(config: &AIConfig) -> Result<Box<dyn AIProvider>, ProviderError> {
    if !config.enabled {
        return Err(ProviderError::Disabled);
    }

    match config.provider_type.as_str() {
        #[cfg(feature = "ollama")]
        "ollama" => Ok(Box::new(ollama::OllamaClient::new(config)?)),
        #[cfg(feature = "openai")]
        "openai" => Ok(Box::new(openai::OpenAIClient::new(config)?)),
        #[cfg(feature = "openrouter")]
        "openrouter" => Ok(Box::new(openrouter::OpenRouterClient::new(config)?)),
        #[cfg(feature = "anthropic")]
        "anthropic" => Ok(Box::new(anthropic::AnthropicClient::new(config)?)),
        #[cfg(feature = "mcp")]
        "mcp" => Ok(Box::new(mcp::MCPClient::new(config)?)),
        other => Err(ProviderError::UnsupportedProvider(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_config_returns_error() {
        let config = AIConfig::disabled();
        assert!(create_provider(&config).is_err());
    }
}
