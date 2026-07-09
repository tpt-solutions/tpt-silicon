use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors from AI provider calls.
#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("AI is disabled in configuration")]
    Disabled,
    #[error("unsupported AI provider: {0}")]
    UnsupportedProvider(String),
    #[error("provider unavailable: {0}")]
    Unavailable(String),
    #[error("request failed: {0}")]
    RequestFailed(String),
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("HTTP error {status}: {body}")]
    Http { status: u16, body: String },
}

/// Core trait for all AI providers.
///
/// Every method is synchronous (blocking) to keep the crate `async`-free by
/// default. Callers can wrap in `tokio::task::spawn_blocking` if needed.
pub trait AIProvider: Send + Sync {
    /// Provider display name.
    fn name(&self) -> &str;

    /// Send a completion request and return the model's response.
    fn complete(&self, request: &CompletionRequest) -> Result<CompletionResponse, ProviderError>;

    /// Analyze source code and return structured results.
    fn analyze(&self, code: &str) -> Result<AnalysisResult, ProviderError>;

    /// Generate content from a natural-language specification.
    fn generate(&self, spec: &str) -> Result<String, ProviderError>;
}

/// Request for a completion.
#[derive(Debug, Clone)]
pub struct CompletionRequest {
    /// System prompt / context.
    pub context: String,
    /// User prompt.
    pub prompt: String,
    /// Max tokens to generate (provider hint).
    pub max_tokens: Option<u32>,
    /// Temperature (0.0–2.0).
    pub temperature: Option<f32>,
}

/// Response from a completion call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionResponse {
    /// The generated text.
    pub text: String,
    /// Token usage (if reported by provider).
    pub usage: Option<TokenUsage>,
    /// Which model actually answered (providers may route).
    pub model: Option<String>,
}

/// Token usage statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Structured analysis result from code analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisResult {
    /// Summary of findings.
    pub summary: String,
    /// Individual issues found.
    pub issues: Vec<AnalysisIssue>,
    /// Suggested fixes.
    pub suggestions: Vec<String>,
}

/// A single issue found during analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisIssue {
    pub severity: IssueSeverity,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
    pub rule: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum IssueSeverity {
    Error,
    Warning,
    Info,
    Hint,
}

impl Default for CompletionRequest {
    fn default() -> Self {
        Self {
            context: String::new(),
            prompt: String::new(),
            max_tokens: Some(2048),
            temperature: Some(0.3),
        }
    }
}
