use crate::config::AIConfig;
use crate::provider::{
    AIProvider, AnalysisResult, CompletionRequest, CompletionResponse, ProviderError, TokenUsage,
};

/// Client for OpenRouter (unified API gateway to many models).
///
/// OpenRouter exposes an OpenAI-compatible API. The main difference is the
/// default endpoint and that model names include the provider prefix
/// (e.g. `"anthropic/claude-sonnet-4-20250514"`, `"meta-llama/llama-3-70b-instruct"`).
pub struct OpenRouterClient {
    endpoint: String,
    model: String,
    api_key: String,
}

impl OpenRouterClient {
    pub fn new(config: &AIConfig) -> Result<Self, ProviderError> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| ProviderError::Unavailable("OpenRouter requires an API key".into()))?;

        let endpoint = if config.endpoint.is_empty() {
            "https://openrouter.ai/api/v1".to_string()
        } else {
            config.endpoint.trim_end_matches('/').to_string()
        };

        Ok(Self { endpoint, model: config.model.clone(), api_key })
    }

    fn send_chat(
        &self,
        messages: &[serde_json::Value],
    ) -> Result<serde_json::Value, ProviderError> {
        let url = format!("{}/chat/completions", self.endpoint);

        let body = serde_json::json!({
            "model": self.model,
            "messages": messages,
            "max_tokens": 4096,
        });

        let resp = ureq::post(&url)
            .set("Authorization", &format!("Bearer {}", self.api_key))
            .set("HTTP-Referer", "https://tpt-silicon.dev")
            .set("X-Title", "TPT Silicon")
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|e| match e {
                ureq::Error::Status(status, resp) => {
                    let body = resp.into_string().unwrap_or_default();
                    ProviderError::Http { status: status.into(), body }
                }
                other => ProviderError::RequestFailed(other.to_string()),
            })?;

        resp.into_json().map_err(|e| ProviderError::InvalidResponse(e.to_string()))
    }
}

impl AIProvider for OpenRouterClient {
    fn name(&self) -> &str {
        "openrouter"
    }

    fn complete(&self, request: &CompletionRequest) -> Result<CompletionResponse, ProviderError> {
        let messages = serde_json::json!([
            {"role": "system", "content": &request.context},
            {"role": "user", "content": &request.prompt}
        ]);

        let val = self.send_chat(messages.as_array().unwrap())?;

        let text = val["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();

        let usage = val["usage"].as_object().map(|u| TokenUsage {
            prompt_tokens: u.get("prompt_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            completion_tokens: u.get("completion_tokens").and_then(|v| v.as_u64()).unwrap_or(0)
                as u32,
            total_tokens: u.get("total_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        });

        let model = val["model"].as_str().map(|s| s.to_string());

        Ok(CompletionResponse { text, usage, model })
    }

    fn analyze(&self, code: &str) -> Result<AnalysisResult, ProviderError> {
        let prompt = format!(
            "Analyze this Verilog/Silica hardware code for bugs, style issues, and potential improvements. \
             Return JSON with fields: summary (string), issues (array of {{severity, line, column, message, rule}}), \
             suggestions (array of strings).\n\n```silica\n{code}\n```"
        );

        let req = CompletionRequest {
            context: "You are an expert hardware engineer and EDA tool analyst.".into(),
            prompt,
            max_tokens: Some(4096),
            temperature: Some(0.1),
        };

        let resp = self.complete(&req)?;
        parse_analysis_result(&resp.text)
    }

    fn generate(&self, spec: &str) -> Result<String, ProviderError> {
        let req = CompletionRequest {
            context: "You are a hardware description expert. Generate Silica HDL code.".into(),
            prompt: spec.to_string(),
            max_tokens: Some(4096),
            temperature: Some(0.3),
        };

        Ok(self.complete(&req)?.text)
    }
}

fn parse_analysis_result(text: &str) -> Result<AnalysisResult, ProviderError> {
    let json_str = if let Some(start) = text.find('{') {
        if let Some(end) = text.rfind('}') {
            &text[start..=end]
        } else {
            text
        }
    } else {
        text
    };

    serde_json::from_str(json_str).map_err(|e| ProviderError::InvalidResponse(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_requires_api_key() {
        let config = AIConfig {
            enabled: true,
            endpoint: "https://openrouter.ai/api/v1".into(),
            model: "anthropic/claude-sonnet-4-20250514".into(),
            api_key: None,
            ..Default::default()
        };
        assert!(OpenRouterClient::new(&config).is_err());
    }

    #[test]
    fn client_creation_with_key() {
        let config = AIConfig {
            enabled: true,
            endpoint: String::new(), // uses default
            model: "anthropic/claude-sonnet-4-20250514".into(),
            api_key: Some("sk-or-test".into()),
            ..Default::default()
        };
        let client = OpenRouterClient::new(&config).unwrap();
        assert_eq!(client.name(), "openrouter");
        assert_eq!(client.endpoint, "https://openrouter.ai/api/v1");
    }
}
