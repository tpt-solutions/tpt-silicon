use crate::config::AIConfig;
use crate::provider::{
    AIProvider, AnalysisResult, CompletionRequest, CompletionResponse, ProviderError, TokenUsage,
};

/// Client for Ollama (local models).
pub struct OllamaClient {
    endpoint: String,
    model: String,
}

impl OllamaClient {
    pub fn new(config: &AIConfig) -> Result<Self, ProviderError> {
        Ok(Self {
            endpoint: config.endpoint.trim_end_matches('/').to_string(),
            model: config.model.clone(),
        })
    }
}

impl AIProvider for OllamaClient {
    fn name(&self) -> &str {
        "ollama"
    }

    fn complete(&self, request: &CompletionRequest) -> Result<CompletionResponse, ProviderError> {
        let url = format!("{}/api/generate", self.endpoint);

        let mut body = serde_json::json!({
            "model": self.model,
            "prompt": format!("{}\n{}", request.context, request.prompt),
            "stream": false,
        });

        if let Some(max) = request.max_tokens {
            body["options"]["num_predict"] = serde_json::json!(max);
        }
        if let Some(temp) = request.temperature {
            body["options"]["temperature"] = serde_json::json!(temp);
        }

        let resp = ureq::post(&url)
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|e| ProviderError::RequestFailed(e.to_string()))?;

        let val: serde_json::Value =
            resp.into_json().map_err(|e| ProviderError::InvalidResponse(e.to_string()))?;

        let text = val["response"].as_str().unwrap_or("").to_string();

        let usage = Some(TokenUsage {
            prompt_tokens: val["prompt_eval_count"].as_u64().unwrap_or(0) as u32,
            completion_tokens: val["eval_count"].as_u64().unwrap_or(0) as u32,
            total_tokens: val["prompt_eval_count"].as_u64().unwrap_or(0) as u32
                + val["eval_count"].as_u64().unwrap_or(0) as u32,
        });

        Ok(CompletionResponse { text, usage, model: Some(self.model.clone()) })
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
    // Try to extract JSON from the response (may be wrapped in markdown).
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
    fn client_creation() {
        let config = AIConfig {
            enabled: true,
            endpoint: "http://localhost:11434".into(),
            model: "llama3".into(),
            ..Default::default()
        };
        let client = OllamaClient::new(&config).unwrap();
        assert_eq!(client.name(), "ollama");
    }
}
